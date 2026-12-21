use std::collections::BTreeSet;

use laurus_platform::Size;
use laurus_vk::Clip;

pub(crate) const TEXELS_ACROSS_THE_LEAST: u32 = 64;
const LEVELS: usize = 7;
const LARGEST: Level = Level(LEVELS as u8 - 1);
pub(crate) const TEXELS_ACROSS: u32 = LARGEST.across();
pub(crate) const LEAST_PLOTS: u32 = LARGEST.least_plots();

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Level(u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Plot {
    at: [u16; 2],
    level: Level,
}

#[derive(Clone, Debug)]
pub(crate) struct Plots {
    free: [BTreeSet<[u16; 2]>; LEVELS],
}

impl Level {
    pub(crate) const LEAST: Self = Self(0);
    pub(crate) const MOST_OF_A_LOOK: Self = Self(4);

    pub(crate) fn nearest_to(doublings: f32) -> Self {
        Self(
            doublings
                .round()
                .clamp(0.0, f32::from(Self::MOST_OF_A_LOOK.0)) as u8,
        )
    }

    pub(crate) fn doublings(self) -> f32 {
        f32::from(self.0)
    }

    pub(crate) const fn across(self) -> u32 {
        TEXELS_ACROSS_THE_LEAST << self.0
    }

    pub(crate) const fn least_plots(self) -> u32 {
        1 << (2 * self.0)
    }

    pub(crate) fn finer(self) -> Self {
        Self((self.0 + 1).min(Self::MOST_OF_A_LOOK.0))
    }

    pub(crate) fn coarser(self) -> Option<Self> {
        self.0.checked_sub(1).map(Self)
    }

    pub(crate) fn from_the_finest_down() -> impl Iterator<Item = Self> {
        (0..=Self::MOST_OF_A_LOOK.0).rev().map(Self)
    }
}

impl Plot {
    pub(crate) const fn level(self) -> Level {
        self.level
    }

    pub(crate) fn corner(self) -> [u32; 2] {
        self.at.map(u32::from)
    }

    pub(crate) fn clip(self) -> Clip {
        let across = self.level.across();

        Clip {
            at: self.corner(),
            size: Size {
                width: across,
                height: across,
            },
        }
    }
}

impl Default for Plots {
    fn default() -> Self {
        let mut free: [BTreeSet<[u16; 2]>; LEVELS] = Default::default();

        free[usize::from(LARGEST.0)].insert([0, 0]);

        Self { free }
    }
}

impl Plots {
    pub(crate) fn take(&mut self, level: Level) -> Option<Plot> {
        let wanted = usize::from(level.0);
        let found = (wanted..LEVELS).find(|level| !self.free[*level].is_empty())?;
        let at = self.free[found].pop_first()?;

        for halved in (wanted..found).rev() {
            let half = (TEXELS_ACROSS_THE_LEAST << halved) as u16;
            let beside = [[half, 0], [0, half], [half, half]];

            self.free[halved].extend(beside.map(|[right, down]| [at[0] + right, at[1] + down]));
        }

        Some(Plot { at, level })
    }

    pub(crate) fn give_back(&mut self, plot: Plot) {
        let mut at = plot.at;

        for (level, free) in self
            .free
            .iter_mut()
            .enumerate()
            .skip(usize::from(plot.level.0))
        {
            let across = (TEXELS_ACROSS_THE_LEAST << level) as u16;
            let whole = at.map(|part| part & !across);

            let quarters = [[0, 0], [across, 0], [0, across], [across, across]]
                .map(|[right, down]| [whole[0] | right, whole[1] | down]);

            let is_whole = level + 1 < LEVELS
                && quarters
                    .iter()
                    .all(|quarter| *quarter == at || free.contains(quarter));

            if !is_whole {
                free.insert(at);

                return;
            }

            for quarter in quarters {
                free.remove(&quarter);
            }

            at = whole;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LEAST_PLOTS, LEVELS, Level, Plot, Plots, TEXELS_ACROSS};

    fn meet(one: Plot, other: Plot) -> bool {
        let ends = |plot: Plot| plot.corner().map(|at| at + plot.level().across());

        (0..2).all(|axis| {
            one.corner()[axis] < ends(other)[axis] && other.corner()[axis] < ends(one)[axis]
        })
    }

    #[test]
    fn plots_taken_and_given_back_in_any_order_never_meet_and_all_come_back() {
        let mut plots = Plots::default();
        let mut taken: Vec<Plot> = Vec::new();
        let mut number = 7_u32;

        for _ in 0..4000 {
            number = number.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);

            let level = Level::nearest_to((number >> 28) as f32 * 0.35);

            if number >> 16 & 3 == 0 && !taken.is_empty() {
                let at = (number >> 8) as usize % taken.len();

                plots.give_back(taken.swap_remove(at));
            } else if let Some(plot) = plots.take(level) {
                assert!(taken.iter().all(|other| !meet(*other, plot)));
                assert!(
                    plot.corner()
                        .iter()
                        .all(|at| at + plot.level().across() <= TEXELS_ACROSS)
                );

                taken.push(plot);
            }
        }

        for plot in taken {
            plots.give_back(plot);
        }

        let free: Vec<usize> = plots.free.iter().map(|free| free.len()).collect();

        assert_eq!(free.iter().sum::<usize>(), 1);
        assert_eq!(free[LEVELS - 1], 1);
    }

    #[test]
    fn the_least_plots_fill_the_whole_and_there_is_none_past_it() {
        let mut plots = Plots::default();

        let taken = (0..LEAST_PLOTS)
            .filter_map(|_| plots.take(Level::LEAST))
            .count();

        assert_eq!(taken, LEAST_PLOTS as usize);
        assert_eq!(plots.take(Level::LEAST), None);
    }
}
