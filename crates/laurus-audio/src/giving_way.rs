use std::{array::from_fn, mem};

use crate::{
    RATE,
    mixer::{Block, FADES_OVER},
};

pub const MOST_GROUPS: usize = 16;
const DECIBELS_OF_TEN_TIMES: f32 = 20.0;
const SECONDS_OF_A_BLOCK: f32 = Block::FRAMES as f32 / RATE as f32;
const _: () = assert!(MOST_GROUPS <= u16::BITS as usize);

pub(crate) type Families = [Option<Group>; MOST_GROUPS];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Group(usize);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Way {
    pub decibels: f32,
    pub over: f32,
    pub comes_back_over: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ways {
    given: [[Way; MOST_GROUPS]; MOST_GROUPS],
    of: Families,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slope {
    from: f32,
    a_frame: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Sinking {
    way: Way,
    whole: f32,
    sunk: f32,
}

#[derive(Debug, Default)]
pub struct GivingWay {
    sinking: [[Sinking; MOST_GROUPS]; MOST_GROUPS],
    sunk: [f32; MOST_GROUPS],
    is_well_heard: [bool; MOST_GROUPS],
    of: Families,
    is_at_rest: bool,
}

fn heard_within(is_well_heard: [bool; MOST_GROUPS], of: &Families) -> [u16; MOST_GROUPS] {
    let mut within = [0; MOST_GROUPS];

    for (number, (is_well_heard, of)) in is_well_heard.into_iter().zip(of).enumerate() {
        if is_well_heard {
            within[number] |= 1 << number;

            if let Some(of) = of {
                within[of.0] |= 1 << number;
            }
        }
    }

    within
}

fn share_of(sunk: f32) -> f32 {
    if sunk <= 0.0 {
        1.0
    } else {
        10.0_f32.powf(-sunk / DECIBELS_OF_TEN_TIMES)
    }
}

impl Group {
    pub const fn numbered(number: usize) -> Option<Self> {
        if number < MOST_GROUPS {
            Some(Self(number))
        } else {
            None
        }
    }

    pub(crate) const fn number(self) -> usize {
        self.0
    }
}

impl Ways {
    pub fn is_of(&mut self, group: Group, another: Group) {
        if group != another {
            self.of[group.0] = Some(another);
        }
    }

    pub fn gives(&mut self, group: Group, to: Group, way: Way) {
        let held = &mut self.given[group.0][to.0];

        if group != to && way.decibels > held.decibels {
            *held = way;
        }
    }

    pub(crate) fn of(&self, group: Group, to: Group) -> Way {
        self.given[group.0][to.0]
    }

    pub(crate) fn takes(&mut self, group: Group, to: Group, way: Way) {
        self.given[group.0][to.0] = way;
    }

    pub(crate) const fn families(&self) -> Families {
        self.of
    }

    pub(crate) const fn takes_families(&mut self, of: Families) {
        self.of = of;
    }

    pub(crate) fn every() -> impl Iterator<Item = (Group, Group)> {
        (0..MOST_GROUPS).flat_map(|group| (0..MOST_GROUPS).map(move |to| (Group(group), Group(to))))
    }
}

impl Slope {
    pub const LEVEL: Self = Self {
        from: 1.0,
        a_frame: 0.0,
    };

    fn between(from: f32, to: f32) -> Self {
        Self {
            from,
            a_frame: (to - from) / Block::FRAMES as f32,
        }
    }

    pub fn at(self, frame: usize) -> f32 {
        self.from + self.a_frame * frame as f32
    }

    #[must_use]
    pub fn after(self, frames: usize) -> Self {
        Self {
            from: self.at(frames),
            ..self
        }
    }
}

impl Sinking {
    fn follows(&mut self, way: Way) {
        self.whole = way.decibels.max(self.sunk);
        self.way = if way.decibels > 0.0 {
            way
        } else {
            Way {
                decibels: 0.0,
                ..self.way
            }
        };
    }

    fn goes_on(&mut self, is_well_heard: bool) -> f32 {
        let wanted = if is_well_heard {
            self.way.decibels
        } else {
            0.0
        };
        let over = if wanted > self.sunk {
            self.way.over
        } else {
            self.way.comes_back_over
        };

        if self.sunk <= self.way.decibels {
            self.whole = self.way.decibels;
        }

        let a_block = self.whole * SECONDS_OF_A_BLOCK / over.max(FADES_OVER);

        self.sunk = if self.sunk < wanted {
            (self.sunk + a_block).min(wanted)
        } else {
            (self.sunk - a_block).max(wanted)
        };

        self.sunk
    }
}

impl GivingWay {
    pub fn follows(&mut self, group: Group, to: Group, way: Way) {
        self.sinking[group.0][to.0].follows(way);
        self.is_at_rest = false;
    }

    pub const fn is_well_heard(&mut self, group: Group) {
        self.is_well_heard[group.0] = true;
    }

    pub(crate) const fn are_of(&mut self, of: Families) {
        self.of = of;
    }

    pub fn goes_on(&mut self) -> [Slope; MOST_GROUPS] {
        let is_well_heard = mem::take(&mut self.is_well_heard);

        if self.is_at_rest {
            return [Slope::LEVEL; MOST_GROUPS];
        }

        let was = self.sunk;

        let heard_within = heard_within(is_well_heard, &self.of);
        let every_sinking = self.sunk.iter_mut().zip(&mut self.sinking);

        for (number, (sunk, sinking)) in every_sinking.enumerate() {
            let others = !(1 << number);

            *sunk = sinking
                .iter_mut()
                .zip(heard_within)
                .map(|(sinking, heard)| sinking.goes_on(heard & others != 0))
                .fold(0.0, f32::max);
        }

        self.is_at_rest = self
            .sinking
            .iter()
            .flatten()
            .all(|sinking| sinking.way.decibels <= 0.0 && sinking.sunk <= 0.0);

        from_fn(|group| Slope::between(share_of(was[group]), share_of(self.sunk[group])))
    }
}

pub fn of_group(slopes: &[Slope; MOST_GROUPS], group: Option<Group>) -> Slope {
    group.map_or(Slope::LEVEL, |group| slopes[group.0])
}

#[cfg(test)]
mod tests;
