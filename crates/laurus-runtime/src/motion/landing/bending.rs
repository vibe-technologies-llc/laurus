use std::f32::consts::{PI, TAU};

use glam::{Affine3A, DVec3, EulerRot, Mat3, Vec3};
use laurus_asset::{Carried, Gone, Playing, Rig};
use laurus_scene::Standing;

use super::super::parts::{BODY, JOINT, Landing};

const MOMENTS_MEASURED_A_SECOND: f32 = 120.0;
const LEAST_MOMENTS_MEASURED: usize = 8;
const MOST_MOMENTS_MEASURED: usize = 2400;
const LEAST_WAY_TO_GO_BY: f32 = 0.05;
const LEAST_TURN_TO_GO_BY: f32 = 0.09;
const METRES_A_SECOND_GONE_BESIDE_A_CLIP: f32 = 1.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Gauged {
    ground: f32,
    height: f32,
    turn: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Measured {
    from: f32,
    to: f32,
    gone: Vec<Gauged>,
}

pub struct Way<'a> {
    pub rig: &'a Rig,
    pub clip: usize,
    pub carried: Option<Carried>,
    pub hangs: Standing,
}

pub fn the_short_way(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

pub fn faces(standing: &Standing) -> f32 {
    let scale = standing.scale().max(f32::MIN_POSITIVE);

    (standing.turned * (1.0 / scale)).to_euler(EulerRot::YXZ).0
}

fn eased(share: f32) -> f32 {
    share * share * (3.0 - 2.0 * share)
}

impl Measured {
    fn whole(&self) -> Gauged {
        self.gone.last().copied().unwrap_or_default()
    }

    fn at(&self, seconds: f32) -> (Gauged, f32) {
        let share = if self.to > self.from {
            ((seconds - self.from) / (self.to - self.from)).clamp(0.0, 1.0)
        } else {
            1.0
        };

        let last = self.gone.len() - 1;
        let moment = share * last as f32;

        let before = (moment as usize).min(last);
        let after = (before + 1).min(last);

        let between = |of: fn(&Gauged) -> f32| {
            let [one, other] = [before, after].map(|at| of(&self.gone[at]));

            one + (other - one) * (moment - before as f32)
        };

        (
            Gauged {
                ground: between(|gone| gone.ground),
                height: between(|gone| gone.height),
                turn: between(|gone| gone.turn),
            },
            share,
        )
    }

    pub fn is_of(&self, from: f32, to: f32) -> bool {
        self.from == from && self.to == to
    }

    fn shares(&self, seconds: f32) -> Gauged {
        let whole = self.whole();
        let (now, passed) = self.at(seconds);

        if passed >= 1.0 {
            return Gauged {
                ground: 1.0,
                height: 1.0,
                turn: 1.0,
            };
        }

        let by = |now: f32, whole: f32, least: f32| (whole > least).then_some(now / whole);

        let ground =
            by(now.ground, whole.ground, LEAST_WAY_TO_GO_BY).unwrap_or_else(|| eased(passed));

        Gauged {
            ground,
            height: by(now.height, whole.height, LEAST_WAY_TO_GO_BY).unwrap_or(ground),
            turn: by(now.turn, whole.turn, LEAST_TURN_TO_GO_BY).unwrap_or(ground),
        }
    }

    pub fn farthest(&self, pace: f32, most: f32) -> f32 {
        let whole = self.whole();
        let seconds = (self.to - self.from) / pace;

        most * (whole.ground + whole.height).max(seconds * METRES_A_SECOND_GONE_BESIDE_A_CLIP)
    }
}

impl Way<'_> {
    fn gone(&self, from: f32, to: f32) -> Gone {
        let Some(carried) = &self.carried else {
            return Gone::default();
        };
        let gone = |seconds: f32| {
            self.rig
                .gone(carried, self.clip, seconds)
                .unwrap_or_default()
        };

        gone(from).back().then(gone(to))
    }

    pub fn from(&self, base: &Standing, from: f32, to: f32) -> Standing {
        if from == to {
            return *base;
        }

        let gone = self.gone(from, to);
        let turned = Mat3::from_rotation_y(gone.turned);

        let hangs_at = self.hangs.at.as_vec3();
        let along = hangs_at + self.hangs.turned * gone.along - turned * hangs_at;

        Standing {
            at: base.at + (base.turned * along).as_dvec3(),
            turned: base.turned * turned,
        }
    }

    pub fn measured(&self, base: &Standing, from: f32, to: f32) -> Measured {
        let moments = ((to - from) * MOMENTS_MEASURED_A_SECOND).ceil() as usize;
        let moments = moments.clamp(LEAST_MOMENTS_MEASURED, MOST_MOMENTS_MEASURED);

        let mut before = *base;
        let mut whole = Gauged::default();

        let mut gone = vec![whole];

        for moment in 1..=moments {
            let seconds = from + (to - from) * moment as f32 / moments as f32;
            let now = self.from(base, from, seconds);
            let by = (now.at - before.at).as_vec3();

            whole.ground += by.with_y(0.0).length();
            whole.height += by.y.abs();
            whole.turn += the_short_way(faces(&now) - faces(&before)).abs();
            gone.push(whole);
            before = now;
        }

        Measured { from, to, gone }
    }

    fn joint_at(&self, joint: usize, seconds: f32) -> Option<Affine3A> {
        let playing = Playing {
            clip: self.clip,
            seconds,
            share: 1.0,
        };

        self.rig
            .stands_under(&[playing], &[], self.carried.as_ref())
            .get(joint)
            .copied()
    }

    pub fn body_landed(
        &self,
        landing: &Landing,
        ends: (&Standing, f32),
        place: &Standing,
    ) -> Option<Standing> {
        let (as_the_clip_goes, seconds) = ends;

        let joint = if landing.joint.is_empty() {
            None
        } else {
            let joint = self.rig.joint_named(&landing.joint)?;

            Some((joint, self.joint_at(joint, seconds)?))
        };

        let of_the_joint = joint
            .filter(|_| landing.faces == JOINT)
            .and_then(|(joint, stands)| self.rig.turned_from_rest(joint, &stands))
            .unwrap_or(0.0);
        let by = if [JOINT, BODY].contains(&landing.faces.as_str()) {
            the_short_way(faces(place) - faces(as_the_clip_goes) - of_the_joint)
        } else {
            0.0
        };

        let turned = Mat3::from_rotation_y(by) * as_the_clip_goes.turned;
        let reaches = joint.map_or(Vec3::ZERO, |(_, stands)| {
            self.hangs.at.as_vec3() + self.hangs.turned * Vec3::from(stands.translation)
        });

        Some(Standing {
            at: place.at - (turned * reaches).as_dvec3(),
            turned,
        })
    }

    pub fn bent(
        &self,
        measured: &Measured,
        base: &Standing,
        (as_the_clip_goes, lands): (&Standing, &Standing),
        seconds: f32,
    ) -> Standing {
        let shares = measured.shares(seconds);
        let plainly = self.from(base, measured.from, seconds);

        let off = lands.at - as_the_clip_goes.at;
        let turned = the_short_way(faces(lands) - faces(as_the_clip_goes));

        let along = DVec3::new(
            f64::from(shares.ground),
            f64::from(shares.height),
            f64::from(shares.ground),
        );

        Standing {
            at: plainly.at + off * along,
            turned: Mat3::from_rotation_y(turned * shares.turn) * plainly.turned,
        }
    }
}

pub fn drawn_out(from: &Standing, through: &Standing, share: f64) -> Standing {
    let turned = the_short_way(faces(through) - faces(from));

    Standing {
        at: from.at + (through.at - from.at) / share,
        turned: Mat3::from_rotation_y(turned / share as f32) * from.turned,
    }
}
