use std::{array, sync::Arc};

use crate::terrain::{
    Heights, MOST_LAID_OVER,
    heights::step_of,
    paged::Area,
    relief::{Cell, Relief},
};

const QUADS_DRAWN_TOGETHER: u32 = 32;
const SHARE_DRAWN_TOGETHER_AT_MOST: u32 = 4;
const ACROSS_THE_SIDES: usize = 3;
const SIDES: usize = ACROSS_THE_SIDES * ACROSS_THE_SIDES;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Side(usize);

#[derive(Clone, Debug, PartialEq)]
pub struct Sides<T>([Option<T>; SIDES]);

#[derive(Clone)]
pub struct Neighbour {
    pub relief: Arc<Relief>,
    pub covers: [Option<usize>; MOST_LAID_OVER],
}

pub type Beside = Sides<Neighbour>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Touched {
    pub within: Option<Area>,
    beside: Sides<Area>,
}

#[derive(Clone, Copy)]
struct Found {
    side: Side,
    at: [u32; 2],
}

impl Side {
    const ITSELF: Self = Self(SIDES / 2);

    pub fn all() -> impl Iterator<Item = Self> {
        (0..SIDES).map(Self).filter(|side| *side != Self::ITSELF)
    }

    pub const fn toward(self) -> [i32; 2] {
        [
            (self.0 % ACROSS_THE_SIDES) as i32 - 1,
            (self.0 / ACROSS_THE_SIDES) as i32 - 1,
        ]
    }

    pub const fn back(self) -> Self {
        Self(SIDES - 1 - self.0)
    }

    pub const fn of([right, down]: [i32; 2]) -> Self {
        Self(((down + 1) * ACROSS_THE_SIDES as i32 + right + 1) as usize)
    }
}

impl<T> Default for Sides<T> {
    fn default() -> Self {
        Self(array::from_fn(|_| None))
    }
}

impl<T> Sides<T> {
    pub const fn of(&self, side: Side) -> Option<&T> {
        self.0[side.0].as_ref()
    }

    pub fn from_each(mut one: impl FnMut(Side) -> Option<T>) -> Self {
        Self(array::from_fn(|side| {
            (Side(side) != Side::ITSELF)
                .then(|| one(Side(side)))
                .flatten()
        }))
    }

    pub fn is_empty(&self) -> bool {
        self.0.iter().all(Option::is_none)
    }
}

fn last_quads(of: &Heights) -> [u32; 2] {
    [of.wide() - 1, of.deep() - 1]
}

fn whereabouts(at: i64, quads: u32) -> impl Iterator<Item = (i32, u32)> {
    let quads = i64::from(quads);

    let own = (0..=quads).contains(&at).then_some((0, at));
    let before = (at <= 0).then_some((-1, (at + quads).max(0)));
    let after = (at >= quads).then_some((1, (at - quads).min(quads)));

    [own, before, after]
        .into_iter()
        .flatten()
        .map(|(toward, at)| (toward, at as u32))
}

fn places_of([x, z]: [i64; 2], [wide, deep]: [u32; 2]) -> impl Iterator<Item = Found> {
    whereabouts(z, deep).flat_map(move |(down, z)| {
        whereabouts(x, wide).map(move |(right, x)| Found {
            side: Side::of([right, down]),
            at: [x, z],
        })
    })
}

fn eased(quads_away: u32, over: u32) -> f32 {
    let left = 1.0 - (quads_away as f32 / over.max(1) as f32).min(1.0);

    left * left * (3.0 - 2.0 * left)
}

impl Heights {
    #[must_use]
    pub fn drawn_together_with(&self, beside: &Sides<Arc<Self>>) -> Option<Self> {
        let quads = last_quads(self);
        let [last_x, last_z] = quads;

        let is_alike = |other: &&Arc<Self>| other.is_as_large_as(self);
        let agreed = |x: u32, z: u32| {
            let (sum, held) = places_of([x, z].map(i64::from), quads)
                .filter_map(|Found { side, at: [x, z] }| {
                    if side == Side::ITSELF {
                        return Some(self.steps_at(x, z));
                    }

                    beside
                        .of(side)
                        .filter(is_alike)
                        .map(|other| other.steps_at(x, z))
                })
                .fold((0.0, 0.0), |(sum, held), step| (sum + step, held + 1.0));

            step_of(sum / held)
        };
        let off_by = |x: u32, z: u32| f32::from(agreed(x, z)) - self.steps_at(x, z);

        let is_off = (0..=last_x).any(|x| off_by(x, 0) != 0.0 || off_by(x, last_z) != 0.0)
            || (0..=last_z).any(|z| off_by(0, z) != 0.0 || off_by(last_x, z) != 0.0);

        if !is_off {
            return None;
        }

        let [over_x, over_z] = quads
            .map(|quads| (quads / SHARE_DRAWN_TOGETHER_AT_MOST).clamp(1, QUADS_DRAWN_TOGETHER));

        let drawn = |x: u32, z: u32| {
            if x == 0 || z == 0 || x == last_x || z == last_z {
                return agreed(x, z);
            }

            let across = [(0, eased(x, over_x)), (last_x, eased(last_x - x, over_x))];
            let down = [(0, eased(z, over_z)), (last_z, eased(last_z - z, over_z))];

            let from_the_edges: f32 = across
                .iter()
                .filter(|(_, share)| *share > 0.0)
                .map(|(edge, share)| off_by(*edge, z) * share)
                .chain(
                    down.iter()
                        .filter(|(_, share)| *share > 0.0)
                        .map(|(edge, share)| off_by(x, *edge) * share),
                )
                .sum();
            let counted_twice: f32 = across
                .iter()
                .flat_map(|one| down.iter().map(move |other| (one, other)))
                .filter(|((_, one), (_, other))| one * other > 0.0)
                .map(|((edge_x, one), (edge_z, other))| off_by(*edge_x, *edge_z) * one * other)
                .sum();

            step_of(self.steps_at(x, z) + from_the_edges - counted_twice)
        };

        let strips = [
            ([0, 0], [last_x, over_z]),
            ([0, last_z - over_z], [last_x, last_z]),
            ([0, 0], [over_x, last_z]),
            ([last_x - over_x, 0], [last_x, last_z]),
        ];

        Some(
            strips
                .into_iter()
                .fold(self.clone(), |heights, (least, most)| {
                    heights.with(Area { least, most }, drawn)
                }),
        )
    }

    pub fn holes_drawn_together(
        &self,
        own: Option<&Arc<Self>>,
        beside: &Sides<Option<Arc<Self>>>,
    ) -> Option<Arc<Self>> {
        let are_beside = Side::all().any(|side| matches!(beside.of(side), Some(Some(_))));

        if !are_beside && (own.is_none() || beside.is_empty()) {
            return own.cloned();
        }

        let whole = Arc::new(self.filled_like(0.0));
        let own = own.unwrap_or(&whole);
        let others = Sides::from_each(|side| {
            beside
                .of(side)
                .map(|holes| Arc::clone(holes.as_ref().unwrap_or(&whole)))
        });

        Some(
            own.drawn_together_with(&others)
                .map_or_else(|| Arc::clone(own), Arc::new),
        )
    }

    pub(super) fn beyond(&self, beside: &Beside, at: [i64; 2]) -> Option<f32> {
        places_of(at, last_quads(self)).find_map(|Found { side, at: [x, z] }| {
            if side == Side::ITSELF {
                return Some(self.at(x, z));
            }

            beside
                .of(side)
                .map(|neighbour| neighbour.relief.heights().at(x, z))
        })
    }
}

impl Neighbour {
    fn differs_in(&self, before: &Self) -> Option<Area> {
        if self.covers != before.covers {
            return Some(self.whole());
        }

        self.relief.differs_in(&before.relief)
    }

    fn whole(&self) -> Area {
        let heights = self.relief.heights();

        Area::whole(heights.wide(), heights.deep())
    }

    fn cell(&self, level: usize, x: u32, z: u32) -> Cell {
        let theirs = self.relief.cell(level, x, z);

        Cell {
            normal: theirs.normal,
            shares: self
                .covers
                .map(|cover| cover.map_or(0.0, |cover| theirs.shares[cover])),
        }
    }
}

impl Beside {
    pub(super) fn cell(&self, own: &Relief, level: usize, at: [i64; 2]) -> Cell {
        let cells = own.cells_across(level);
        let toward = [0, 1].map(|axis| match at[axis] {
            at if at < 0 => -1,
            at if at >= i64::from(cells[axis]) => 1,
            _ => 0,
        });

        let found = self.of(Side::of(toward));
        let within = [0, 1].map(|axis| {
            let across = i64::from(cells[axis]);
            let aside = if found.is_some() {
                i64::from(toward[axis]) * across
            } else {
                0
            };

            (at[axis] - aside).clamp(0, across - 1) as u32
        });

        match found {
            Some(neighbour) => neighbour.cell(level, within[0], within[1]),
            None => own.cell(level, within[0], within[1]),
        }
    }

    pub(super) fn differs_from(&self, before: &Self) -> Sides<Area> {
        Sides::from_each(|side| match (self.of(side), before.of(side)) {
            (Some(after), Some(before)) => after.differs_in(before),
            (Some(one), None) | (None, Some(one)) => Some(one.whole()),
            (None, None) => None,
        })
    }
}

impl Touched {
    pub(super) const fn new(within: Option<Area>, beside: Sides<Area>) -> Self {
        Self { within, beside }
    }

    #[must_use]
    pub fn along_with(self, also: Option<Area>) -> Self {
        Self {
            within: Area::of_both(self.within, also),
            ..self
        }
    }

    pub fn is_none(&self) -> bool {
        self.within.is_none() && self.beside.is_empty()
    }

    pub(super) fn reaches(&self, [wide, deep]: [u32; 2], tile: Area, around: u32) -> bool {
        let read = [0, 1].map(|axis| {
            [
                i64::from(tile.least[axis]) - i64::from(around),
                i64::from(tile.most[axis]) + i64::from(around),
            ]
        });
        let meets = |area: Area, aside: [i64; 2]| {
            (0..2).all(|axis| {
                i64::from(area.least[axis]) + aside[axis] <= read[axis][1]
                    && read[axis][0] <= i64::from(area.most[axis]) + aside[axis]
            })
        };

        self.within.is_some_and(|area| meets(area, [0, 0]))
            || Side::all().any(|side| {
                let [right, down] = side.toward().map(i64::from);

                self.beside.of(side).is_some_and(|area| {
                    meets(*area, [right * i64::from(wide), down * i64::from(deep)])
                })
            })
    }
}
