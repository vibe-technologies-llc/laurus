use std::str;

use laurus_color::{Chromaticity, Primaries};

use super::{Canvas, Told, whole_sky};
use crate::error::{Coded, Error, Result, Unsupported};

const BEGINNINGS: [&[u8]; 2] = [b"#?RADIANCE", b"#?RGBE"];
const LONGEST_LINE: usize = 1024;
const MOST_LINES: usize = 1024;
const RED_GREEN_AND_BLUE: &str = "32-bit_rle_rgbe";
const LEAST_WIDTH_IN_RUNS: usize = 8;
const MOST_WIDTH_IN_RUNS: usize = 0x7fff;
const LONGEST_OF_A_KIND: u8 = 128;
const DEEPEST_REPEAT: u32 = 24;
const BIAS: i32 = 128 + 8;

type Texel = [u8; 4];

struct Laid {
    width: u32,
    height: u32,
    from_below: bool,
    from_the_right: bool,
}

struct Left<'a>(&'a [u8]);

const fn damaged() -> Error {
    Error::DamagedPicture {
        coded: Coded::Radiance,
    }
}

pub fn is_radiance(bytes: &[u8]) -> bool {
    BEGINNINGS.iter().any(|begins| bytes.starts_with(begins))
}

fn primaries_of(said: &str) -> Option<Primaries> {
    let numbers: Vec<f64> = said
        .split_whitespace()
        .map(|number| {
            number
                .parse()
                .ok()
                .filter(|number: &f64| number.is_finite())
        })
        .collect::<Option<_>>()?;
    let ([red, green, blue, white], []) = numbers.as_chunks::<2>() else {
        return None;
    };

    let [red, green, blue, white] =
        [red, green, blue, white].map(|[x, y]| Chromaticity::at(*x, *y));

    Some(Primaries {
        red,
        green,
        blue,
        white,
    })
}

fn laid_as(line: &str) -> Result<Laid> {
    let mut words = line.split_whitespace();

    let mut side = || Some((words.next()?, words.next()?.parse::<u32>().ok()?));

    let (Some((down, height)), Some((across, width))) = (side(), side()) else {
        return Err(damaged());
    };

    let is_along = |word: &str, axis: &str| {
        word.strip_prefix(['-', '+'])
            .is_some_and(|named| named == axis)
    };

    if is_along(down, "X") && is_along(across, "Y") {
        return Err(Error::Unsupported(Unsupported::RadianceLaying));
    }

    if !is_along(down, "Y") || !is_along(across, "X") || words.next().is_some() {
        return Err(damaged());
    }

    Ok(Laid {
        width,
        height,
        from_below: down.starts_with('+'),
        from_the_right: across.starts_with('-'),
    })
}

impl<'a> Left<'a> {
    fn line(&mut self) -> Result<&'a str> {
        let end = self
            .0
            .iter()
            .take(LONGEST_LINE)
            .position(|byte| *byte == b'\n')
            .ok_or_else(damaged)?;
        let line = &self.0[..end];

        self.0 = &self.0[end + 1..];

        str::from_utf8(line)
            .map(|line| line.trim_end_matches('\r'))
            .map_err(|_| damaged())
    }

    fn taken(&mut self, count: usize) -> Result<&'a [u8]> {
        let (taken, left) = self.0.split_at_checked(count).ok_or_else(damaged)?;

        self.0 = left;

        Ok(taken)
    }

    fn texel(&mut self) -> Result<Texel> {
        self.taken(4)?.try_into().map_err(|_| damaged())
    }

    fn byte(&mut self) -> Result<u8> {
        Ok(self.taken(1)?[0])
    }

    fn row_of_runs(&mut self, row: &mut [Texel]) -> Result<()> {
        for channel in 0..4 {
            let mut at = 0;

            while at < row.len() {
                let count = self.byte()?;
                let repeats = count > LONGEST_OF_A_KIND;

                let count = usize::from(if repeats {
                    count - LONGEST_OF_A_KIND
                } else {
                    count
                });
                let filled = row
                    .get_mut(at..at + count)
                    .filter(|filled| !filled.is_empty())
                    .ok_or_else(damaged)?;

                if repeats {
                    let value = self.byte()?;

                    for texel in filled {
                        texel[channel] = value;
                    }
                } else {
                    for (texel, value) in filled.iter_mut().zip(self.taken(count)?) {
                        texel[channel] = *value;
                    }
                }

                at += count;
            }
        }

        Ok(())
    }

    fn row_of_repeats(&mut self, first: Texel, row: &mut [Texel]) -> Result<()> {
        let mut next = Some(first);
        let mut before = None;
        let mut at = 0;
        let mut shift = 0;

        while at < row.len() {
            let texel = match next.take() {
                Some(texel) => texel,
                None => self.texel()?,
            };

            if let [1, 1, 1, count] = texel {
                let before = before.ok_or_else(damaged)?;
                let count = if shift > DEEPEST_REPEAT {
                    return Err(damaged());
                } else {
                    (count as usize) << shift
                };

                row.get_mut(at..at + count)
                    .ok_or_else(damaged)?
                    .fill(before);
                at += count;
                shift += 8;
            } else {
                row[at] = texel;
                before = Some(texel);
                at += 1;
                shift = 0;
            }
        }

        Ok(())
    }

    fn row(&mut self, row: &mut [Texel]) -> Result<()> {
        let may_be_in_runs = (LEAST_WIDTH_IN_RUNS..=MOST_WIDTH_IN_RUNS).contains(&row.len());

        match self.texel()? {
            [2, 2, high, low] if may_be_in_runs && high < 128 => {
                if usize::from(u16::from_be_bytes([high, low])) != row.len() {
                    return Err(damaged());
                }

                self.row_of_runs(row)
            }

            first => self.row_of_repeats(first, row),
        }
    }
}

fn light_of([red, green, blue, exponent]: Texel) -> [f32; 3] {
    if exponent == 0 {
        return [0.0; 3];
    }

    let step = 2.0_f64.powi(i32::from(exponent) - BIAS);

    [red, green, blue].map(|part| (f64::from(part) * step) as f32)
}

pub fn read_onto(canvas: &mut impl Canvas, bytes: &[u8]) -> Result<Told> {
    let mut left = Left(bytes);
    let mut primaries = Primaries::BT709;
    let mut lines = 0;

    loop {
        let line = left.line()?;

        lines += 1;

        if line.is_empty() {
            break;
        }

        if lines > MOST_LINES {
            return Err(damaged());
        }

        if let Some(format) = line.strip_prefix("FORMAT=")
            && format.trim() != RED_GREEN_AND_BLUE
        {
            return Err(Error::Unsupported(Unsupported::RadianceColours));
        }

        if let Some(said) = line.strip_prefix("PRIMARIES=") {
            primaries = primaries_of(said).ok_or_else(damaged)?;
        }
    }

    let Laid {
        width,
        height,
        from_below,
        from_the_right,
    } = laid_as(left.line()?)?;

    whole_sky(width, height)?;

    canvas.is_as_large_as(width, height);

    let mut row = vec![[0; 4]; width as usize];
    let mut lit = vec![[0.0; 3]; width as usize];

    for read in 0..height as usize {
        left.row(&mut row)?;

        if from_the_right {
            row.reverse();
        }

        for (lit, texel) in lit.iter_mut().zip(&row) {
            *lit = light_of(*texel);
        }

        let down = if from_below {
            height as usize - 1 - read
        } else {
            read
        };

        canvas.takes([0, down], &lit).ok_or_else(damaged)?;
    }

    Ok(Told {
        width,
        height,
        primaries,
        coded: Coded::Radiance,
    })
}
