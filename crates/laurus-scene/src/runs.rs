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

        None => word.parse().ok().map(|alone| Run {
            from: alone,
            to: alone,
        }),
    }
}

impl Run {
    pub fn count(self) -> usize {
        usize::try_from(self.from.abs_diff(self.to))
            .unwrap_or(usize::MAX)
            .saturating_add(1)
    }

    pub fn each(self) -> impl Iterator<Item = u32> {
        let falls = self.from > self.to;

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
