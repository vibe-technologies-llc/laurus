use std::f64::consts::TAU;

pub(crate) const EASED_OUT: &str = "out";
pub const CURVES: [&str; 4] = ["linear", "in", EASED_OUT, "in-out"];

const SHAKES_A_SECOND: [f64; 2] = [13.0, 17.0];
const AS_AUTHORED: Eased = Eased {
    opacity: 1.0,
    offset: [0.0; 2],
    grows: 1.0,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Curve {
    #[default]
    Linear,
    In,
    Out,
    InOut,
}

impl Curve {
    pub fn named(name: &str) -> Option<Self> {
        let index = CURVES.iter().position(|known| *known == name)?;

        Some([Self::Linear, Self::In, Self::Out, Self::InOut][index])
    }

    pub fn at(self, share: f64) -> f64 {
        let share = if share > 0.0 { share.min(1.0) } else { 0.0 };

        match self {
            Self::Linear => share,
            Self::In => share.powi(3),
            Self::Out => 1.0 - (1.0 - share).powi(3),
            Self::InOut if share < 0.5 => 4.0 * share.powi(3),
            Self::InOut => 1.0 - (2.0 - 2.0 * share).powi(3) / 2.0,
        }
    }
}

pub trait Between: Copy {
    fn toward(self, to: Self, share: f64) -> Self;
}

impl Between for f64 {
    fn toward(self, to: Self, share: f64) -> Self {
        self + (to - self) * share
    }
}

impl Between for f32 {
    fn toward(self, to: Self, share: f64) -> Self {
        f64::from(self).toward(f64::from(to), share) as Self
    }
}

impl Between for [f32; 2] {
    fn toward(self, to: Self, share: f64) -> Self {
        [0, 1].map(|axis| self[axis].toward(to[axis], share))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Over {
    pub now: f64,
    pub seconds: f64,
    pub curve: Curve,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ease<T> {
    pub from: T,
    pub to: T,
    pub over: Over,
}

impl<T: Between> Ease<T> {
    pub const fn standing(at: T, now: f64) -> Self {
        Self {
            from: at,
            to: at,
            over: Over {
                now,
                seconds: 0.0,
                curve: Curve::Linear,
            },
        }
    }

    fn share(&self, now: f64) -> f64 {
        (now - self.over.now) / self.over.seconds
    }

    pub fn goes_on(&self, now: f64) -> bool {
        self.share(now) < 1.0
    }

    pub fn at(&self, now: f64) -> T {
        let share = self.share(now);

        if self.goes_on(now) {
            self.from.toward(self.to, self.over.curve.at(share))
        } else {
            self.to
        }
    }

    pub fn toward(&self, to: T, over: Over) -> Self {
        Self {
            from: self.at(over.now),
            to,
            over,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Shake {
    strength: Ease<f32>,
}

impl Shake {
    fn offset(&self, now: f64) -> [f32; 2] {
        let strength = self.strength.at(now);
        let since = now - self.strength.over.now;

        SHAKES_A_SECOND.map(|times| strength * (TAU * times * since).sin() as f32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eased {
    pub opacity: f32,
    pub offset: [f32; 2],
    pub grows: f32,
}

impl Default for Eased {
    fn default() -> Self {
        AS_AUTHORED
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Eases {
    fade: Option<Ease<f32>>,
    slide: Option<Ease<[f32; 2]>>,
    grow: Option<Ease<f32>>,
    shake: Option<Shake>,
}

fn eased_on<T: Between>(ease: Option<Ease<T>>, standing: T, to: T, over: Over) -> Ease<T> {
    ease.unwrap_or(Ease::standing(standing, over.now))
        .toward(to, over)
}

impl Eases {
    pub fn fades(&mut self, to: f32, over: Over) {
        self.fade = Some(eased_on(self.fade, AS_AUTHORED.opacity, to, over));
    }

    pub fn slides(&mut self, to: [f32; 2], over: Over) {
        self.slide = Some(eased_on(self.slide, AS_AUTHORED.offset, to, over));
    }

    pub fn grows(&mut self, to: f32, over: Over) {
        self.grow = Some(eased_on(self.grow, AS_AUTHORED.grows, to, over));
    }

    pub fn shakes(&mut self, by: f32, over: Over) {
        let standing = self.shake.map_or(0.0, |shake| shake.strength.at(over.now));

        self.shake = Some(Shake {
            strength: Ease {
                from: by.max(standing),
                to: 0.0,
                over,
            },
        });
    }

    pub fn go_on(&self, now: f64) -> bool {
        self.fade.is_some_and(|fade| fade.goes_on(now))
            || self.slide.is_some_and(|slide| slide.goes_on(now))
            || self.grow.is_some_and(|grow| grow.goes_on(now))
            || self.shake.is_some_and(|shake| shake.strength.goes_on(now))
    }

    pub fn at(&self, now: f64) -> Eased {
        let slid = self.slide.map_or(AS_AUTHORED.offset, |slide| slide.at(now));
        let shaken = self.shake.map_or([0.0; 2], |shake| shake.offset(now));

        Eased {
            opacity: self.fade.map_or(AS_AUTHORED.opacity, |fade| fade.at(now)),
            offset: [0, 1].map(|axis| slid[axis] + shaken[axis]),
            grows: self.grow.map_or(AS_AUTHORED.grows, |grow| grow.at(now)),
        }
    }
}

#[cfg(test)]
mod tests;
