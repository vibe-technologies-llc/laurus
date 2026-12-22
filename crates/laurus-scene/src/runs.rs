use std::fmt;

const THROUGH: char = '-';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub from: u32,
    pub to: u32,
}

pub fn run_of(word: &str) -> Option<Run> {
    match word.split_once(THROUGH) {
        Some((from, to)) => Some(Run {
            from: from.parse().ok()?,
            to: to.parse().ok()?,
        }),

        None => word.parse().ok().map(Run::one),
    }
}

impl Run {
    pub const fn one(tile: u32) -> Self {
        Self {
            from: tile,
            to: tile,
        }
    }

    pub const fn rises(self) -> bool {
        self.from <= self.to
    }

    pub fn holds(self, tile: u32) -> bool {
        (self.from.min(self.to)..=self.from.max(self.to)).contains(&tile)
    }

    pub fn without(self, tile: u32) -> impl Iterator<Item = Self> {
        let [before, after] = if self.rises() {
            [tile.checked_sub(1), tile.checked_add(1)]
        } else {
            [tile.checked_add(1), tile.checked_sub(1)]
        };
        let upto = before
            .filter(|_| tile != self.from)
            .map(|to| Self { to, ..self });
        let onward = after
            .filter(|_| tile != self.to)
            .map(|from| Self { from, ..self });

        let left = if self.holds(tile) {
            [upto, onward]
        } else {
            [Some(self), None]
        };

        left.into_iter().flatten()
    }

    pub fn count(self) -> usize {
        usize::try_from(self.from.abs_diff(self.to))
            .unwrap_or(usize::MAX)
            .saturating_add(1)
    }

    pub fn each(self) -> impl Iterator<Item = u32> {
        let falls = !self.rises();

        (0..=self.from.abs_diff(self.to)).map(move |by| {
            if falls {
                self.from - by
            } else {
                self.from + by
            }
        })
    }
}

impl fmt::Display for Run {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.from == self.to {
            write!(formatter, "{}", self.from)
        } else {
            write!(formatter, "{}{THROUGH}{}", self.from, self.to)
        }
    }
}
