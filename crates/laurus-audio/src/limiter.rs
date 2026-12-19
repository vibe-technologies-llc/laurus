use crate::{mixer::Block, speakers::MOST_SPEAKERS};

const LOUDEST: f32 = 0.97;
const RECOVERS_A_BLOCK: f32 = 0.004;

pub struct Limiter {
    waiting: Block,
    needs: f32,
    gain: f32,
}

impl Limiter {
    pub const fn new() -> Self {
        Self {
            waiting: Block::SILENT,
            needs: 1.0,
            gain: 1.0,
        }
    }

    fn needed(block: &Block) -> f32 {
        let loudest = block
            .frames
            .as_flattened()
            .iter()
            .fold(0.0_f32, |loudest, sample| loudest.max(sample.abs()));

        if loudest > LOUDEST {
            LOUDEST / loudest
        } else {
            1.0
        }
    }

    pub fn limited(&mut self, block: &Block, into: &mut Block) {
        let needs = Self::needed(block);
        let until = (self.gain + RECOVERS_A_BLOCK)
            .min(1.0)
            .min(self.needs)
            .min(needs);
        let step = (until - self.gain) / Block::FRAMES as f32;

        for (index, (heard, waiting)) in
            into.frames.iter_mut().zip(&self.waiting.frames).enumerate()
        {
            let gain = self.gain + step * (index + 1) as f32;

            for speaker in 0..MOST_SPEAKERS {
                heard[speaker] = waiting[speaker] * gain;
            }
        }

        self.waiting = *block;
        self.needs = needs;
        self.gain = until;
    }
}

#[cfg(test)]
mod tests {
    use super::{LOUDEST, Limiter};
    use crate::mixer::Block;

    #[test]
    fn nothing_leaves_louder_than_there_is_room_for_and_what_is_quiet_is_left_alone() {
        let mut limiter = Limiter::new();
        let mut heard = Block::SILENT;
        let of = |level: f32| {
            let mut block = Block::SILENT;

            for (index, frame) in block.frames.iter_mut().enumerate() {
                *frame = [if index % 2 == 0 { level } else { -level }; 8];
            }

            block
        };
        let loudest = |block: &Block| {
            block
                .frames
                .as_flattened()
                .iter()
                .fold(0.0_f32, |most, sample| most.max(sample.abs()))
        };

        for level in [0.5, 0.5, 0.5, 8.0, 0.5, 20.0, 20.0, 0.5, 0.5] {
            limiter.limited(&of(level), &mut heard);

            assert!(loudest(&heard) <= LOUDEST + 1e-5, "{}", loudest(&heard));
        }

        for _ in 0..400 {
            limiter.limited(&of(0.5), &mut heard);
        }

        assert!((loudest(&heard) - 0.5).abs() < 1e-6);
    }
}
