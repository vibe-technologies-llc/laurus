use crate::strand::{a_frame_of, toward};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fade {
    pub now: f32,
    pub to: f32,
    pub over: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct Fading {
    gain: f32,
    to: f32,
    by_a_frame: f32,
}

impl Fade {
    pub const NONE: Self = Self {
        now: 1.0,
        to: 1.0,
        over: 0.0,
    };

    pub(crate) const fn loudest(self) -> f32 {
        self.now.max(self.to)
    }
}

impl Fading {
    pub(crate) fn begun(fade: Fade) -> Self {
        let mut fading = Self {
            gain: fade.now,
            to: fade.now,
            by_a_frame: 0.0,
        };

        fading.follows(fade);
        fading
    }

    pub(crate) fn follows(&mut self, Fade { to, over, .. }: Fade) {
        self.to = to;
        self.by_a_frame = (to - self.gain).abs() * a_frame_of(over);
    }

    pub(crate) fn goes_on(&mut self) -> f32 {
        self.gain = toward(self.gain, self.to, self.by_a_frame);
        self.gain
    }
}
