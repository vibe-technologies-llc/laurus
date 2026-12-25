use std::{collections::VecDeque, sync::Arc, time::Duration};

use laurus_input::Input;

use super::{footing::Footing, print::Print};
use crate::game::Taped;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub time: Duration,
    pub bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Happening {
    WentTo { scene: String },
    CameBack,
    StartedOver,
    ScriptFailed { says: String },
    StoppedAt { file: String, line: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Happened {
    pub frame: u64,
    pub what: Happening,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MomentOfARun {
    pub frame: u64,
    pub at: Duration,
    pub seconds: Duration,
    pub steps: u64,
}

#[derive(Clone)]
pub(crate) struct Shot {
    pub taped: Arc<Taped>,
    pub at: Duration,
    pub seconds: Duration,
    pub steps: u64,
    pub print: Option<Arc<Print>>,
}

#[derive(Clone)]
pub(crate) struct Stretch {
    pub footing: Arc<Footing>,
    pub first: u64,
    pub begins: Duration,
    pub seconds: Duration,
    pub steps: u64,
    pub is_apart: bool,
    pub shots: Vec<Shot>,
    pub weight: usize,
}

#[derive(Default)]
pub(crate) struct Run {
    pub stretches: VecDeque<Stretch>,
    pub happened: VecDeque<Happened>,
}

fn weighs(asked: &Input) -> usize {
    size_of::<Input>() + asked.bytes()
}

fn weighs_taped(taped: &Taped) -> usize {
    let led: usize = taped.led.iter().map(Vec::len).sum();

    size_of::<Shot>()
        + size_of::<Taped>()
        + taped.steps.iter().map(weighs).sum::<usize>()
        + weighs(&taped.frame)
        + led * (size_of::<Input>() + size_of::<u64>())
        + taped.music.stands.len() * 64
}

impl Shot {
    fn bytes(&self) -> usize {
        weighs_taped(&self.taped) + self.print.as_ref().map_or(0, |print| print.bytes())
    }
}

impl Stretch {
    pub fn last(&self) -> u64 {
        self.first + self.shots.len() as u64
    }

    pub fn ends(&self) -> Duration {
        self.shots.last().map_or(self.begins, |shot| shot.at)
    }

    pub fn takes(&mut self, shot: Shot) {
        self.weight += shot.bytes();
        self.shots.push(shot);
    }

    pub fn shot(&self, frame: u64) -> Option<&Shot> {
        let index = frame.checked_sub(self.first + 1)?;

        self.shots.get(usize::try_from(index).ok()?)
    }

    fn bytes(&self) -> usize {
        self.footing.bytes() + self.weight
    }
}

impl Run {
    pub fn first(&self) -> Option<u64> {
        self.stretches.front().map(|stretch| stretch.first)
    }

    pub fn last(&self) -> Option<u64> {
        self.stretches.back().map(Stretch::last)
    }

    pub fn stretch_of(&self, frame: u64) -> Option<usize> {
        let after = self
            .stretches
            .partition_point(|stretch| stretch.first <= frame);

        after.checked_sub(1)
    }

    pub fn shot(&self, frame: u64) -> Option<&Shot> {
        let after = self
            .stretches
            .partition_point(|stretch| stretch.first < frame);

        self.stretches[after.checked_sub(1)?].shot(frame)
    }

    pub fn moment(&self, frame: u64) -> Option<MomentOfARun> {
        let stretch = &self.stretches[self.stretch_of(frame)?];

        if frame > stretch.last() {
            return None;
        }

        let (at, seconds, steps) = stretch
            .shot(frame)
            .map_or((stretch.begins, stretch.seconds, stretch.steps), |shot| {
                (shot.at, shot.seconds, shot.steps)
            });

        Some(MomentOfARun {
            frame,
            at,
            seconds,
            steps,
        })
    }

    pub fn bytes(&self) -> usize {
        self.stretches.iter().map(Stretch::bytes).sum()
    }

    pub fn time(&self) -> Duration {
        let begins = self
            .stretches
            .front()
            .map_or(Duration::ZERO, |first| first.begins);

        self.stretches
            .back()
            .map_or(Duration::ZERO, Stretch::ends)
            .saturating_sub(begins)
    }

    pub fn frame_at(&self, at: Duration) -> Option<u64> {
        let first = self.stretches.front()?;

        if at <= first.begins {
            return Some(first.first);
        }

        let index = self
            .stretches
            .partition_point(|stretch| stretch.begins <= at)
            .saturating_sub(1);
        let stretch = &self.stretches[index];
        let passed = stretch.shots.partition_point(|shot| shot.at <= at);

        Some(stretch.first + passed as u64)
    }

    pub fn is_kept_within(&mut self, bounds: Bounds) {
        let mut time = self.time();
        let mut bytes = self.bytes();

        while (time > bounds.time || bytes > bounds.bytes)
            && let Some(oldest) = self.stretches.pop_front()
        {
            bytes -= oldest.bytes().min(bytes);
            time = self.time();
        }

        let first = self.first();

        self.happened
            .retain(|happened| first.is_some_and(|first| happened.frame >= first));
    }
}
