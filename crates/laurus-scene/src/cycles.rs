#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::{
    clips::{LEAST_FRAMES_A_SECOND, MOST_FRAMES_A_SECOND},
    error::{Error, Result},
    parts::Tilemap,
    runs::{Run, run_of},
};

pub const MOST_CYCLES: usize = 256;
pub const MOST_FRAMES_OF_A_CYCLE: usize = 64;
const SHARE_OF_A_FRAME_FORGIVEN: f64 = 1e-3;

#[derive(Clone, Debug, PartialEq)]
pub struct Cycle {
    runs: Vec<Run>,
    tiles: Vec<u32>,
    pub rate: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cycles {
    all: Vec<Cycle>,
    whose: BTreeMap<u32, (usize, usize)>,
}

impl Cycle {
    fn read(line: usize, text: &str) -> Result<Self> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let Some((rate, runs)) = words.split_last().filter(|(_, runs)| !runs.is_empty()) else {
            return Err(Error::NotACycle { line });
        };

        let rate = rate
            .parse::<f32>()
            .ok()
            .filter(|rate| (LEAST_FRAMES_A_SECOND..=MOST_FRAMES_A_SECOND).contains(rate))
            .ok_or_else(|| Error::NotTurnedAt {
                line,
                word: (*rate).to_owned(),
                least: LEAST_FRAMES_A_SECOND,
                most: MOST_FRAMES_A_SECOND,
            })?;
        let runs: Vec<Run> = runs
            .iter()
            .map(|word| {
                run_of(word).ok_or_else(|| Error::NoTileOfACycle {
                    line,
                    word: (*word).to_owned(),
                })
            })
            .collect::<Result<_>>()?;
        let frames = runs
            .iter()
            .fold(0_usize, |frames, run| frames.saturating_add(run.count()));

        if frames > MOST_FRAMES_OF_A_CYCLE {
            return Err(Error::CycleTooLong {
                line,
                most: MOST_FRAMES_OF_A_CYCLE,
            });
        }

        Ok(Self {
            tiles: runs.iter().flat_map(|run| run.each()).collect(),
            runs,
            rate,
        })
    }

    pub const fn frames(&self) -> usize {
        self.tiles.len()
    }

    pub fn turned_by(&self, seconds: f64) -> usize {
        let reached = seconds.max(0.0) * f64::from(self.rate) + SHARE_OF_A_FRAME_FORGIVEN;

        (reached as u64 % self.tiles.len() as u64) as usize
    }

    pub fn tile_after(&self, begins_at: usize, turned: usize) -> u32 {
        self.tiles[(begins_at + turned) % self.tiles.len()]
    }
}

impl Cycles {
    pub fn read(text: &str) -> Result<Self> {
        let mut cycles = Self::default();

        for (line, said) in (1..).zip(text.lines()) {
            if said.trim().is_empty() {
                continue;
            }

            if cycles.all.len() == MOST_CYCLES {
                return Err(Error::TooManyCycles { most: MOST_CYCLES });
            }

            let cycle = Cycle::read(line, said)?;
            let number = cycles.all.len();

            for (at, tile) in cycle.tiles.iter().enumerate() {
                let (whose, _) = *cycles.whose.entry(*tile).or_insert((number, at));

                if whose != number {
                    return Err(Error::TileOfTwoCycles { tile: *tile });
                }
            }

            cycles.all.push(cycle);
        }

        Ok(cycles)
    }

    pub fn of(tilemap: &Tilemap) -> Result<Self> {
        Self::read(&tilemap.cycles)
    }

    pub fn written(&self) -> String {
        self.all
            .iter()
            .map(|cycle| {
                let runs: String = cycle.runs.iter().map(|run| format!("{run} ")).collect();

                format!("{runs}{}\n", cycle.rate)
            })
            .collect()
    }

    pub const fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Cycle> {
        self.all.iter()
    }

    pub fn whose(&self, tile: u32) -> Option<(usize, usize)> {
        self.whose.get(&tile).copied()
    }

    pub fn shown_at(&self, tile: u32, seconds: f64) -> u32 {
        self.whose(tile).map_or(tile, |(cycle, begins_at)| {
            let cycle = &self.all[cycle];

            cycle.tile_after(begins_at, cycle.turned_by(seconds))
        })
    }
}
