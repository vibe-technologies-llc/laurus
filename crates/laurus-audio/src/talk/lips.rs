use std::{
    collections::VecDeque,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use super::SAMPLES_OF_A_FRAME;
use crate::{
    RATE,
    mouth::{LiveMouthing, MOMENTS_A_SECOND, Mouth},
};

const SAMPLES_OF_A_MOMENT: usize = RATE as usize / MOMENTS_A_SECOND;
const MOMENTS_KEPT: usize = 16;
const FRAMES_IT_WAITS_BEFORE_IT_RESTS: u32 = 25;

pub struct LiveLips {
    is_shown: Arc<AtomicBool>,
    mouthing: Option<Box<LiveMouthing>>,
    told: VecDeque<Mouth>,
    unheard_for: u32,
}

impl LiveLips {
    pub const fn new(is_shown: Arc<AtomicBool>) -> Self {
        Self {
            is_shown,
            mouthing: None,
            told: VecDeque::new(),
            unheard_for: 0,
        }
    }

    pub fn hears(&mut self, frame: &[f32]) {
        self.unheard_for = 0;

        if !self.is_shown.load(Ordering::Relaxed) || frame.len() != SAMPLES_OF_A_FRAME {
            self.mouthing = None;
            self.told.clear();

            return;
        }

        let mouthing = self
            .mouthing
            .get_or_insert_with(|| Box::new(LiveMouthing::at(RATE)));

        self.told.extend(mouthing.hears(frame));

        while self.told.len() > MOMENTS_KEPT {
            self.told.pop_front();
        }
    }

    pub fn at(&mut self, samples_ahead: usize) -> Mouth {
        self.unheard_for = self.unheard_for.saturating_add(1);

        if self.unheard_for > FRAMES_IT_WAITS_BEFORE_IT_RESTS && samples_ahead == 0 {
            self.told.clear();
        }

        let ahead = (samples_ahead / SAMPLES_OF_A_MOMENT).saturating_sub(LiveMouthing::BEHIND);

        self.told
            .len()
            .checked_sub(ahead + 1)
            .and_then(|at| self.told.get(at))
            .copied()
            .unwrap_or(Mouth::REST)
    }
}
