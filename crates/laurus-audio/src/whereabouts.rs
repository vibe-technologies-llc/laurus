use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use crate::MOST_VOICES;

const PARTS_OF_A_SHARE: f32 = 1e4;
const NOWHERE_YET: u64 = f64::NAN.to_bits();

struct Where {
    turn: AtomicU32,
    seconds: AtomicU64,
}

pub(crate) struct Whereabouts {
    most_of_its_time_taken: AtomicU32,
    slots: [Where; MOST_VOICES],
    score: Where,
}

impl Where {
    const fn nowhere_yet() -> Self {
        Self {
            turn: AtomicU32::new(0),
            seconds: AtomicU64::new(NOWHERE_YET),
        }
    }

    fn tells(&self, turn: u32, seconds: Option<f64>) {
        self.turn.store(u32::MAX, Ordering::Release);
        self.seconds
            .store(seconds.map_or(NOWHERE_YET, f64::to_bits), Ordering::Release);
        self.turn.store(turn, Ordering::Release);
    }

    fn told(&self) -> Option<(u32, f64)> {
        let was = self.turn.load(Ordering::Acquire);
        let seconds = f64::from_bits(self.seconds.load(Ordering::Acquire));
        let is = self.turn.load(Ordering::Acquire);

        (was == is && is != u32::MAX && seconds.is_finite()).then_some((is, seconds))
    }
}

impl Whereabouts {
    pub fn new() -> Self {
        Self {
            most_of_its_time_taken: AtomicU32::new(0),
            slots: std::array::from_fn(|_| Where::nowhere_yet()),
            score: Where::nowhere_yet(),
        }
    }

    pub fn tells(&self, slot: usize, turn: u32, seconds: Option<f64>) {
        self.slots[slot].tells(turn, seconds);
    }

    pub fn tells_of_the_score(&self, leads: Option<(u32, f64)>) {
        let (turn, seconds) = leads.unzip();

        self.score.tells(turn.unwrap_or_default(), seconds);
    }

    pub fn of_the_score(&self) -> Option<(u32, f64)> {
        self.score.told()
    }

    pub fn took(&self, share: f32) {
        self.most_of_its_time_taken
            .fetch_max((share * PARTS_OF_A_SHARE) as u32, Ordering::Relaxed);
    }

    pub fn most_of_its_time_taken(&self) -> Option<f32> {
        let parts = self.most_of_its_time_taken.swap(0, Ordering::Relaxed);

        (parts > 0).then_some(parts as f32 / PARTS_OF_A_SHARE)
    }

    pub fn of(&self, slot: usize, turn: u32) -> Option<f64> {
        self.slots[slot]
            .told()
            .filter(|(is, _)| *is == turn)
            .map(|(_, seconds)| seconds)
    }
}
