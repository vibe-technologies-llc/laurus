use std::{borrow::Cow, ops::Range};

use laurus_core::span;
use rayon::prelude::*;

use crate::error::{Error, Result};

pub const NONE: u32 = u32::MAX;

const BYTES_AT_A_TIME: usize = 1 << 21;
const FAR_FROM_THE_ORIGIN: f64 = 1024.0;
const PARTS_OF_A_PLACE: usize = 3;
const PARTS_OF_A_PLACE_WITH_A_COLOUR: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Misspelt {
    #[error("something else than the numbers that belong there")]
    Numbers,
    #[error("a place that is not finite")]
    NotFinite,
    #[error("a face at place {0}, which the file does not have")]
    NoSuchPlace(i64),
    #[error("a size that cannot be counted")]
    Uncountable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corner {
    pub place: u32,
    pub spot: u32,
    pub normal: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Says {
    Object(String),
    Group(String),
    Material(String),
    Smooth(u32),
}

#[derive(Debug, Default)]
pub struct Scanned {
    pub origin: [f32; 3],
    pub places: Vec<[f32; 3]>,
    pub tints: Vec<[f32; 3]>,
    pub spots: Vec<[f32; 2]>,
    pub normals: Vec<[f32; 3]>,
    pub corners: Vec<Corner>,
    pub ends: Vec<u32>,
    pub says: Vec<(u32, Says)>,
    pub curves: usize,
}

#[derive(Clone, Copy, Debug, Default)]
struct Count {
    places: usize,
    spots: usize,
    normals: usize,
    faces: usize,
    corners: usize,
    curves: usize,
    has_tints: bool,
}

struct Filling<'a> {
    from: Count,
    all: Count,
    origin: [f64; 3],
    places: &'a mut [[f32; 3]],
    tints: &'a mut [[f32; 3]],
    spots: &'a mut [[f32; 2]],
    normals: &'a mut [[f32; 3]],
    corners: &'a mut [Corner],
    ends: &'a mut [u32],
    says: Vec<(u32, Says)>,
    done: Count,
}

type Read<T> = std::result::Result<T, Misspelt>;

pub struct Line<'a> {
    pub word: &'a [u8],
    pub rest: &'a [u8],
}

const fn ends_a_line(byte: u8) -> bool {
    matches!(byte, b'\n' | b'\r')
}

fn goes_on(line: &[u8]) -> bool {
    line.last() == Some(&b'\\')
}

fn first_line(text: &[u8]) -> usize {
    let mut from = 0;

    loop {
        let ends = text[from..].iter().position(|byte| ends_a_line(*byte));
        let Some(end) = ends.map(|at| from + at) else {
            return text.len();
        };

        if !goes_on(&text[..end]) {
            return end;
        }

        let is_a_pair = text[end..].starts_with(b"\r\n");

        from = end + if is_a_pair { 2 } else { 1 };
    }
}

pub fn lines(text: &[u8]) -> impl Iterator<Item = (usize, Line<'_>)> {
    let mut at = 0;

    std::iter::from_fn(move || {
        while at < text.len() {
            let begins = at;
            let line = &text[at..at + first_line(&text[at..])];

            at += line.len() + 1;

            let line = line.trim_ascii();

            if line.is_empty() || line[0] == b'#' {
                continue;
            }

            let word = line
                .iter()
                .position(|byte| byte.is_ascii_whitespace())
                .unwrap_or(line.len());

            return Some((
                begins,
                Line {
                    word: &line[..word],
                    rest: line[word..].trim_ascii_start(),
                },
            ));
        }

        None
    })
}

impl<'a> Line<'a> {
    pub fn words(&self) -> impl Iterator<Item = &'a [u8]> + use<'a> {
        self.rest
            .split(|byte| byte.is_ascii_whitespace())
            .map(|word| word.strip_suffix(b"\\").unwrap_or(word))
            .filter(|word| !word.is_empty())
    }

    pub fn name(&self) -> Cow<'a, str> {
        String::from_utf8_lossy(self.rest)
    }
}

pub fn number(word: &[u8]) -> Option<f64> {
    std::str::from_utf8(word).ok()?.parse().ok()
}

fn whole(word: &[u8]) -> Option<i64> {
    let (is_back, digits) = match word {
        [b'-', digits @ ..] => (true, digits),
        [b'+', digits @ ..] | digits => (false, digits),
    };

    if digits.is_empty() {
        return None;
    }

    let mut value = 0_i64;

    for digit in digits {
        if !digit.is_ascii_digit() {
            return None;
        }

        value = value
            .checked_mul(10)?
            .checked_add(i64::from(digit - b'0'))?;
    }

    Some(if is_back { -value } else { value })
}

fn told_from(counted: i64, before: usize, all: usize) -> Option<u32> {
    let index = if counted < 0 {
        before as i64 + counted
    } else {
        counted - 1
    };

    u32::try_from(index)
        .ok()
        .filter(|index| (*index as usize) < all)
}

impl Count {
    fn of(text: &[u8]) -> Self {
        let mut count = Self::default();

        for (_, line) in lines(text) {
            match line.word {
                b"v" => {
                    count.places += 1;
                    count.has_tints =
                        count.has_tints || line.words().count() >= PARTS_OF_A_PLACE_WITH_A_COLOUR;
                }

                b"vt" => count.spots += 1,
                b"vn" => count.normals += 1,

                b"f" | b"fo" => {
                    let corners = line.words().count();

                    if corners >= 3 {
                        count.faces += 1;
                        count.corners += corners;
                    }
                }

                b"curv" | b"curv2" | b"surf" | b"l" | b"p" => count.curves += 1,
                _ => {}
            }
        }

        count
    }

    fn and(self, other: Self) -> Self {
        Self {
            places: self.places + other.places,
            spots: self.spots + other.spots,
            normals: self.normals + other.normals,
            faces: self.faces + other.faces,
            corners: self.corners + other.corners,
            curves: self.curves + other.curves,
            has_tints: self.has_tints || other.has_tints,
        }
    }

    fn can_be_numbered(&self) -> bool {
        [self.places, self.spots, self.normals, self.corners]
            .into_iter()
            .all(|count| count < NONE as usize)
    }
}

impl Filling<'_> {
    fn place(&mut self, line: &Line<'_>) -> Read<()> {
        let mut numbers = [0.0; PARTS_OF_A_PLACE_WITH_A_COLOUR];
        let mut found = 0;

        for (into, word) in numbers.iter_mut().zip(line.words()) {
            *into = number(word).ok_or(Misspelt::Numbers)?;
            found += 1;
        }

        if found < PARTS_OF_A_PLACE {
            return Err(Misspelt::Numbers);
        }

        let place = [0, 1, 2].map(|axis| (numbers[axis] - self.origin[axis]) as f32);

        if !place.iter().all(|part| part.is_finite()) {
            return Err(Misspelt::NotFinite);
        }

        self.places[self.done.places] = place;

        if let Some(tint) = self.tints.get_mut(self.done.places)
            && found == PARTS_OF_A_PLACE_WITH_A_COLOUR
        {
            *tint = [3, 4, 5].map(|part| numbers[part] as f32);
        }

        self.done.places += 1;

        Ok(())
    }

    fn corner(&self, word: &[u8]) -> Read<Corner> {
        let mut parts = word.split(|byte| *byte == b'/');

        let mut next = || {
            parts
                .next()
                .filter(|part| !part.is_empty())
                .map(|part| whole(part).ok_or(Misspelt::Numbers))
                .transpose()
        };

        let counted = next()?.ok_or(Misspelt::Numbers)?;
        let place = told_from(
            counted,
            self.from.places + self.done.places,
            self.all.places,
        )
        .ok_or(Misspelt::NoSuchPlace(counted))?;
        let spot =
            next()?.and_then(|at| told_from(at, self.from.spots + self.done.spots, self.all.spots));
        let normal = next()?
            .and_then(|at| told_from(at, self.from.normals + self.done.normals, self.all.normals));

        Ok(Corner {
            place,
            spot: spot.unwrap_or(NONE),
            normal: normal.unwrap_or(NONE),
        })
    }

    fn face(&mut self, line: &Line<'_>) -> Read<()> {
        if line.words().count() < 3 {
            return Ok(());
        }

        for word in line.words() {
            self.corners[self.done.corners] = self.corner(word)?;
            self.done.corners += 1;
        }

        self.ends[self.done.faces] = (self.from.corners + self.done.corners) as u32;
        self.done.faces += 1;

        Ok(())
    }

    fn says(&mut self, what: Says) {
        self.says
            .push(((self.from.faces + self.done.faces) as u32, what));
    }

    fn takes(&mut self, line: &Line<'_>) -> Read<()> {
        let or_nothing = |word: Option<&[u8]>| {
            word.and_then(number)
                .map(|number| number as f32)
                .filter(|number| number.is_finite())
                .unwrap_or(0.0)
        };

        match line.word {
            b"v" => self.place(line)?,

            b"vt" => {
                let mut words = line.words();

                self.spots[self.done.spots] = std::array::from_fn(|_| or_nothing(words.next()));
                self.done.spots += 1;
            }

            b"vn" => {
                let mut words = line.words();

                self.normals[self.done.normals] = std::array::from_fn(|_| or_nothing(words.next()));
                self.done.normals += 1;
            }

            b"f" | b"fo" => self.face(line)?,
            b"o" => self.says(Says::Object(line.name().into_owned())),
            b"g" => self.says(Says::Group(line.name().into_owned())),
            b"usemtl" => self.says(Says::Material(line.name().into_owned())),

            b"s" => {
                let group = line.words().next().and_then(whole).unwrap_or(0);

                self.says(Says::Smooth(group as u32));
            }

            _ => {}
        }

        Ok(())
    }

    fn reads(mut self, text: &[u8]) -> std::result::Result<Vec<(u32, Says)>, (usize, Misspelt)> {
        for (at, line) in lines(text) {
            self.takes(&line).map_err(|why| (at, why))?;
        }

        Ok(self.says)
    }
}

fn pieces_of(text: &[u8]) -> Vec<Range<usize>> {
    let mut pieces = Vec::new();
    let mut from = 0;

    while from < text.len() {
        let about = (from + BYTES_AT_A_TIME).min(text.len());
        let begins_a_line = text[from..about]
            .iter()
            .rposition(|byte| ends_a_line(*byte))
            .map_or(from, |at| from + at + 1);
        let mut to = begins_a_line;

        loop {
            to = (to + first_line(&text[to..]) + 1).min(text.len());

            if to >= about || to == text.len() {
                break;
            }
        }

        pieces.push(from..to);
        from = to;
    }

    pieces
}

pub fn lines_saying<'a>(text: &'a [u8], word: &[u8]) -> Vec<Line<'a>> {
    pieces_of(text)
        .into_par_iter()
        .flat_map_iter(|piece| lines(&text[piece]))
        .map(|(_, line)| line)
        .filter(|line| line.word == word)
        .collect()
}

fn origin_of(text: &[u8]) -> [f64; 3] {
    let first = lines(text).find(|(_, line)| line.word == b"v");
    let Some((_, line)) = first else {
        return [0.0; 3];
    };

    let mut words = line.words();

    let first: [f64; 3] = std::array::from_fn(|_| words.next().and_then(number).unwrap_or(0.0));
    let is_far = first
        .iter()
        .any(|part| part.is_finite() && part.abs() > FAR_FROM_THE_ORIGIN);

    if is_far {
        first.map(|part| f64::from(part.round() as f32))
    } else {
        [0.0; 3]
    }
}

fn split_off<'a, T>(left: &mut &'a mut [T], count: usize) -> &'a mut [T] {
    let (taken, rest) = std::mem::take(left).split_at_mut(count);

    *left = rest;

    taken
}

fn line_of(text: &[u8], at: usize) -> u64 {
    let before = &text[..at];
    let lines = before.iter().filter(|byte| **byte == b'\n').count();
    let of_an_old_mac = before.iter().filter(|byte| **byte == b'\r').count();

    1 + if lines == 0 { of_an_old_mac } else { lines } as u64
}

impl Scanned {
    pub fn of(text: &[u8]) -> Result<Self> {
        let _scans = span("scan an OBJ");

        let text = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(text);
        let pieces = pieces_of(text);

        let counts: Vec<Count> = pieces
            .par_iter()
            .map(|piece| Count::of(&text[piece.clone()]))
            .collect();
        let all = counts.iter().copied().fold(Count::default(), Count::and);

        if !all.can_be_numbered() {
            return Err(Error::MisspeltObj {
                line: 1,
                why: Misspelt::Uncountable,
            });
        }

        let origin = origin_of(text);
        let mut scanned = Self {
            origin: origin.map(|part| part as f32),
            places: vec![[0.0; 3]; all.places],
            tints: vec![[1.0; 3]; if all.has_tints { all.places } else { 0 }],
            spots: vec![[0.0; 2]; all.spots],
            normals: vec![[0.0; 3]; all.normals],
            corners: vec![
                Corner {
                    place: NONE,
                    spot: NONE,
                    normal: NONE
                };
                all.corners
            ],
            ends: vec![0; all.faces],
            says: Vec::new(),
            curves: all.curves,
        };

        let mut from = Count::default();
        let mut left = (
            &mut scanned.places[..],
            &mut scanned.tints[..],
            &mut scanned.spots[..],
            &mut scanned.normals[..],
            &mut scanned.corners[..],
            &mut scanned.ends[..],
        );

        let filling: Vec<Filling<'_>> = counts
            .iter()
            .map(|count| {
                let filling = Filling {
                    from,
                    all,
                    origin,
                    places: split_off(&mut left.0, count.places),
                    tints: split_off(&mut left.1, if all.has_tints { count.places } else { 0 }),
                    spots: split_off(&mut left.2, count.spots),
                    normals: split_off(&mut left.3, count.normals),
                    corners: split_off(&mut left.4, count.corners),
                    ends: split_off(&mut left.5, count.faces),
                    says: Vec::new(),
                    done: Count::default(),
                };

                from = from.and(*count);

                filling
            })
            .collect();

        let said: Vec<_> = filling
            .into_par_iter()
            .zip(&pieces)
            .map(|(filling, piece)| {
                filling
                    .reads(&text[piece.clone()])
                    .map_err(|(at, why)| (piece.start + at, why))
            })
            .collect();

        for said in said {
            let said = said.map_err(|(at, why)| Error::MisspeltObj {
                line: line_of(text, at),
                why,
            })?;

            scanned.says.extend(said);
        }

        Ok(scanned)
    }

    pub fn face(&self, face: u32) -> &[Corner] {
        let from = match face {
            0 => 0,
            _ => self.ends[face as usize - 1],
        };

        &self.corners[from as usize..self.ends[face as usize] as usize]
    }
}
