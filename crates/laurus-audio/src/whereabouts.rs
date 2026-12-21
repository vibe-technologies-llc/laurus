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
}

impl Whereabouts {
    pub fn new() -> Self {
        Self {
            most_of_its_time_taken: AtomicU32::new(0),
            slots: std::array::from_fn(|_| Where {
                turn: AtomicU32::new(0),
                seconds: AtomicU64::new(NOWHERE_YET),
            }),
        }
    }

    pub fn tells(&self, slot: usize, turn: u32, seconds: Option<f64>) {
        let at = &self.slots[slot];

        at.turn.store(u32::MAX, Ordering::Release);
        at.seconds
            .store(seconds.map_or(NOWHERE_YET, f64::to_bits), Ordering::Release);
        at.turn.store(turn, Ordering::Release);
    }

    pub fn took(&self, share: f32) {
        self.most_of_its_time_taken
            .fetch_max((share * PARTS_OF_A_SHARE) as u32, Ordering::Relaxed);
    }

    pub fn most_of_its_time_taken(&self) -> Option<f32> {
        let parts = self.most_of_its_time_taken.swap(0, Ordering::Relaxed);

        (parts > 0).then(|| parts as f32 / PARTS_OF_A_SHARE)
    }

    pub fn of(&self, slot: usize, turn: u32) -> Option<f64> {
        let at = &self.slots[slot];

        let was = at.turn.load(Ordering::Acquire);
        let seconds = f64::from_bits(at.seconds.load(Ordering::Acquire));
        let is = at.turn.load(Ordering::Acquire);

        (was == turn && is == turn && seconds.is_finite()).then_some(seconds)
    }
}
