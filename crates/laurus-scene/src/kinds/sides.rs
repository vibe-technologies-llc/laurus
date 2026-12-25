use std::{fmt, iter};

use crate::lattice::Weave;

const BETWEEN_SIDES: char = '+';
const NAMES: [(&str, u8); 8] = [
    ("n", 1),
    ("ne", 1 << 1),
    ("e", 1 << 2),
    ("se", 1 << 3),
    ("s", 1 << 4),
    ("sw", 1 << 5),
    ("w", 1 << 6),
    ("nw", 1 << 7),
];
const ALL: &str = "all";
const ALONE: &str = "alone";
const EDGES: u8 = 0b0101_0101;
const CORNERS: u8 = !EDGES;
const WORSE_THAN_EVERY_CORNER: u32 = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sides(u8);

#[derive(Clone, Copy, Debug)]
pub(super) struct Written {
    sides: Sides,
    weave: Weave,
}

impl Sides {
    pub const ALONE: Self = Self(0);
    pub const ALL: Self = Self(u8::MAX);
    pub const N: Self = Self(1);
    pub const NE: Self = Self(1 << 1);
    pub const E: Self = Self(1 << 2);
    pub const SE: Self = Self(1 << 3);
    pub const S: Self = Self(1 << 4);
    pub const SW: Self = Self(1 << 5);
    pub const W: Self = Self(1 << 6);
    pub const NW: Self = Self(1 << 7);
    pub const EACH: [Self; 8] = [
        Self::N,
        Self::NE,
        Self::E,
        Self::SE,
        Self::S,
        Self::SW,
        Self::W,
        Self::NW,
    ];
    pub const AROUND: [[i64; 2]; 8] = [
        [0, -1],
        [1, -1],
        [1, 0],
        [1, 1],
        [0, 1],
        [-1, 1],
        [-1, 0],
        [-1, -1],
    ];

    pub(super) const fn of_bits(bits: u8) -> Self {
        Self(bits)
    }

    pub fn toward(away: [i64; 2]) -> Self {
        Self::AROUND
            .into_iter()
            .zip(NAMES)
            .find(|(around, _)| *around == away)
            .map_or(Self::ALONE, |(_, (_, bit))| Self(bit))
    }

    pub(super) const fn written_on(self, weave: Weave) -> Written {
        Written { sides: self, weave }
    }

    pub fn away(self) -> [i64; 2] {
        Self::AROUND
            .into_iter()
            .zip(Self::EACH)
            .find(|(_, side)| *side == self)
            .map_or([0, 0], |(away, _)| away)
    }

    #[must_use]
    pub(crate) const fn swapped(self) -> Self {
        Self(self.0.reverse_bits().rotate_right(1))
    }

    #[must_use]
    pub(crate) const fn an_eighth_back(self) -> Self {
        Self(self.0.rotate_right(1))
    }

    #[must_use]
    pub const fn across(self) -> Self {
        Self(self.0.rotate_left(4))
    }

    #[must_use]
    pub fn every_one_of(weave: Weave) -> Self {
        weave
            .around()
            .iter()
            .fold(Self::ALONE, |all, side| all.with(*side))
    }

    #[must_use]
    pub fn as_they_can_be(self, weave: Weave) -> Self {
        if weave.is_of_hexagons() {
            Self(self.0 & Self::every_one_of(weave).0)
        } else {
            self.without_loose_corners()
        }
    }

    pub(super) fn named(word: &str) -> Option<Self> {
        match word {
            ALL => Some(Self::ALL),
            ALONE => Some(Self::ALONE),

            _ => word
                .split(BETWEEN_SIDES)
                .map(|side| {
                    NAMES
                        .into_iter()
                        .find(|(name, _)| *name == side)
                        .map(|(_, bit)| bit)
                })
                .try_fold(0, |sides, bit| Some(sides | bit?))
                .map(Self),
        }
    }

    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[must_use]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    pub const fn has(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    #[must_use]
    pub const fn without_loose_corners(self) -> Self {
        let beside = self.0.rotate_left(1) & self.0.rotate_right(1);

        Self(self.0 & (EDGES | beside))
    }

    #[must_use]
    pub const fn edges(self) -> Self {
        Self(self.0 & EDGES)
    }

    #[must_use]
    pub const fn with_the_edges_of_its_corners(self) -> Self {
        let corners = self.0 & CORNERS;

        Self(self.0 | corners.rotate_left(1) | corners.rotate_right(1))
    }

    pub const fn has_a_corner(self) -> bool {
        self.0 & CORNERS != 0
    }

    pub(super) const fn strays_from(self, wanted: Self, weave: Weave) -> u32 {
        let stray = self.0 ^ wanted.0;

        if weave.is_of_hexagons() {
            return stray.count_ones();
        }

        (stray & EDGES).count_ones() * WORSE_THAN_EVERY_CORNER + (stray & CORNERS).count_ones()
    }

    pub(super) fn every() -> impl Iterator<Item = Self> {
        (0..=u8::MAX)
            .map(Self)
            .filter(|sides| sides.without_loose_corners() == *sides)
    }

    pub(super) fn every_of_six(weave: Weave) -> impl Iterator<Item = Self> {
        (0..=u8::MAX)
            .map(Self)
            .filter(move |sides| Self::every_one_of(weave).has(*sides))
    }

    pub(super) fn counted_by(self, order: &[&str]) -> u32 {
        iter::zip(0.., order)
            .filter(|(_, side)| Self::named_alone(side).is_some_and(|side| self.has(side)))
            .map(|(at, _)| 1 << at)
            .sum()
    }

    fn named_alone(side: &str) -> Option<Self> {
        NAMES
            .into_iter()
            .find(|(name, _)| *name == side)
            .map(|(_, bit)| Self(bit))
    }
}

impl fmt::Display for Written {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { sides, weave } = self;

        if *sides == Sides::every_one_of(*weave) {
            return formatter.write_str(ALL);
        }

        if *sides == Sides::ALONE {
            return formatter.write_str(ALONE);
        }

        let said = NAMES
            .into_iter()
            .filter(|(_, bit)| sides.0 & bit != 0)
            .map(|(name, _)| name);

        for (at, name) in said.enumerate() {
            if at > 0 {
                write!(formatter, "{BETWEEN_SIDES}")?;
            }

            formatter.write_str(name)?;
        }

        Ok(())
    }
}
