use std::{collections::BTreeMap, str};

use glam::Vec3;
use laurus_input::{FromAfar, Player, Word, is_a_word};
use laurus_net::PART_BYTES;
use laurus_scene::{Packs, Unpacked, Unpacking};

use crate::net::moves::flag;

pub type Holds = BTreeMap<Word, FromAfar>;

pub const MOST_ACTIONS: usize = 64;
pub const MOST_NAME_BYTES: usize = 64;
pub const MOST_STEPS_TOLD: usize = 6;
pub const FARTHEST: f32 = 1.0e4;
pub const ROOM: usize = PART_BYTES - 1;

const PARTS_OF_A_METRE: f32 = 1024.0;
const FURTHEST_WISH: i64 = (FARTHEST * PARTS_OF_A_METRE) as i64;
const TURNS_OF_A_BEARING: f32 = 65_536.0;
const TURNS_OF_A_PITCH: f32 = 32_767.0;

const HELD: u8 = 1;
const LEANS: u8 = 2;
const NOBODY: u8 = 0;

const HOLDS_THE_SAME: u8 = 1;
const WALKS: u8 = 1 << 1;
const WISHES_THE_SAME: u8 = 1 << 2;
const CROUCHES: u8 = 1 << 3;
const LEAPS: u8 = 1 << 4;
const LOOKS: u8 = 1 << 5;
const EVERY_FLAG: u8 = HOLDS_THE_SAME | WALKS | WISHES_THE_SAME | CROUCHES | LEAPS | LOOKS;

const BYTES_OF_AN_ACTION: usize = 10;
const BYTES_BESIDE_THE_ACTIONS: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Garbled {
    Unpacking(Unpacking),
    TooLong { bytes: usize },
    TooMany { actions: u8 },
    TooManySteps { steps: u8 },
    BeforeTheFirst { number: u32, steps: u8 },
    NameLength { bytes: u8 },
    NotAWord,
    Twice,
    Flags(u8),
    TooFar,
    NoSuchPlayer(u8),
}

#[derive(Debug, PartialEq)]
pub struct Written {
    pub bytes: Vec<u8>,
    pub left_out: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wish {
    way: [i64; 3],
    leaps: f32,
    pub crouches: bool,
    looks: Option<[u16; 2]>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stepped {
    pub number: u32,
    pub holds: Holds,
    pub walks: Option<Wish>,
}

impl From<Unpacking> for Garbled {
    fn from(source: Unpacking) -> Self {
        Self::Unpacking(source)
    }
}

fn within_bounds(number: f32) -> f32 {
    if number.is_finite() {
        number.clamp(-FARTHEST, FARTHEST)
    } else {
        0.0
    }
}

fn single_within_bounds(bytes: &mut Unpacked<'_>) -> Result<f32, Garbled> {
    let number = bytes.single()?;

    if number.abs() > FARTHEST {
        Err(Garbled::TooFar)
    } else {
        Ok(number)
    }
}

impl Wish {
    pub fn of(wanted: Vec3, leaps: f32, crouches: bool, looks: Option<[f32; 2]>) -> Self {
        Self {
            way: wanted
                .to_array()
                .map(|along| (within_bounds(along) * PARTS_OF_A_METRE).round() as i64),
            leaps: within_bounds(leaps).max(0.0),
            crouches,
            looks: looks.map(|[bearing, pitch]| {
                let turned = within_bounds(bearing).rem_euclid(360.0) / 360.0;
                let raised = within_bounds(pitch).clamp(-90.0, 90.0) / 90.0;

                [
                    (turned * TURNS_OF_A_BEARING).round() as u32 as u16,
                    ((raised * TURNS_OF_A_PITCH).round() as i16) as u16,
                ]
            }),
        }
    }

    pub fn wanted(&self) -> Vec3 {
        Vec3::from(self.way.map(|along| along as f32 / PARTS_OF_A_METRE))
    }

    pub const fn leaps(&self) -> f32 {
        self.leaps
    }

    pub fn looks(&self) -> Option<[f32; 2]> {
        self.looks.map(|[bearing, pitch]| {
            [
                f32::from(bearing) * 360.0 / TURNS_OF_A_BEARING,
                (f32::from(pitch as i16) * 90.0 / TURNS_OF_A_PITCH).clamp(-90.0, 90.0),
            ]
        })
    }

    fn flags(&self) -> u8 {
        WALKS
            | flag(CROUCHES, self.crouches)
            | flag(LEAPS, self.leaps > 0.0)
            | flag(LOOKS, self.looks.is_some())
    }

    fn packed(&self, into: &mut Vec<u8>) {
        for along in self.way {
            into.pack_whole_number(along);
        }

        if self.leaps > 0.0 {
            into.extend_from_slice(&self.leaps.to_le_bytes());
        }

        for part in self.looks.into_iter().flatten() {
            into.extend_from_slice(&part.to_le_bytes());
        }
    }

    fn unpacked(flags: u8, bytes: &mut Unpacked<'_>) -> Result<Self, Garbled> {
        let mut way = [0; 3];

        for along in &mut way {
            *along = bytes.whole_number()?;

            if along.unsigned_abs() > FURTHEST_WISH as u64 {
                return Err(Garbled::TooFar);
            }
        }

        let leaps = if flags & LEAPS == 0 {
            0.0
        } else {
            let leaps = single_within_bounds(bytes)?;

            if leaps <= 0.0 {
                return Err(Garbled::Flags(flags));
            }

            leaps
        };
        let looks = if flags & LOOKS == 0 {
            None
        } else {
            Some([bytes.short()?, bytes.short()?])
        };

        Ok(Self {
            way,
            leaps,
            crouches: flags & CROUCHES != 0,
            looks,
        })
    }
}

fn held_packed(from: &FromAfar, into: &mut Vec<u8>) {
    let by = from.by.map(within_bounds);
    let leans = by != [0.0; 2];
    let flags = flag(HELD, from.held) | flag(LEANS, leans);

    into.extend_from_slice(&[flags, from.presses]);

    if leans {
        for part in by {
            into.extend_from_slice(&part.to_le_bytes());
        }
    }
}

fn held_unpacked(bytes: &mut Unpacked<'_>) -> Result<FromAfar, Garbled> {
    let flags = bytes.byte()?;
    let presses = bytes.byte()?;

    if flags & !(HELD | LEANS) != 0 {
        return Err(Garbled::Flags(flags));
    }

    let by = if flags & LEANS == 0 {
        [0.0; 2]
    } else {
        [single_within_bounds(bytes)?, single_within_bounds(bytes)?]
    };

    Ok(FromAfar {
        held: flags & HELD != 0,
        presses,
        by,
    })
}

fn names_told(holds: &Holds) -> Vec<&Word> {
    let mut room = ROOM - BYTES_BESIDE_THE_ACTIONS;

    holds
        .keys()
        .filter(|action| is_a_word(action) && action.len() <= MOST_NAME_BYTES)
        .filter(|action| {
            let takes = 1 + action.len() + BYTES_OF_AN_ACTION;
            let fits = takes <= room;

            if fits {
                room -= takes;
            }

            fits
        })
        .take(MOST_ACTIONS)
        .collect()
}

fn steps_packed(names: &[&Word], steps: &[Stepped]) -> Vec<u8> {
    let mut bytes = vec![names.len() as u8];

    for name in names {
        bytes.push(name.len() as u8);
        bytes.extend_from_slice(name.as_bytes());
    }

    bytes.push(steps.len() as u8);
    bytes.pack_count(steps.last().map_or(0, |step| step.number).into());

    let held = |step: &Stepped, name: &Word| step.holds.get(name).copied().unwrap_or_default();
    let mut before: Option<&Stepped> = None;

    for step in steps {
        let holds_the_same = before.is_some_and(|before| {
            names
                .iter()
                .all(|name| held(before, name) == held(step, name))
        });
        let wishes_the_same = before.is_some_and(|before| before.walks == step.walks);

        let flags = step.walks.map_or(0, |wish| wish.flags())
            | flag(HOLDS_THE_SAME, holds_the_same)
            | flag(WISHES_THE_SAME, wishes_the_same);

        bytes.push(flags);

        if !holds_the_same {
            for name in names {
                held_packed(&held(step, name), &mut bytes);
            }
        }

        if !wishes_the_same && let Some(wish) = &step.walks {
            wish.packed(&mut bytes);
        }

        before = Some(step);
    }

    bytes
}

pub fn written(steps: &[Stepped]) -> Written {
    let Some(newest) = steps.last() else {
        return Written {
            bytes: vec![0; 3],
            left_out: 0,
        };
    };

    let names = names_told(&newest.holds);
    let alike = steps
        .iter()
        .rev()
        .take(MOST_STEPS_TOLD)
        .take_while(|step| step.holds.keys().eq(newest.holds.keys()))
        .count();

    let bytes = (1..=alike)
        .rev()
        .map(|told| steps_packed(&names, &steps[steps.len() - told..]))
        .find(|bytes| bytes.len() <= ROOM)
        .unwrap_or_default();

    Written {
        bytes,
        left_out: newest.holds.len() - names.len(),
    }
}

fn names_unpacked(bytes: &mut Unpacked<'_>) -> Result<Vec<Word>, Garbled> {
    let actions = bytes.byte()?;

    if usize::from(actions) > MOST_ACTIONS {
        return Err(Garbled::TooMany { actions });
    }

    let mut names: Vec<Word> = Vec::with_capacity(actions.into());

    for _ in 0..actions {
        let length = bytes.byte()?;

        if length == 0 || usize::from(length) > MOST_NAME_BYTES {
            return Err(Garbled::NameLength { bytes: length });
        }

        let name = str::from_utf8(bytes.taken(length.into())?)
            .ok()
            .filter(|name| is_a_word(name))
            .ok_or(Garbled::NotAWord)?;

        if names.iter().any(|known| known == name) {
            return Err(Garbled::Twice);
        }

        names.push(name.to_owned().into());
    }

    Ok(names)
}

pub fn read(bytes: &[u8]) -> Result<Vec<Stepped>, Garbled> {
    if bytes.len() > ROOM {
        return Err(Garbled::TooLong { bytes: bytes.len() });
    }

    let mut bytes = Unpacked(bytes);

    let names = names_unpacked(&mut bytes)?;
    let count = bytes.byte()?;
    let newest = bytes.small_count()?;

    if usize::from(count) > MOST_STEPS_TOLD {
        return Err(Garbled::TooManySteps { steps: count });
    }

    let first = (newest + 1)
        .checked_sub(count.into())
        .filter(|_| newest < u32::MAX)
        .ok_or(Garbled::BeforeTheFirst {
            number: newest,
            steps: count,
        })?;
    let mut steps: Vec<Stepped> = Vec::with_capacity(count.into());

    for number in first..first + u32::from(count) {
        let flags = bytes.byte()?;
        let before = steps.last();

        let copies = flags & (HOLDS_THE_SAME | WISHES_THE_SAME) != 0;

        if flags & !EVERY_FLAG != 0 || copies && before.is_none() {
            return Err(Garbled::Flags(flags));
        }

        let holds = match before {
            Some(before) if flags & HOLDS_THE_SAME != 0 => before.holds.clone(),

            _ => names
                .iter()
                .map(|name| Ok((name.clone(), held_unpacked(&mut bytes)?)))
                .collect::<Result<_, Garbled>>()?,
        };
        let walks = match before {
            Some(before) if flags & WISHES_THE_SAME != 0 => {
                let is_as_flagged = before.walks.map_or(0, |wish| wish.flags())
                    == flags & !(HOLDS_THE_SAME | WISHES_THE_SAME);

                if !is_as_flagged {
                    return Err(Garbled::Flags(flags));
                }

                before.walks
            }

            _ if flags & WALKS != 0 => Some(Wish::unpacked(flags, &mut bytes)?),
            _ if flags & (CROUCHES | LEAPS | LOOKS) != 0 => return Err(Garbled::Flags(flags)),
            _ => None,
        };

        steps.push(Stepped {
            number,
            holds,
            walks,
        });
    }

    bytes.ended()?;

    Ok(steps)
}

pub fn seat_written(plays: Option<Player>) -> [u8; 1] {
    [plays.map_or(NOBODY, Player::number)]
}

pub fn seat_read(bytes: &[u8]) -> Result<Option<Player>, Garbled> {
    let mut bytes = Unpacked(bytes);

    let number = bytes.byte()?;

    bytes.ended()?;

    match number {
        NOBODY => Ok(None),
        number => Player::numbered(number)
            .map(Some)
            .ok_or(Garbled::NoSuchPlayer(number)),
    }
}

#[cfg(test)]
mod tests;
