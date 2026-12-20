use glam::{DVec3, FloatExt, Vec3};

use crate::{RATE, head::Posed};

pub const CLOSEST: f32 = 0.25;
pub const SOUND_GOES: f64 = 343.0;
const FASTEST: f64 = 250.0;
const HIGHEST_HEARD: f32 = 20_000.0;
const AIR_HALVES_THE_HIGHEST_OVER: f32 = 60.0;
const HIGHEST_THROUGH_A_WALL: f32 = 700.0;
const LOUDNESS_THROUGH_A_WALL: f32 = 0.18;
const DECIBELS_OF_TEN_TIMES: f32 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ears {
    pub at: DVec3,
    pub ahead: Vec3,
    pub up: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sounding {
    pub at: DVec3,
    pub decibels: f32,
    pub pitch: f32,
    pub across: f32,
    pub is_everywhere: bool,
    pub comes_nearer: f64,
    pub behind_a_wall: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    pub(crate) toward: Vec3,
    pub(crate) away: f32,
    pub(crate) gain: f32,
    pub(crate) pace: f64,
    pub(crate) highest: f32,
    pub(crate) spread: f32,
    pub(crate) is_everywhere: bool,
}

impl Heard {
    pub(crate) fn step(&self, rate: u32) -> f64 {
        self.pace * f64::from(rate) / f64::from(RATE)
    }

    pub(crate) const fn posed(&self) -> Posed {
        Posed {
            toward: self.toward,
            away: self.away,
            spread: self.spread,
        }
    }

    #[must_use]
    pub const fn paced(self, pace: f64) -> Self {
        Self {
            pace: self.pace * pace,
            ..self
        }
    }

    #[must_use]
    pub const fn quieted(self, share: f32) -> Self {
        Self {
            gain: self.gain * share,
            ..self
        }
    }

    pub const fn loudness(&self) -> f32 {
        self.gain
    }

    pub const fn pace(&self) -> f64 {
        self.pace
    }
}

impl Ears {
    fn turned(&self, toward: Vec3) -> Vec3 {
        let ahead = self.ahead.normalize_or(Vec3::NEG_Z);
        let right = ahead
            .cross(self.up)
            .normalize_or(ahead.any_orthonormal_vector());

        let up = right.cross(ahead);

        Vec3::new(toward.dot(right), toward.dot(up), -toward.dot(ahead))
    }

    pub fn hear(&self, sounding: &Sounding) -> Heard {
        let loud = 10.0_f32.powf(sounding.decibels / DECIBELS_OF_TEN_TIMES);
        let pitch = f64::from(sounding.pitch);

        if sounding.is_everywhere {
            return Heard {
                toward: Vec3::ZERO,
                away: CLOSEST,
                gain: loud,
                pace: pitch,
                highest: HIGHEST_HEARD,
                spread: 1.0,
                is_everywhere: true,
            };
        }

        let apart = (sounding.at - self.at).as_vec3();
        let distance = apart.length();
        let around = (sounding.across / 2.0).max(CLOSEST);

        let away = distance.max(around);
        let behind = sounding.behind_a_wall.clamp(0.0, 1.0);

        let through_air = HIGHEST_HEARD / (1.0 + distance / AIR_HALVES_THE_HIGHEST_OVER);
        let highest = through_air
            .ln()
            .lerp(HIGHEST_THROUGH_A_WALL.min(through_air).ln(), behind)
            .exp();
        let nears = sounding.comes_nearer;
        let doppler = if nears.abs() > FASTEST {
            1.0
        } else {
            SOUND_GOES / (SOUND_GOES - nears)
        };

        Heard {
            toward: self.turned(apart.normalize_or_zero()),
            away,
            gain: loud / away * 1.0.lerp(LOUDNESS_THROUGH_A_WALL, behind),
            pace: pitch * doppler,
            highest,
            spread: (1.0 - distance / around).clamp(0.0, 1.0),
            is_everywhere: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec3, Vec3};

    use super::{Ears, Sounding};

    const EARS: Ears = Ears {
        at: DVec3::new(1000.0, 2.0, 0.0),
        ahead: Vec3::X,
        up: Vec3::Y,
    };

    fn bell() -> Sounding {
        Sounding {
            at: EARS.at + DVec3::X,
            decibels: 0.0,
            pitch: 1.0,
            across: 0.1,
            is_everywhere: false,
            comes_nearer: 0.0,
            behind_a_wall: 0.0,
        }
    }

    #[test]
    fn a_sound_is_half_as_strong_twice_as_far_away() {
        let from = |metres: f64| {
            EARS.hear(&Sounding {
                at: EARS.at + DVec3::X * metres,
                ..bell()
            })
        };

        assert!((from(1.0).gain - 1.0).abs() < 1e-4);
        assert!((from(2.0).gain - 0.5).abs() < 1e-4);
        assert!((from(64.0).gain - 1.0 / 64.0).abs() < 1e-4);
        assert!(from(64.0).highest < from(2.0).highest);
        assert!((from(0.0).gain - 4.0).abs() < 1e-4);
        assert!((from(0.0).spread - 1.0).abs() < 1e-4);
    }

    #[test]
    fn a_sound_comes_from_where_it_is_as_the_ears_are_turned() {
        let of = |toward: DVec3| {
            EARS.hear(&Sounding {
                at: EARS.at + toward,
                ..bell()
            })
            .toward
        };

        assert!(of(DVec3::X).distance(Vec3::NEG_Z) < 1e-5);
        assert!(of(DVec3::Z).distance(Vec3::X) < 1e-5);
        assert!(of(DVec3::Y).distance(Vec3::Y) < 1e-5);
    }

    #[test]
    fn what_comes_nearer_sounds_higher_and_what_is_behind_a_wall_duller() {
        let nearing = EARS.hear(&Sounding {
            comes_nearer: 34.3,
            ..bell()
        });
        let thrown_across_the_world = EARS.hear(&Sounding {
            comes_nearer: 1e6,
            ..bell()
        });
        let walled = EARS.hear(&Sounding {
            behind_a_wall: 1.0,
            ..bell()
        });

        assert!((nearing.pace - 1.0 / 0.9).abs() < 1e-6);
        assert!((thrown_across_the_world.pace - 1.0).abs() < 1e-9);
        assert!(walled.gain < 0.2 && walled.highest < 701.0);
    }
}
