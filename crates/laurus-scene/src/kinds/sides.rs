use std::{fmt, iter};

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

impl Sides {
    pub const ALONE: Self = Self(0);
    pub const ALL: Self = Self(u8::MAX);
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
                .map(|bits| Self(bits).without_loose_corners()),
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

    pub const fn has_a_corner(self) -> bool {
        self.0 & CORNERS != 0
    }

    pub(super) const fn strays_from(self, wanted: Self) -> u32 {
        let stray = self.0 ^ wanted.0;

        (stray & EDGES).count_ones() * WORSE_THAN_EVERY_CORNER + (stray & CORNERS).count_ones()
    }

    pub(super) fn every() -> impl Iterator<Item = Self> {
        (0..=u8::MAX)
            .map(Self)
            .filter(|sides| sides.without_loose_corners() == *sides)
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

impl fmt::Display for Sides {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if *self == Self::ALL {
            return formatter.write_str(ALL);
        }

        if *self == Self::ALONE {
            return formatter.write_str(ALONE);
        }

        let said = NAMES
            .into_iter()
            .filter(|(_, bit)| self.0 & bit != 0)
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
