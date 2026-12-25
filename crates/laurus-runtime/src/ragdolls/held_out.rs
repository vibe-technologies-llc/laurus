use bevy_ecs::{
    change_detection::DetectChangesMut,
    entity::Entity,
    hierarchy::ChildOf,
    lifecycle::RemovedComponents,
    query::{Changed, Or, QueryState, With, Without},
    resource::Resource,
    system::Query,
    world::World,
};
use glam::{DVec3, Vec3};
use laurus_physics::{Limbs, Past, Physics, Walker};
use laurus_scene::{Place, is_out_of_play};

use super::{
    Bone, Ragdoll,
    aimed::{figure_met, plan_of},
};
use crate::motion::{Posture, Swing, stands_now};

pub(super) struct HeldOut {
    pub figure: Entity,
    pub met: Entity,
    pub enters: f64,
}

const METRES_A_SOLID_MAY_STAND_OFF_ITS_FIGURE: f64 = 1.0;

type Stander<'a> = (Entity, &'a Posture);
type AreStanding = (With<Ragdoll>, Without<Limbs>);
type AreBentAnew = Or<(Changed<Bone>, Changed<Swing>)>;

#[derive(Clone, Copy, Default, Resource)]
struct WidestReach(f64);

fn learns_the_widest_limbs(world: &mut World, unknown: Vec<Entity>) {
    for figure in unknown {
        let widest = plan_of(world, figure).map(|plan| {
            plan.iter()
                .map(|limb| limb.reaches.length() + limb.round)
                .fold(0.0, f32::max)
        });

        if let Some(widest) = widest
            && let Some(posture) = world.get::<Posture>(figure)
        {
            posture.keeps_its_widest_limb(widest);
        }
    }
}

fn has_a_pose(posture: &Posture) -> bool {
    !posture.stood().is_empty() && posture.stood().len() == posture.rig().joints.len()
}

fn reaches_from_its_walker(world: &World, figure: Entity, posture: &Posture) -> Option<f64> {
    let within = posture.joints_within();
    let widest = posture.widest_limb()?;

    let mut scale = 1.0;
    let mut off = 0.0;
    let mut under = Some(figure);
    let mut is_walked = false;

    while let Some(entity) = under {
        let place = world.get::<Place>(entity);
        let grows = place.map_or(1.0, |place| f64::from(place.scale.abs()));

        is_walked |= world.get::<Walker>(entity).is_some();
        scale *= grows;
        off *= grows;

        if !is_walked {
            off += place.map_or(0.0, |place| DVec3::from(place.at).length());
        }

        under = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }

    let off = if is_walked { off } else { 0.0 };

    Some(off + f64::from(within.middle.length() + within.radius + widest) * scale)
}

pub fn reaches_are_measured(
    world: &mut World,
    figures: &mut QueryState<Stander<'static>, AreStanding>,
) {
    let unknown: Vec<Entity> = figures
        .iter(world)
        .filter(|(_, posture)| has_a_pose(posture) && posture.widest_limb().is_none())
        .map(|(figure, _)| figure)
        .collect();

    learns_the_widest_limbs(world, unknown);

    let widest = figures
        .iter(world)
        .filter(|(_, posture)| has_a_pose(posture))
        .filter_map(|(figure, posture)| reaches_from_its_walker(world, figure, posture))
        .fold(0.0, f64::max);

    world.insert_resource(WidestReach(widest));
}

fn held_out_by(
    world: &World,
    physics: &Physics,
    met: Entity,
    past: Past<'_>,
    passes_by: &impl Fn(DVec3, f64) -> Option<f64>,
) -> Option<HeldOut> {
    if !physics.is_met_by_rays(world, met, past) {
        return None;
    }

    let figure = figure_met(world, met)?;
    let posture = world.get::<Posture>(figure)?;
    let is_passed = past.others.contains(&figure) || past.one == Some(figure);

    if is_passed
        || is_out_of_play(world, figure)
        || world.get::<Limbs>(figure).is_some()
        || !has_a_pose(posture)
    {
        return None;
    }

    let within = posture.joints_within();
    let widest = posture.widest_limb()?;
    let model = stands_now(world, figure);

    let middle = model.at + (model.turned * within.middle).as_dvec3();
    let round = f64::from(within.radius + widest) * f64::from(model.scale());

    passes_by(middle, round).map(|enters| HeldOut {
        figure,
        met,
        enters,
    })
}

pub(super) fn held_out(
    world: &World,
    from: DVec3,
    toward: Vec3,
    farthest: f64,
    past: Past<'_>,
) -> Vec<HeldOut> {
    let Some(&WidestReach(widest)) = world.get_resource::<WidestReach>() else {
        return Vec::new();
    };
    let Some(physics) = world.get_resource::<Physics>() else {
        return Vec::new();
    };
    let Some(passes_by) = physics.rounds_on_a_ray(from, toward, farthest) else {
        return Vec::new();
    };

    if widest <= 0.0 {
        return Vec::new();
    }

    let mut found: Vec<HeldOut> = physics
        .owners_near_a_ray(
            from,
            toward,
            farthest,
            widest + METRES_A_SOLID_MAY_STAND_OFF_ITS_FIGURE,
        )
        .into_iter()
        .filter_map(|met| held_out_by(world, physics, met, past, &passes_by))
        .collect();

    found.sort_by(|one, other| {
        one.enters
            .total_cmp(&other.enters)
            .then(one.met.cmp(&other.met))
    });
    found
}

pub fn widest_limbs_are_forgotten(
    changed: Query<'_, '_, (), AreBentAnew>,
    mut bones_gone: RemovedComponents<'_, '_, Bone>,
    mut swings_gone: RemovedComponents<'_, '_, Swing>,
    mut figures: Query<'_, '_, &mut Posture, With<Ragdoll>>,
) {
    let is_any_gone = bones_gone.read().count() + swings_gone.read().count() > 0;

    if changed.is_empty() && !is_any_gone {
        return;
    }

    for mut posture in &mut figures {
        posture.bypass_change_detection().forgets_its_widest_limb();
    }
}
