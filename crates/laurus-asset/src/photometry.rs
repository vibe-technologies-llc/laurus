mod laid;
#[cfg(test)]
pub(crate) mod tests;

use std::{borrow::Cow, path::Path};

pub use self::laid::Photometry;
use crate::{
    error::{Error, Result},
    files,
};

const MOST_BYTES: u64 = 16 << 20;
const MOST_ANGLES: u32 = 3601;
const FEWEST_ANGLES_DOWN: u32 = 2;
const MOST_CANDELAS: u32 = 1 << 21;
const FARTHEST_FROM_NOTHING: f32 = 1e12;
const BYTE_ORDER_MARK: char = '\u{feff}';
const TILT: &str = "TILT=";
const TILT_FOLLOWS: &str = "INCLUDE";
const NUMBERS_OF_ITS_SHAPE: usize = 4;
const NUMBERS_OF_ITS_BALLAST: usize = 3;
const DEGREES_TOLD_APART: f32 = 1e-3;
const QUARTER: f32 = 90.0;
const HALF: f32 = 180.0;
const WHOLE: f32 = 360.0;

type Read<T> = std::result::Result<T, Misprint>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Misprint {
    #[error("the end, without the word TILT= that ends what is said in words")]
    NoTilt,
    #[error("the end, with numbers still to come")]
    TooFewNumbers,
    #[error("something else than the number that belongs there")]
    Number,
    #[error("a number that is not finite or beyond {FARTHEST_FROM_NOTHING:e}")]
    TooFar,
    #[error("a count of angles that is no whole number, too few or more than {MOST_ANGLES}")]
    Count,
    #[error("more than {MOST_CANDELAS} directions")]
    TooManyDirections,
    #[error("a way of measuring that is none of the three there are")]
    Kind,
    #[error("a multiplier of nothing or less")]
    Multiplier,
    #[error("angles that do not grow or lie past where they end")]
    Angles,
    #[error("planes that go neither all the way round nor to where the rest is the same")]
    Planes,
    #[error("the end of a lamp that gives no light at all")]
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TurnsAbout {
    WhereItPoints,
    ItsBreadth,
    ItsHeight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Repeats {
    AllAround,
    EachQuarter,
    EachHalf,
    EachHalfFromTheQuarter,
    Never,
    AcrossTheMiddle,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Measured {
    turns: TurnsAbout,
    repeats: Repeats,
    vertical: Vec<f32>,
    horizontal: Vec<f32>,
    candela: Vec<f32>,
}

struct Numbers<'a> {
    lines: std::iter::Enumerate<std::str::Lines<'a>>,
    words: std::str::Split<'a, fn(char) -> bool>,
    line: u32,
}

struct Between {
    before: usize,
    after: usize,
    share: f32,
}

const fn parts_numbers(letter: char) -> bool {
    letter.is_whitespace() || letter == ','
}

fn is_the_same(one: f32, other: f32) -> bool {
    (one - other).abs() <= DEGREES_TOLD_APART
}

fn after_tilt(line: &str) -> Option<&str> {
    let line = line.trim();

    line.get(..TILT.len())
        .filter(|begins| begins.eq_ignore_ascii_case(TILT))
        .map(|_| line[TILT.len()..].trim())
}

impl<'a> Numbers<'a> {
    fn next_word(&mut self) -> Read<&'a str> {
        loop {
            if let Some(word) = self.words.by_ref().find(|word| !word.is_empty()) {
                return Ok(word);
            }

            let (number, line) = self.lines.next().ok_or(Misprint::TooFewNumbers)?;

            self.line = number as u32 + 1;
            self.words = line.split(parts_numbers as fn(char) -> bool);
        }
    }

    fn number(&mut self) -> Read<f32> {
        let number: f32 = self.next_word()?.parse().map_err(|_| Misprint::Number)?;

        if number.abs() <= FARTHEST_FROM_NOTHING {
            Ok(number)
        } else {
            Err(Misprint::TooFar)
        }
    }

    fn count(&mut self) -> Read<u32> {
        self.count_from(1)
    }

    fn count_from(&mut self, fewest: u32) -> Read<u32> {
        let count = self.number()?;

        if count.fract() == 0.0 && (fewest as f32..=MOST_ANGLES as f32).contains(&count) {
            Ok(count as u32)
        } else {
            Err(Misprint::Count)
        }
    }

    fn passes_over(&mut self, count: usize) -> Read<()> {
        (0..count).try_for_each(|_| self.number().map(|_| ()))
    }

    fn passes_over_how_it_dims_leant_over(&mut self) -> Read<()> {
        self.passes_over(1)?;

        let pairs = self.count()? as usize;

        self.passes_over(2 * pairs)
    }

    fn several(&mut self, count: u32) -> Read<Vec<f32>> {
        (0..count).map(|_| self.number()).collect()
    }

    fn angles(&mut self, count: u32, [least, most]: [f32; 2]) -> Read<Vec<f32>> {
        let mut angles: Vec<f32> = Vec::new();

        for _ in 0..count {
            let angle = self.number()?;
            let has_grown = angles.last().is_none_or(|last| angle > *last);

            if !has_grown || angle < least || angle > most {
                return Err(Misprint::Angles);
            }

            angles.push(angle);
        }

        Ok(angles)
    }

    fn measured(&mut self) -> Read<Measured> {
        self.passes_over(2)?;

        let multiplier = self.number()?;

        if multiplier <= 0.0 {
            return Err(Misprint::Multiplier);
        }

        let verticals = self.count_from(FEWEST_ANGLES_DOWN)?;
        let horizontals = self.count()?;

        if verticals * horizontals > MOST_CANDELAS {
            return Err(Misprint::TooManyDirections);
        }

        let turns = match self.number()? {
            1.0 => TurnsAbout::WhereItPoints,
            2.0 => TurnsAbout::ItsBreadth,
            3.0 => TurnsAbout::ItsHeight,
            _ => return Err(Misprint::Kind),
        };

        self.passes_over(NUMBERS_OF_ITS_SHAPE + NUMBERS_OF_ITS_BALLAST)?;

        let [down, around] = turns.spans();
        let vertical = self.angles(verticals, down)?;
        let horizontal = self.angles(horizontals, around)?;
        let repeats = turns.repeats(&horizontal)?;
        let candela: Vec<f32> = self
            .several(verticals * horizontals)?
            .into_iter()
            .map(|candela| candela.max(0.0) * multiplier)
            .collect();

        if candela.iter().all(|candela| *candela <= 0.0) {
            return Err(Misprint::Dark);
        }

        Ok(Measured {
            turns,
            repeats,
            vertical,
            horizontal,
            candela,
        })
    }
}

impl TurnsAbout {
    const fn spans(self) -> [[f32; 2]; 2] {
        match self {
            Self::WhereItPoints => [[0.0, HALF], [0.0, WHOLE]],
            Self::ItsBreadth => [[-HALF, HALF], [-QUARTER, QUARTER]],
            Self::ItsHeight => [[-QUARTER, QUARTER], [-HALF, HALF]],
        }
    }

    fn repeats(self, planes: &[f32]) -> Read<Repeats> {
        let (Some(first), Some(last)) = (planes.first(), planes.last()) else {
            return Err(Misprint::Planes);
        };

        if self != Self::WhereItPoints && planes.len() == 1 {
            return Err(Misprint::Planes);
        }

        if self != Self::WhereItPoints {
            return Ok(if is_the_same(*first, 0.0) {
                Repeats::AcrossTheMiddle
            } else {
                Repeats::Never
            });
        }

        if planes.len() == 1 {
            return Ok(Repeats::AllAround);
        }

        if is_the_same(*first, QUARTER) && is_the_same(*last, 3.0 * QUARTER) {
            return Ok(Repeats::EachHalfFromTheQuarter);
        }

        if !is_the_same(*first, 0.0) {
            return Err(Misprint::Planes);
        }

        if is_the_same(*last, QUARTER) {
            Ok(Repeats::EachQuarter)
        } else if is_the_same(*last, HALF) {
            Ok(Repeats::EachHalf)
        } else if *last > HALF {
            Ok(Repeats::Never)
        } else {
            Err(Misprint::Planes)
        }
    }
}

impl Repeats {
    fn folded(self, angle: f32) -> f32 {
        match self {
            Self::AllAround => 0.0,

            Self::EachQuarter => {
                let half = Self::EachHalf.folded(angle);

                if half > QUARTER { HALF - half } else { half }
            }

            Self::EachHalf if angle > HALF => WHOLE - angle,
            Self::EachHalfFromTheQuarter if angle < QUARTER => HALF - angle,
            Self::EachHalfFromTheQuarter if angle > 3.0 * QUARTER => WHOLE + HALF - angle,
            Self::AcrossTheMiddle => angle.abs(),
            Self::EachHalf | Self::EachHalfFromTheQuarter | Self::Never => angle,
        }
    }
}

fn between(angles: &[f32], angle: f32) -> Option<Between> {
    let first = angles.first()?;
    let last = angles.last()?;

    if angle < first - DEGREES_TOLD_APART || angle > last + DEGREES_TOLD_APART {
        return None;
    }

    let after = angles
        .partition_point(|one| *one < angle)
        .clamp(1, angles.len() - 1);
    let before = after - 1;

    Some(Between {
        before,
        after,
        share: ((angle - angles[before]) / (angles[after] - angles[before])).clamp(0.0, 1.0),
    })
}

impl Measured {
    fn is_the_same_all_around(&self) -> bool {
        self.repeats == Repeats::AllAround
    }

    fn plane_at(&self, angle: f32) -> Option<Between> {
        if self.is_the_same_all_around() {
            return Some(Between {
                before: 0,
                after: 0,
                share: 0.0,
            });
        }

        let last = self.horizontal.len() - 1;
        let gap = WHOLE - self.horizontal[last];
        let goes_all_around = self.turns == TurnsAbout::WhereItPoints;

        if goes_all_around && self.repeats == Repeats::Never && angle > self.horizontal[last] {
            return Some(Between {
                before: last,
                after: 0,
                share: ((angle - self.horizontal[last]) / gap).clamp(0.0, 1.0),
            });
        }

        between(&self.horizontal, angle)
    }

    pub(crate) fn candela_toward(&self, [right, up, ahead]: [f32; 3]) -> f32 {
        let (down, around) = match self.turns {
            TurnsAbout::WhereItPoints => (
                right.hypot(up).atan2(ahead).to_degrees(),
                up.atan2(right).to_degrees().rem_euclid(WHOLE),
            ),

            TurnsAbout::ItsBreadth => (
                up.atan2(ahead).to_degrees(),
                right.atan2(up.hypot(ahead)).to_degrees(),
            ),

            TurnsAbout::ItsHeight => (
                up.atan2(right.hypot(ahead)).to_degrees(),
                right.atan2(ahead).to_degrees(),
            ),
        };
        let is_mirrored_down = self.turns != TurnsAbout::WhereItPoints
            && self
                .vertical
                .first()
                .is_some_and(|first| is_the_same(*first, 0.0));

        let down = if is_mirrored_down { down.abs() } else { down };

        let Some(plane) = self.plane_at(self.repeats.folded(around)) else {
            return 0.0;
        };

        [
            (plane.before, 1.0 - plane.share),
            (plane.after, plane.share),
        ]
        .into_iter()
        .map(|(plane, share)| share * self.candela_in(plane, down))
        .sum()
    }

    fn candela_in(&self, plane: usize, down: f32) -> f32 {
        let along = self.vertical.len();
        let candela = &self.candela[plane * along..][..along];

        between(&self.vertical, down).map_or(0.0, |found| {
            candela[found.before] + (candela[found.after] - candela[found.before]) * found.share
        })
    }
}

fn in_lines(bytes: &[u8]) -> Cow<'_, str> {
    let text = String::from_utf8_lossy(bytes);

    if text.contains('\n') {
        text
    } else {
        Cow::Owned(text.replace('\r', "\n"))
    }
}

pub(crate) fn read(bytes: &[u8]) -> Result<(Measured, Photometry)> {
    let text = in_lines(bytes);
    let mut lines = text.trim_start_matches(BYTE_ORDER_MARK).lines().enumerate();
    let mut last = 0;

    let tilt = lines.by_ref().find_map(|(number, line)| {
        last = number as u32 + 1;

        after_tilt(line)
    });
    let told_at = |line: u32| move |why| Error::MisprintedPhotometry { line, why };

    let tilt = tilt.ok_or(Misprint::NoTilt).map_err(told_at(last))?;

    let mut numbers = Numbers {
        lines,
        words: "".split(parts_numbers as fn(char) -> bool),
        line: last,
    };

    let dims = if tilt.eq_ignore_ascii_case(TILT_FOLLOWS) {
        numbers.passes_over_how_it_dims_leant_over()
    } else {
        Ok(())
    };

    dims.and_then(|()| numbers.measured())
        .and_then(|measured| {
            let photometry = Photometry::of(&measured).ok_or(Misprint::Dark)?;

            Ok((measured, photometry))
        })
        .map_err(|why| told_at(numbers.line)(why))
}

pub fn photometry_of(path: &Path) -> Result<Photometry> {
    let reading = |source| Error::Reading {
        path: path.to_owned(),
        source,
    };
    let bytes = files::bytes_of(path).map_err(reading)?;

    if bytes > MOST_BYTES {
        return Err(Error::TooLarge {
            path: path.to_owned(),
            bytes,
            most: MOST_BYTES,
        });
    }

    read(&files::read(path).map_err(reading)?).map(|(_, photometry)| photometry)
}
