#[cfg(test)]
mod tests;

use std::{cmp::Ordering, fmt, num::NonZeroU32};

const BITS_OF_A_NUMBER: u32 = 29;
const QUARTERS_OF_A_TURN: u8 = 4;
const MIRRORED: u8 = 4;
const MIRRORS: char = 'm';
const TURNS_RIGHT: char = 'r';
const TURNS_LEFT: char = 'l';
const MOST_TURNING_LETTERS: usize = 2;

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Lie(u8);

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub struct Tile(NonZeroU32);

impl Lie {
    pub const AS_IT_IS: Self = Self(0);
    pub const ALL: [Self; 8] = [
        Self(0),
        Self(1),
        Self(2),
        Self(3),
        Self(4),
        Self(5),
        Self(6),
        Self(7),
    ];

    pub const fn new(quarters: u8, is_mirrored: bool) -> Self {
        Self(quarters % QUARTERS_OF_A_TURN + if is_mirrored { MIRRORED } else { 0 })
    }

    pub const fn quarters(self) -> u8 {
        self.0 % QUARTERS_OF_A_TURN
    }

    pub const fn is_mirrored(self) -> bool {
        self.0 >= MIRRORED
    }

    pub const fn way(self) -> u8 {
        self.0
    }

    pub const fn of_way(way: u8) -> Self {
        Self(way % (2 * MIRRORED))
    }

    #[must_use]
    pub const fn turned_right(self) -> Self {
        Self::new(self.quarters() + 1, self.is_mirrored())
    }

    #[must_use]
    pub const fn turned_left(self) -> Self {
        Self::new(self.quarters() + QUARTERS_OF_A_TURN - 1, self.is_mirrored())
    }

    #[must_use]
    pub const fn mirrored(self) -> Self {
        Self::new(QUARTERS_OF_A_TURN - self.quarters(), !self.is_mirrored())
    }

    pub fn moves(self, [across, up]: [f64; 2]) -> [f64; 2] {
        let mirrored = if self.is_mirrored() {
            1.0 - across
        } else {
            across
        };

        (0..self.quarters()).fold([mirrored, up], |[across, up], _| [up, 1.0 - across])
    }

    pub fn moves_back(self, point: [f64; 2]) -> [f64; 2] {
        let [across, up] = (0..self.quarters()).fold(point, |[across, up], _| [1.0 - up, across]);

        if self.is_mirrored() {
            [1.0 - across, up]
        } else {
            [across, up]
        }
    }

    pub fn leads(self, [across, up]: [f32; 2]) -> [f32; 2] {
        let mirrored = if self.is_mirrored() { -across } else { across };

        (0..self.quarters()).fold([mirrored, up], |[across, up], _| [up, -across])
    }

    pub const fn said(self) -> &'static str {
        match self.0 {
            0 => "as it is",
            1 => "turned a quarter right",
            2 => "turned half round",
            3 => "turned a quarter left",
            4 => "mirrored",
            5 => "mirrored and turned a quarter right",
            6 => "mirrored and turned half round",
            _ => "mirrored and turned a quarter left",
        }
    }

    const fn letters(self) -> &'static str {
        match self.0 {
            0 => "",
            1 => "r",
            2 => "rr",
            3 => "l",
            4 => "m",
            5 => "mr",
            6 => "mrr",
            _ => "ml",
        }
    }

    fn read(letters: &str) -> Option<Self> {
        let count = |wanted: char| letters.chars().filter(|letter| *letter == wanted).count();
        let [mirrors, right, left] = [MIRRORS, TURNS_RIGHT, TURNS_LEFT].map(count);

        let is_nonsense =
            mirrors > 1 || right + left > MOST_TURNING_LETTERS || (right > 0 && left > 0);

        if is_nonsense {
            return None;
        }

        letters
            .chars()
            .try_fold(Self::AS_IT_IS, |lie, letter| match letter {
                MIRRORS => Some(lie.mirrored()),
                TURNS_RIGHT => Some(lie.turned_right()),
                TURNS_LEFT => Some(lie.turned_left()),
                _ => None,
            })
    }
}

impl Tile {
    pub const MOST_NUMBER: u32 = (1 << BITS_OF_A_NUMBER) - 2;

    pub const fn new(number: u32, lie: Lie) -> Option<Self> {
        if number > Self::MOST_NUMBER {
            return None;
        }

        match NonZeroU32::new((lie.0 as u32) << BITS_OF_A_NUMBER | (number + 1)) {
            Some(bits) => Some(Self(bits)),
            None => None,
        }
    }

    pub const fn plain(number: u32) -> Option<Self> {
        Self::new(number, Lie::AS_IT_IS)
    }

    pub const fn number(self) -> u32 {
        (self.0.get() & ((1 << BITS_OF_A_NUMBER) - 1)) - 1
    }

    pub const fn lie(self) -> Lie {
        Lie((self.0.get() >> BITS_OF_A_NUMBER) as u8)
    }

    #[must_use]
    pub const fn lying(self, lie: Lie) -> Self {
        match Self::new(self.number(), lie) {
            Some(tile) => tile,
            None => self,
        }
    }

    pub fn read(word: &str) -> Option<Self> {
        let number_ends = word
            .find([MIRRORS, TURNS_RIGHT, TURNS_LEFT])
            .unwrap_or(word.len());
        let (number, letters) = word.split_at(number_ends);

        Self::new(number.parse().ok()?, Lie::read(letters)?)
    }
}

impl Ord for Tile {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.number(), self.lie()).cmp(&(other.number(), other.lie()))
    }
}

impl PartialOrd for Tile {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Tile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}{}", self.number(), self.lie().letters())
    }
}

impl fmt::Debug for Tile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}
