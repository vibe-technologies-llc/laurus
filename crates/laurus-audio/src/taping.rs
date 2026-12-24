use crate::{
    mixer::{Block, Mixer},
    speakers::Speakers,
};

pub struct Taping {
    mixer: Mixer,
    frames: u64,
}

impl Taping {
    pub const SPEAKERS: usize = 2;

    pub fn of(mut mixer: Mixer) -> Self {
        mixer.sits_before(Speakers::default());

        Self { mixer, frames: 0 }
    }

    fn passes_over_what_the_limiter_holds_back(&mut self) {
        let mut held_back = [0.0; Block::FRAMES * Self::SPEAKERS];

        self.mixer.fill_without_haste(&mut held_back);
    }

    pub fn until(&mut self, frames: u64) -> Vec<f32> {
        if self.frames == 0 && frames > 0 {
            self.passes_over_what_the_limiter_holds_back();
        }

        let mut samples = vec![0.0; frames.saturating_sub(self.frames) as usize * Self::SPEAKERS];

        self.mixer.fill_without_haste(&mut samples);
        self.frames = self.frames.max(frames);

        samples
    }
}
