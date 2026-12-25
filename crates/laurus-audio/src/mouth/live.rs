use std::collections::VecDeque;

use super::{
    Heard, MOMENTS_A_SECOND, MOMENTS_HEARD_AROUND, Mouth, mouthed,
    spectrum::{Listener, Spread},
};

const MOMENTS_AT_ONCE: usize = 2;
const SAMPLES_KEPT_OF_A_SECOND: usize = 10;

pub struct LiveMouthing {
    rate: u32,
    listener: Listener,
    samples: Vec<f32>,
    spreads: VecDeque<Spread>,
}

impl LiveMouthing {
    pub const BEHIND: usize = 2;

    pub fn at(rate: u32) -> Self {
        let heard_at = Heard::in_one(rate, 1, &[]).rate;

        Self {
            rate,
            listener: Listener::at(heard_at as f32),
            samples: Vec::new(),
            spreads: VecDeque::new(),
        }
    }

    pub fn hears(&mut self, samples: &[f32]) -> Vec<Mouth> {
        let heard = Heard::in_one(self.rate, 1, samples);
        let of_a_moment = heard.rate as usize / MOMENTS_A_SECOND;
        let kept = heard.rate as usize / SAMPLES_KEPT_OF_A_SECOND;

        self.samples.extend(&heard.samples);

        let too_many = self.samples.len().saturating_sub(kept);

        self.samples.drain(..too_many);

        let last = self.samples.len() as isize - (Self::BEHIND * of_a_moment) as isize;
        let middles = [last, last + of_a_moment as isize];

        self.spreads
            .extend(self.listener.hears(&self.samples, middles));

        while self.spreads.len() > MOMENTS_HEARD_AROUND {
            self.spreads.pop_front();
        }

        let mouths = mouthed(self.spreads.make_contiguous());

        mouths[mouths.len() - MOMENTS_AT_ONCE..].to_vec()
    }
}
