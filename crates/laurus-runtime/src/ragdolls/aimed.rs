use std::sync::Arc;

use bevy_ecs::{entity::Entity, hierarchy::Children, resource::Resource, world::World};
use glam::{DVec3, Vec3};
use laurus_asset::Rig;
use laurus_physics::{Limbs, Met, Past, Physics, Stretch, Walker, who_walks};

use super::{
    Bone, Ragdoll, bones_below,
    fallen::{Seen, body_of, in_the_world},
    held_out::{HeldOut, held_out},
    hung_below,
    plan::{Planned, all_below, planned},
};
use crate::motion::{Posture, stands_now};

const MOST_FIGURES_A_RAY_LOOKS_THROUGH: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub struct Aimed {
    pub met: Met,
    pub joint: Option<String>,
}

struct Shaped {
    rig: Arc<Rig>,
    bones: Vec<Bone>,
    hung: Vec<String>,
    plan: Arc<[Planned]>,
}

#[derive(Default, Resource)]
struct Shapes(Vec<Shaped>);

impl Shapes {
    fn of(&mut self, rig: &Arc<Rig>, bones: Vec<Bone>, hung: Vec<String>) -> Arc<[Planned]> {
        let made = self.0.iter().find(|shaped| {
            Arc::ptr_eq(&shaped.rig, rig) && shaped.bones == bones && shaped.hung == hung
        });

        if let Some(shaped) = made {
            return Arc::clone(&shaped.plan);
        }

        let named: Vec<&str> = hung.iter().map(String::as_str).collect();
        let plan: Arc<[Planned]> = planned(rig, &bones, &all_below(rig, &named)).into();

        self.0.retain(|shaped| Arc::strong_count(&shaped.rig) > 1);
        self.0.push(Shaped {
            rig: Arc::clone(rig),
            bones,
            hung,
            plan: Arc::clone(&plan),
        });

        plan
    }
}

pub(super) fn figure_met(world: &World, entity: Entity) -> Option<Entity> {
    let met = world.get_entity(entity).ok()?;

    if met.contains::<Ragdoll>() {
        return Some(entity);
    }

    if !met.contains::<Walker>() {
        return None;
    }

    let mut to_see = vec![entity];

    while let Some(above) = to_see.pop() {
        for child in world.get::<Children>(above).into_iter().flatten() {
            if world.get::<Ragdoll>(*child).is_some() && who_walks(world, *child) == Some(entity) {
                return Some(*child);
            }

            to_see.push(*child);
        }
    }

    None
}

fn stretches(world: &World, figure: Entity, plan: &[Planned]) -> Option<Vec<Stretch>> {
    if let Some(limbs) = world.get::<Limbs>(figure) {
        if !limbs.has_stepped() || limbs.limbs.len() != plan.len() {
            return None;
        }

        let lying = limbs
            .limbs
            .iter()
            .zip(&limbs.is)
            .map(|(limb, laid)| Stretch {
                at: laid.at,
                reaches: laid.turned * limb.reaches,
                round: limb.round,
            })
            .collect();

        return Some(lying);
    }

    let posture = world.get::<Posture>(figure)?;
    let model = stands_now(world, figure);
    let scale = f64::from(model.scale());
    let stands = posture.stood();

    if stands.len() != posture.rig().joints.len() {
        return None;
    }

    let joints = in_the_world(&Seen { model, stands });

    plan.iter()
        .map(|limb| {
            let (at, turned) = body_of(joints.get(limb.joint)?);

            Some(Stretch {
                at,
                reaches: turned * limb.reaches.as_dvec3() * scale,
                round: f64::from(limb.round) * scale,
            })
        })
        .collect()
}

pub(super) fn plan_of(world: &mut World, figure: Entity) -> Option<Arc<[Planned]>> {
    let rig = Arc::clone(world.get::<Posture>(figure)?.rig());
    let bones = bones_below(world, figure);
    let hung = hung_below(world, figure);

    Some(world.get_resource_or_init::<Shapes>().of(&rig, bones, hung))
}

fn on_a_limb(
    world: &mut World,
    figure: Entity,
    (from, toward, farthest): (DVec3, Vec3, f64),
) -> Option<Aimed> {
    let rig = Arc::clone(world.get::<Posture>(figure)?.rig());
    let plan = plan_of(world, figure)?;
    let stretches = stretches(world, figure, &plan)?;

    let (limb, met) = world
        .get_resource::<Physics>()?
        .ray_on_limbs(figure, from, toward, farthest, stretches)?;
    let joint = rig.joints.get(plan.get(limb)?.joint)?.name.clone();

    Some(Aimed {
        met,
        joint: Some(joint),
    })
}

fn refined(world: &mut World, met: Met, line: (DVec3, Vec3, f64)) -> Aimed {
    let limb = figure_met(world, met.entity).and_then(|figure| on_a_limb(world, figure, line));

    limb.map_or(Aimed { met, joint: None }, |mut limb| {
        limb.met.entity = met.entity;
        limb
    })
}

fn outside_the_round_shape(
    world: &mut World,
    held: &HeldOut,
    line: (DVec3, Vec3, f64),
) -> Option<Aimed> {
    let mut limb = on_a_limb(world, held.figure, line)?;

    limb.met.entity = held.met;
    Some(limb)
}

pub fn ray(
    world: &mut World,
    from: DVec3,
    toward: Vec3,
    farthest: f64,
    past: Past<'_>,
) -> Option<Aimed> {
    let mut passed = past.others.to_vec();
    let mut nearest: Option<Aimed> = None;
    let mut reaches = farthest;
    let mut posed = 0;

    while posed < MOST_FIGURES_A_RAY_LOOKS_THROUGH {
        let looks_past = Past {
            others: &passed,
            ..past
        };

        let Some(met) = world
            .get_resource::<Physics>()?
            .ray(from, toward, reaches, looks_past)
        else {
            break;
        };

        let aimed = refined(world, met, (from, toward, farthest));
        let is_the_surface_first_met = aimed.joint.is_none();

        if aimed.met.distance <= reaches {
            reaches = aimed.met.distance;
            nearest = Some(aimed);
        }

        if is_the_surface_first_met {
            break;
        }

        passed.push(met.entity);
        posed += 1;
    }

    let looks_past = Past {
        others: &passed,
        ..past
    };

    for held in held_out(world, from, toward, reaches, looks_past)
        .into_iter()
        .take(MOST_FIGURES_A_RAY_LOOKS_THROUGH - posed)
    {
        if held.enters > reaches {
            break;
        }

        if let Some(limb) = outside_the_round_shape(world, &held, (from, toward, reaches))
            && (nearest.is_none() || limb.met.distance < reaches)
        {
            reaches = limb.met.distance;
            nearest = Some(limb);
        }
    }

    nearest
}

pub fn ray_all(
    world: &mut World,
    from: DVec3,
    toward: Vec3,
    farthest: f64,
    past: Past<'_>,
) -> Vec<Aimed> {
    let Some(physics) = world.get_resource::<Physics>() else {
        return Vec::new();
    };
    let met = physics.ray_all(from, toward, farthest, past);

    let mut passed = past.others.to_vec();

    passed.extend(met.iter().map(|met| met.entity));

    let mut aimed: Vec<Aimed> = met
        .into_iter()
        .map(|met| refined(world, met, (from, toward, farthest)))
        .collect();

    let posed = aimed.iter().filter(|aimed| aimed.joint.is_some()).count();
    let looks_past = Past {
        others: &passed,
        ..past
    };

    for held in held_out(world, from, toward, farthest, looks_past)
        .into_iter()
        .take(MOST_FIGURES_A_RAY_LOOKS_THROUGH.saturating_sub(posed))
    {
        aimed.extend(outside_the_round_shape(
            world,
            &held,
            (from, toward, farthest),
        ));
    }

    aimed.sort_by(|one, other| {
        one.met
            .distance
            .total_cmp(&other.met.distance)
            .then(one.met.entity.cmp(&other.met.entity))
    });
    aimed
}
