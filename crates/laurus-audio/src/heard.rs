use glam::{DVec3, FloatExt, Vec3};

use crate::{RATE, faces::Faces, fade::Fade, falls::Falls, giving_way::Group, head::Posed};

pub const CLOSEST: f32 = 0.25;
pub const SOUND_GOES: f64 = 343.0;
pub const SOUND_GOES_IN_WATER: f64 = 1480.0;
const FASTEST: f64 = 250.0;
const HIGHEST_HEARD: f32 = 20_000.0;
const AIR_HALVES_THE_HIGHEST_OVER: f32 = 60.0;
const HIGHEST_THROUGH_A_WALL: f32 = 700.0;
const DECIBELS_OF_TEN_TIMES: f32 = 20.0;
const LEAST_KEPT: f32 = 1e-4;
const TOLD_OF_A_SIDE_UNDER_WATER: f32 = 0.25;
const LOST_ACROSS_THE_FACE: f32 = 29.5;
const HIGHEST_HEARD_BY_WET_EARS: f32 = 900.0;
pub const MOST_REFLECTIONS: usize = 6;
const MOST_DECIBELS_TOLD_AS_LOST: f32 = 120.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Losses {
    pub by_distance: f32,
    pub by_what_lies_between: f32,
    pub by_the_waters_face: f32,
    pub by_facing: f32,
    pub comes_round: bool,
}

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
pub struct Mirrored {
    pub at: DVec3,
    pub kept: Bands,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reflection {
    pub toward: Vec3,
    pub after: f32,
    pub gain: f32,
    pub highest: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ears {
    pub at: DVec3,
    pub ahead: Vec3,
    pub up: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parted {
    pub ears_under: f32,
    pub in_the_air: f32,
    pub in_the_water: f32,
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
    pub mirrored: [Option<Mirrored>; MOST_REFLECTIONS],
    pub parted: Option<Parted>,
    pub faces: Option<Faces>,
    pub spread: f32,
    pub falls: Option<Falls>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    pub(crate) toward: Vec3,
    pub(crate) away: f32,
    pub(crate) gain: f32,
    pub(crate) pace: f64,
    pub(crate) highest: f32,
    pub(crate) spread: f32,
    pub(crate) under_water: f32,
    pub(crate) is_everywhere: bool,
    pub(crate) sent: f32,
    pub(crate) reflections: [Reflection; MOST_REFLECTIONS],
    pub(crate) group: Option<Group>,
    pub(crate) is_well_heard: bool,
    pub(crate) fade: Fade,
    pub(crate) losses: Losses,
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

impl Parted {
    pub const IN_THE_AIR: Self = Self {
        ears_under: 0.0,
        in_the_air: 1.0,
        in_the_water: 0.0,
    };

    fn heard_on_their_side(self) -> f32 {
        self.in_the_air.lerp(self.in_the_water, self.ears_under)
    }

    pub fn decibels_lost(self) -> f32 {
        LOST_ACROSS_THE_FACE * (1.0 - self.heard_on_their_side())
    }

    fn share_of_the_way_in_the_air(self) -> f32 {
        let from_the_air = f32::midpoint(1.0, self.in_the_air);
        let from_the_water = (1.0 - self.in_the_water) / 2.0;

        from_the_air.lerp(from_the_water, self.ears_under)
    }

    fn goes(self) -> f64 {
        let in_the_air = f64::from(self.share_of_the_way_in_the_air());

        SOUND_GOES / (in_the_air + (1.0 - in_the_air) * SOUND_GOES / SOUND_GOES_IN_WATER)
    }

    fn highest_to_wet_ears(self, highest: f32) -> f32 {
        if self.ears_under <= 0.0 {
            return highest;
        }

        highest
            .ln()
            .lerp(HIGHEST_HEARD_BY_WET_EARS.min(highest).ln(), self.ears_under)
            .exp()
    }
}

fn decibels_lost_to(share: f32) -> f32 {
    (-DECIBELS_OF_TEN_TIMES * share.log10()).clamp(0.0, MOST_DECIBELS_TOLD_AS_LOST)
}

fn left_toward(ears: DVec3, from: DVec3, image: DVec3) -> Vec3 {
    let facing = (from - image).normalize_or_zero();
    let on_the_wall = from.midpoint(image);

    let mirrored_ears = ears - 2.0 * (ears - on_the_wall).dot(facing) * facing;

    (mirrored_ears - from).as_vec3()
}

fn highest_heard(kept: Bands, over: f32) -> f32 {
    let through_air = HIGHEST_HEARD / (1.0 + over / AIR_HALVES_THE_HIGHEST_OVER);
    let dulled = 1.0 - kept.highs_kept();

    through_air
        .ln()
        .lerp(HIGHEST_THROUGH_A_WALL.min(through_air).ln(), dulled)
        .exp()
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
            under_water: self.under_water,
        }
    }

    pub(crate) fn hardly_told(&self) -> f32 {
        self.under_water * (1.0 - TOLD_OF_A_SIDE_UNDER_WATER)
    }

    pub(crate) fn spread_between_speakers(&self) -> f32 {
        self.spread.lerp(1.0, self.hardly_told())
    }

    #[must_use]
    pub const fn paced(self, pace: f64) -> Self {
        Self {
            pace: self.pace * pace,
            ..self
        }
    }

    #[must_use]
    pub fn quieted(self, share: f32) -> Self {
        Self {
            gain: self.gain * share,
            sent: self.sent * share,
            reflections: self.reflections.map(|reflection| Reflection {
                gain: reflection.gain * share,
                ..reflection
            }),
            ..self
        }
    }

    #[must_use]
    pub const fn of_group(self, group: Option<Group>, is_well_heard: bool) -> Self {
        Self {
            group,
            is_well_heard,
            ..self
        }
    }

    pub const fn loudness(&self) -> f32 {
        self.gain * self.fade.loudest()
    }

    pub const fn loudness_now(&self) -> f32 {
        self.gain * self.fade.now
    }

    pub const fn losses(&self) -> Losses {
        self.losses
    }

    #[must_use]
    pub const fn faded(mut self, fade: Fade) -> Self {
        self.fade = fade;
        self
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
        let parted = sounding.parted.unwrap_or(Parted::IN_THE_AIR);
        let decibels = sounding.decibels - parted.decibels_lost();
        let loud = 10.0_f32.powf(decibels / DECIBELS_OF_TEN_TIMES);
        let pitch = f64::from(sounding.pitch);

        if sounding.is_everywhere {
            let is_open = sounding.passes == Bands::OPEN;

            return Heard {
                toward: Vec3::ZERO,
                away: CLOSEST,
                gain: if is_open {
                    loud
                } else {
                    loud * sounding.passes.loudness()
                },
                pace: pitch,
                highest: parted.highest_to_wet_ears(if is_open {
                    HIGHEST_HEARD
                } else {
                    highest_heard(sounding.passes, 0.0)
                }),
                spread: 1.0,
                under_water: 0.0,
                is_everywhere: true,
                sent: 0.0,
                reflections: [Reflection::default(); MOST_REFLECTIONS],
                group: None,
                is_well_heard: false,
                fade: Fade::NONE,
                losses: Losses {
                    by_distance: 0.0,
                    by_what_lies_between: if is_open {
                        0.0
                    } else {
                        decibels_lost_to(sounding.passes.loudness())
                    },
                    by_the_waters_face: parted.decibels_lost(),
                    by_facing: 0.0,
                    comes_round: false,
                },
            };
        }

        let apart = (sounding.at - self.at).as_vec3();
        let distance = apart.length();
        let around = (sounding.across / 2.0).max(CLOSEST);

        let away = distance.max(around);
        let falling = |way: f32| sounding.falls.map_or(1.0 / way, |falls| falls.gain_at(way));

        let straight = sounding.passes.scaled(falling(away));
        let (round, toward) = sounding.bent.map_or((Bands::SHUT, apart), |bent| {
            let to_the_edge = (bent.round - self.at).as_vec3();
            let way = (distance + bent.farther_by as f32).max(around);

            (bent.kept.scaled(falling(way)), to_the_edge)
        });

        let open = straight.plus(round);
        let faced = |share: Bands, round_by: DVec3| {
            sounding.faces.map_or(share, |faces| {
                let toward = (round_by - sounding.at).as_vec3();
                let apart_from_it = (distance / around).min(1.0);

                share.times(faces.kept_toward(toward, apart_from_it))
            })
        };
        let straight = faced(straight, self.at);
        let round = faced(round, sounding.bent.map_or(self.at, |bent| bent.round));

        let heard = straight.plus(round);
        let lost_by_facing = if sounding.faces.is_some() && open.loudness() > LEAST_KEPT {
            decibels_lost_to(heard.loudness() / open.loudness())
        } else {
            0.0
        };
        let straight_share = straight.loudness() / heard.loudness().max(LEAST_KEPT);
        let toward = apart
            .normalize_or_zero()
            .lerp(toward.normalize_or_zero(), 1.0 - straight_share)
            .normalize_or(apart.normalize_or_zero());

        let in_the_air = parted.share_of_the_way_in_the_air();
        let goes = parted.goes();
        let nears = sounding.comes_nearer;

        let doppler = if nears.abs() > FASTEST {
            1.0
        } else {
            goes / (goes - nears)
        };

        Heard {
            toward: self.turned(toward),
            away,
            gain: loud * heard.loudness(),
            pace: pitch * doppler,
            highest: parted.highest_to_wet_ears(highest_heard(heard, distance * in_the_air)),
            spread: (1.0 - distance / around)
                .clamp(0.0, 1.0)
                .max(sounding.spread.min(1.0)),
            under_water: parted.ears_under,
            is_everywhere: false,
            sent: loud
                * sounding.sent.max(0.0)
                * sounding.faces.map_or(1.0, Faces::kept_all_round)
                * sounding.falls.map_or(1.0, |falls| falls.kept_at(away)),
            reflections: sounding.mirrored.map(|mirrored| {
                mirrored.map_or_else(Reflection::default, |mirrored| {
                    let left = left_toward(self.at, sounding.at, mirrored.at);
                    let kept = sounding.faces.map_or(mirrored.kept, |faces| {
                        mirrored.kept.times(faces.kept_toward(left, 1.0))
                    });

                    self.reflection(
                        &Mirrored { kept, ..mirrored },
                        (loud, away),
                        (parted, sounding.falls),
                    )
                })
            }),
            group: None,
            is_well_heard: false,
            fade: Fade::NONE,
            losses: Losses {
                by_distance: sounding
                    .falls
                    .map_or(DECIBELS_OF_TEN_TIMES * away.log10(), |falls| {
                        decibels_lost_to(falls.gain_at(away))
                    }),
                by_what_lies_between: match sounding.falls {
                    None => decibels_lost_to(open.loudness() * away),

                    Some(falls) if falls.gain_at(away) > 0.0 => {
                        decibels_lost_to(open.loudness() / falls.gain_at(away))
                    }

                    Some(_) => 0.0,
                },
                by_the_waters_face: parted.decibels_lost(),
                by_facing: lost_by_facing,
                comes_round: straight_share < 0.5 && sounding.bent.is_some(),
            },
        }
    }

    fn reflection(
        &self,
        mirrored: &Mirrored,
        (loud, away): (f32, f32),
        (parted, falls): (Parted, Option<Falls>),
    ) -> Reflection {
        let apart = (mirrored.at - self.at).as_vec3();
        let way = apart.length().max(away);

        Reflection {
            toward: self.turned(apart.normalize_or_zero()),
            after: (way - away) / parted.goes() as f32,
            gain: falls.map_or_else(
                || loud * mirrored.kept.loudness() / way,
                |falls| loud * mirrored.kept.loudness() * falls.gain_at(way),
            ),
            highest: parted.highest_to_wet_ears(highest_heard(
                mirrored.kept,
                way * parted.share_of_the_way_in_the_air(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec3, Vec3};

    use super::{Bands, Bent, Ears, MOST_REFLECTIONS, Mirrored, SOUND_GOES, Sounding};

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
            mirrored: [None; MOST_REFLECTIONS],
            parted: None,
            faces: None,
            spread: 0.0,
            falls: None,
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
    fn a_wall_brings_a_sound_back_as_from_behind_it_later_by_the_longer_way() {
        let bell_ahead = EARS.at + DVec3::X * 10.0;
        let behind_a_wall_at_the_right = bell_ahead + DVec3::Z * 24.0;
        let mut mirrored = [None; MOST_REFLECTIONS];

        mirrored[2] = Some(Mirrored {
            at: behind_a_wall_at_the_right,
            kept: Bands {
                low: 0.8,
                mid: 0.8,
                high: 0.2,
            },
        });

        let heard = EARS.hear(&Sounding {
            at: bell_ahead,
            mirrored,
            ..bell()
        });
        let quieter = heard.quieted(0.5);

        let echo = heard.reflections[2];

        assert!((echo.after - 16.0 / SOUND_GOES as f32).abs() < 1e-4);
        assert!(
            echo.toward
                .distance(Vec3::new(24.0, 0.0, -10.0).normalize())
                < 1e-5
        );
        assert!((echo.gain - 0.8 / 26.0).abs() < 1e-5);
        assert!(echo.highest < 0.5 * heard.highest);
        assert!((quieter.reflections[2].gain - 0.4 / 26.0).abs() < 1e-5);
        assert!(heard.reflections[0].gain == 0.0);
    }
}
