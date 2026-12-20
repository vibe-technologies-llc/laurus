use glam::{DVec3, FloatExt, Vec3};

use crate::{RATE, head::Posed};

pub const CLOSEST: f32 = 0.25;
pub const SOUND_GOES: f64 = 343.0;
const FASTEST: f64 = 250.0;
const HIGHEST_HEARD: f32 = 20_000.0;
const AIR_HALVES_THE_HIGHEST_OVER: f32 = 60.0;
const HIGHEST_THROUGH_A_WALL: f32 = 700.0;
const DECIBELS_OF_TEN_TIMES: f32 = 20.0;
const LEAST_KEPT: f32 = 1e-4;
pub const MOST_REFLECTIONS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bands {
    pub low: f32,
    pub mid: f32,
    pub high: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bent {
    pub round: DVec3,
    pub farther_by: f64,
    pub kept: Bands,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    pub at: DVec3,
    pub kept: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    pub rings_for: Bands,
    pub walls: [Option<Wall>; MOST_REFLECTIONS],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reflection {
    pub toward: Vec3,
    pub after: f32,
    pub gain: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Echoes {
    pub rings_for: Bands,
    pub reflections: [Reflection; MOST_REFLECTIONS],
}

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
    pub passes: Bands,
    pub bent: Option<Bent>,
    pub sent: f32,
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
    pub(crate) sent: f32,
}

impl Bands {
    pub const OPEN: Self = Self::splat(1.0);
    pub const SHUT: Self = Self::splat(0.0);

    pub const fn splat(share: f32) -> Self {
        Self {
            low: share,
            mid: share,
            high: share,
        }
    }

    #[must_use]
    pub fn times(self, other: Self) -> Self {
        Self {
            low: self.low * other.low,
            mid: self.mid * other.mid,
            high: self.high * other.high,
        }
    }

    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        Self {
            low: self.low + other.low,
            mid: self.mid + other.mid,
            high: self.high + other.high,
        }
    }

    #[must_use]
    pub fn scaled(self, by: f32) -> Self {
        Self {
            low: self.low * by,
            mid: self.mid * by,
            high: self.high * by,
        }
    }

    pub fn loudness(self) -> f32 {
        (self.low + 2.0 * self.mid) / 3.0
    }

    pub fn is_finite(self) -> bool {
        self.low.is_finite() && self.mid.is_finite() && self.high.is_finite()
    }

    fn highs_kept(self) -> f32 {
        let loudness = self.loudness();

        if loudness <= LEAST_KEPT {
            return 1.0;
        }

        (self.high / loudness).clamp(0.0, 1.0)
    }
}

impl Default for Echoes {
    fn default() -> Self {
        Self {
            rings_for: Bands::SHUT,
            reflections: [Reflection::default(); MOST_REFLECTIONS],
        }
    }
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
                sent: 0.0,
            };
        }

        let apart = (sounding.at - self.at).as_vec3();
        let distance = apart.length();
        let around = (sounding.across / 2.0).max(CLOSEST);

        let away = distance.max(around);
        let straight = sounding.passes.scaled(1.0 / away);
        let (round, toward) = sounding.bent.map_or((Bands::SHUT, apart), |bent| {
            let to_the_edge = (bent.round - self.at).as_vec3();
            let way = (distance + bent.farther_by as f32).max(around);

            (bent.kept.scaled(1.0 / way), to_the_edge)
        });

        let heard = straight.plus(round);
        let straight_share = straight.loudness() / heard.loudness().max(LEAST_KEPT);
        let toward = apart
            .normalize_or_zero()
            .lerp(toward.normalize_or_zero(), 1.0 - straight_share)
            .normalize_or(apart.normalize_or_zero());

        let through_air = HIGHEST_HEARD / (1.0 + distance / AIR_HALVES_THE_HIGHEST_OVER);
        let dulled = 1.0 - heard.highs_kept();

        let highest = through_air
            .ln()
            .lerp(HIGHEST_THROUGH_A_WALL.min(through_air).ln(), dulled)
            .exp();
        let nears = sounding.comes_nearer;
        let doppler = if nears.abs() > FASTEST {
            1.0
        } else {
            SOUND_GOES / (SOUND_GOES - nears)
        };

        Heard {
            toward: self.turned(toward),
            away,
            gain: loud * heard.loudness(),
            pace: pitch * doppler,
            highest,
            spread: (1.0 - distance / around).clamp(0.0, 1.0),
            is_everywhere: false,
            sent: loud * sounding.sent.max(0.0),
        }
    }

    pub fn echoes(&self, space: &Space) -> Echoes {
        let reflections = space.walls.map(|wall| {
            wall.map_or_else(Reflection::default, |wall| {
                let apart = (wall.at - self.at).as_vec3();
                let there_and_back = 2.0 * apart.length();

                Reflection {
                    toward: self.turned(apart.normalize_or_zero()),
                    after: there_and_back / SOUND_GOES as f32,
                    gain: wall.kept.clamp(0.0, 1.0) / there_and_back.max(1.0),
                }
            })
        });

        Echoes {
            rings_for: space.rings_for,
            reflections,
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec3, Vec3};

    use super::{Bands, Bent, Ears, MOST_REFLECTIONS, SOUND_GOES, Sounding, Space, Wall};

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
            passes: Bands::OPEN,
            bent: None,
            sent: 0.0,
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
            passes: Bands {
                low: 0.2,
                mid: 0.15,
                high: 0.0,
            },
            ..bell()
        });

        assert!((nearing.pace - 1.0 / 0.9).abs() < 1e-6);
        assert!((thrown_across_the_world.pace - 1.0).abs() < 1e-9);
        assert!(walled.gain < 0.2 && walled.highest < 701.0);
    }

    #[test]
    fn a_curtain_lets_through_more_than_a_wall_and_keeps_more_of_the_highs() {
        let through = |passes: Bands| EARS.hear(&Sounding { passes, ..bell() });

        let curtain = through(Bands {
            low: 0.9,
            mid: 0.7,
            high: 0.5,
        });
        let wall = through(Bands {
            low: 0.05,
            mid: 0.01,
            high: 0.001,
        });

        assert!(curtain.gain > 10.0 * wall.gain);
        assert!(curtain.highest > wall.highest);
    }

    #[test]
    fn a_sound_round_a_corner_is_heard_from_the_corner_and_quieter_by_the_way_round() {
        let corner = EARS.at + DVec3::new(3.0, 0.0, 3.0);
        let behind_the_corner = Sounding {
            at: EARS.at + DVec3::new(6.0, 0.0, 6.0),
            passes: Bands::SHUT,
            bent: Some(Bent {
                round: corner,
                farther_by: 2.0,
                kept: Bands::splat(0.5),
            }),
            ..bell()
        };
        let in_the_open = Sounding {
            at: behind_the_corner.at,
            ..bell()
        };

        let bent = EARS.hear(&behind_the_corner);
        let open = EARS.hear(&in_the_open);
        let toward_the_corner = EARS.turned((corner - EARS.at).as_vec3().normalize());

        assert!(bent.toward.distance(toward_the_corner) < 1e-4, "{bent:?}");
        assert!(bent.gain < 0.5 * open.gain);
        assert!(bent.gain > 0.0);
    }

    #[test]
    fn a_wall_beside_the_ears_echoes_back_after_the_time_sound_takes_there_and_back() {
        let wall = Wall {
            at: EARS.at + DVec3::Z * 17.15,
            kept: 0.8,
        };
        let mut walls = [None; MOST_REFLECTIONS];

        walls[0] = Some(wall);

        let echoes = EARS.echoes(&Space {
            rings_for: Bands::splat(1.2),
            walls,
        });
        let first = echoes.reflections[0];

        assert!((first.after - 34.3 / SOUND_GOES as f32).abs() < 1e-4);
        assert!(first.toward.distance(Vec3::X) < 1e-5);
        assert!((first.gain - 0.8 / 34.3).abs() < 1e-5);
        assert!(echoes.reflections[1..].iter().all(|none| none.gain == 0.0));
    }
}
