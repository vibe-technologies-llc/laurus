use std::f64::consts::PI;

use bevy_ecs::{component::Component, entity::Entity};
use glam::{Affine3A, DAffine3, DQuat, DVec3, Mat3, Vec3};
use laurus_asset::Rig;
use laurus_physics::{Laid, Limb, Limbs};
use laurus_scene::Standing;

use super::{lain::Lain, plan::Planned};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hangs {
    OnALimb { limb: usize, within: Affine3A },
    Below { above: usize, own: Affine3A },
    Kept(Affine3A),
}

#[derive(Clone, Debug, PartialEq, Component)]
pub struct Fallen {
    hangs: Vec<Hangs>,
    model_in_the_hips: DQuat,
    pub(super) hips_stand_at: f64,
    pub(super) facing: Option<DVec3>,
    pub(super) still_for: f32,
    pub(super) carrier: Entity,
}

#[derive(Clone, Copy)]
pub(super) struct Seen<'a> {
    pub model: Standing,
    pub stands: &'a [Affine3A],
}

pub(super) struct Made {
    pub limbs: Vec<Limb>,
    pub fallen: Fallen,
}

fn world_of(standing: &Standing) -> DAffine3 {
    DAffine3::from_mat3_translation(standing.turned.as_dmat3(), standing.at)
}

fn wide(stand: &Affine3A) -> DAffine3 {
    DAffine3::from_mat3_translation(
        Mat3::from(stand.matrix3).as_dmat3(),
        Vec3::from(stand.translation).as_dvec3(),
    )
}

fn near(stand: &DAffine3) -> Affine3A {
    Affine3A::from_mat3_translation(stand.matrix3.as_mat3(), stand.translation.as_vec3())
}

pub(super) fn body_of(joint: &DAffine3) -> (DVec3, DQuat) {
    let (_, turned, at) = joint.to_scale_rotation_translation();

    (at, turned.normalize())
}

fn wrapped(radians: f64) -> f64 {
    radians - 2.0 * PI * (radians / (2.0 * PI)).round()
}

pub(super) fn in_the_world(seen: &Seen<'_>) -> Vec<DAffine3> {
    let model = world_of(&seen.model);

    seen.stands
        .iter()
        .map(|stand| model * wide(stand))
        .collect()
}

fn moving(now: &DAffine3, before: &DAffine3, seconds: f64) -> (DVec3, DVec3) {
    let (at, turned) = body_of(now);
    let (was_at, was_turned) = body_of(before);

    let (axis, angle) = (turned * was_turned.inverse()).normalize().to_axis_angle();

    let velocity = (at - was_at) / seconds;
    let spin = axis * wrapped(angle) / seconds;

    if velocity.is_finite() && spin.is_finite() {
        (velocity, spin)
    } else {
        (DVec3::ZERO, DVec3::ZERO)
    }
}

pub(super) fn made(
    rig: &Rig,
    plan: &[Planned],
    now: Seen<'_>,
    hung: &[Affine3A],
    before: Option<(Seen<'_>, f32)>,
    kilograms: f64,
    carrier: Entity,
) -> Option<Made> {
    let joints = rig.joints.len();
    let hips = plan.first()?;

    if now.stands.len() != joints
        || hung.len() != joints
        || plan.iter().any(|limb| limb.joint >= joints)
    {
        return None;
    }

    let scale = f64::from(now.model.scale());
    let world = in_the_world(&now);
    let earlier = before
        .filter(|(seen, seconds)| seen.stands.len() == joints && *seconds > 0.0)
        .map(|(seen, seconds)| (in_the_world(&seen), f64::from(seconds)));

    let limbs: Vec<Limb> = plan
        .iter()
        .map(|planned| {
            let (at, turned) = body_of(&world[planned.joint]);
            let (velocity, spin) =
                earlier
                    .as_ref()
                    .map_or((DVec3::ZERO, DVec3::ZERO), |(earlier, seconds)| {
                        moving(&world[planned.joint], &earlier[planned.joint], *seconds)
                    });

            Limb {
                under: planned.under,
                starts: Laid {
                    at,
                    turned,
                    velocity,
                    spin,
                },
                reaches: planned.reaches.as_dvec3() * scale,
                round: f64::from(planned.round) * scale,
                kilograms: kilograms * f64::from(planned.share),
                bends: planned.bends,
                axis: planned.axis.as_dvec3(),
                rests_at: planned.rests_at.as_dvec3() * scale,
                rests_turned: planned.rests_turned.as_dquat(),
            }
        })
        .collect();

    if limbs.iter().any(|limb| !limb.starts.at.is_finite()) {
        return None;
    }

    let hangs = (0..joints)
        .map(|joint| {
            if let Some(limb) = plan.iter().position(|planned| planned.joint == joint) {
                let starts = &limbs[limb].starts;
                let body = DAffine3::from_rotation_translation(starts.turned, starts.at);

                return Hangs::OnALimb {
                    limb,
                    within: near(&(body.inverse() * world[joint])),
                };
            }

            match rig.joints[joint]
                .under
                .map(|under| under as usize)
                .filter(|under| *under < joint)
            {
                Some(above) => Hangs::Below {
                    above,
                    own: hung[above].inverse() * hung[joint],
                },
                None => Hangs::Kept(now.stands[joint]),
            }
        })
        .collect();

    let rest = rig.stands(&[]);
    let lowest = rest
        .iter()
        .map(|stand| stand.translation.y)
        .fold(f32::MAX, f32::min);

    let hips_stand_at = rest
        .get(hips.joint)
        .map_or(0.0, |stand| f64::from(stand.translation.y - lowest) * scale);
    let model_turned = DQuat::from_mat3(&(now.model.turned * (1.0 / now.model.scale())).as_dmat3());

    Some(Made {
        fallen: Fallen {
            hangs,
            model_in_the_hips: (limbs[0].starts.turned.inverse() * model_turned).normalize(),
            hips_stand_at,
            facing: None,
            still_for: 0.0,
            carrier,
        },
        limbs,
    })
}

impl Fallen {
    pub fn lain(&self, limbs: &Limbs) -> Lain {
        Lain {
            limbs: limbs.is.clone(),
            still_for: self.still_for,
        }
    }

    pub(super) fn posed(&self, bodies: &[Laid], model: &Standing) -> Option<Vec<Affine3A>> {
        let back = world_of(model).inverse();
        let mut stands: Vec<Affine3A> = Vec::with_capacity(self.hangs.len());

        for hangs in &self.hangs {
            let stand = match *hangs {
                Hangs::OnALimb { limb, within } => {
                    let body = bodies.get(limb)?;

                    near(
                        &(back
                            * DAffine3::from_rotation_translation(body.turned, body.at)
                            * wide(&within)),
                    )
                }

                Hangs::Below { above, own } => *stands.get(above)? * own,
                Hangs::Kept(stand) => stand,
            };

            stands.push(stand);
        }

        Some(stands)
    }

    pub(super) fn faces(&self, hips: &Laid) -> Option<DVec3> {
        let implied = hips.turned * self.model_in_the_hips;
        let ahead = implied * DVec3::Z;
        let up = implied * DVec3::Y;

        (ahead - up * ahead.y).with_y(0.0).try_normalize()
    }
}
