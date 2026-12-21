use std::{collections::BTreeMap, str};

use laurus_input::{FromAfar, Player, Word, is_a_word};
use laurus_net::PART_BYTES;

pub type Holds = BTreeMap<Word, FromAfar>;

pub const MOST_ACTIONS: usize = 64;
pub const MOST_NAME_BYTES: usize = 64;
pub const FARTHEST: f32 = 1.0e4;
pub const ROOM: usize = PART_BYTES - 1;
const HELD: u8 = 1;
const LEANS: u8 = 2;
const NOBODY: u8 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Garbled {
    TooLong { bytes: usize },
    Short,
    TooMany { actions: u8 },
    NameLength { bytes: u8 },
    NotAWord,
    Twice,
    Flags(u8),
    NotFinite,
    TooFar,
    Trailing { bytes: usize },
    NoSuchPlayer(u8),
}

#[derive(Debug, PartialEq)]
pub struct Written {
    pub bytes: Vec<u8>,
    pub left_out: usize,
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn taken(&mut self, count: usize) -> Result<&'a [u8], Garbled> {
        let (taken, rest) = self.0.split_at_checked(count).ok_or(Garbled::Short)?;

        self.0 = rest;

        Ok(taken)
    }

    fn byte(&mut self) -> Result<u8, Garbled> {
        Ok(self.taken(1)?[0])
    }

    fn number(&mut self) -> Result<f32, Garbled> {
        let bytes: [u8; 4] = self.taken(4)?.try_into().map_err(|_| Garbled::Short)?;
        let number = f32::from_le_bytes(bytes);

        if !number.is_finite() {
            Err(Garbled::NotFinite)
        } else if number.abs() > FARTHEST {
            Err(Garbled::TooFar)
        } else {
            Ok(number)
        }
    }

    fn ended(&self) -> Result<(), Garbled> {
        match self.0.len() {
            0 => Ok(()),
            bytes => Err(Garbled::Trailing { bytes }),
        }
    }
}

fn within_bounds(number: f32) -> f32 {
    if number.is_finite() {
        number.clamp(-FARTHEST, FARTHEST)
    } else {
        0.0
    }
}

fn entry(action: &str, from: &FromAfar) -> Vec<u8> {
    let by = from.by.map(within_bounds);
    let leans = by != [0.0; 2];
    let flags = (u8::from(from.held) * HELD) | (u8::from(leans) * LEANS);
    let mut entry = Vec::with_capacity(action.len() + 11);

    entry.push(u8::try_from(action.len()).unwrap_or(u8::MAX));
    entry.extend_from_slice(action.as_bytes());
    entry.extend_from_slice(&[flags, from.presses]);

    if leans {
        for part in by {
            entry.extend_from_slice(&part.to_le_bytes());
        }
    }

    entry
}

pub fn written(holds: &Holds) -> Written {
    let mut bytes = vec![0];
    let mut count = 0_u8;
    let mut left_out = 0;

    for (action, from) in holds {
        let entry = entry(action, from);

        let fits = is_a_word(action)
            && action.len() <= MOST_NAME_BYTES
            && usize::from(count) < MOST_ACTIONS
            && bytes.len() + entry.len() <= ROOM;

        if fits {
            bytes.extend_from_slice(&entry);
            count += 1;
        } else {
            left_out += 1;
        }
    }

    bytes[0] = count;

    Written { bytes, left_out }
}

pub fn read(bytes: &[u8]) -> Result<Holds, Garbled> {
    if bytes.len() > ROOM {
        return Err(Garbled::TooLong { bytes: bytes.len() });
    }

    let mut reader = Reader(bytes);
    let mut holds = Holds::new();

    let actions = reader.byte()?;

    if usize::from(actions) > MOST_ACTIONS {
        return Err(Garbled::TooMany { actions });
    }

    for _ in 0..actions {
        let length = reader.byte()?;

        if length == 0 || usize::from(length) > MOST_NAME_BYTES {
            return Err(Garbled::NameLength { bytes: length });
        }

        let name = str::from_utf8(reader.taken(length.into())?)
            .ok()
            .filter(|name| is_a_word(name))
            .ok_or(Garbled::NotAWord)?;
        let flags = reader.byte()?;
        let presses = reader.byte()?;

        if flags & !(HELD | LEANS) != 0 {
            return Err(Garbled::Flags(flags));
        }

        let by = if flags & LEANS == 0 {
            [0.0; 2]
        } else {
            [reader.number()?, reader.number()?]
        };
        let from = FromAfar {
            held: flags & HELD != 0,
            presses,
            by,
        };

        if holds.insert(Word::from(name.to_owned()), from).is_some() {
            return Err(Garbled::Twice);
        }
    }

    reader.ended()?;

    Ok(holds)
}

pub fn seat_written(plays: Option<Player>) -> [u8; 1] {
    [plays.map_or(NOBODY, Player::number)]
}

pub fn seat_read(bytes: &[u8]) -> Result<Option<Player>, Garbled> {
    let mut reader = Reader(bytes);

    let number = reader.byte()?;

    reader.ended()?;

    match number {
        NOBODY => Ok(None),
        number => Player::numbered(number)
            .map(Some)
            .ok_or(Garbled::NoSuchPlayer(number)),
    }
}

#[cfg(test)]
mod tests;
