use std::collections::VecDeque;

use bevy_ecs::{
    entity::Entity,
    query::With,
    resource::Resource,
    system::{Query, Res, ResMut},
};
use glam::{DMat3, DVec3, Vec2};
use laurus_core::sea::smoothly;
use laurus_scene::Clock;
use rapier3d_f64::prelude::{Collider, QueryFilter, RigidBody};

use crate::{
    basins::Basins,
    boats::Screw,
    fluids::{Flow, Fluid},
    hanging::{Hanging, Whereabouts},
    parts::Walker,
    physics::{InSolids, Physics, is_a_piece, owner, turn_of, volume_of, wide},
    rivers::Rivers,
    swells::Seas,
    vehicles::Rolling,
    wakes::Wakes,
    walking::Walking,
};

const STEPS_BETWEEN_TWO_KEPT: u64 = 6;
const MOST_KEPT: usize = 60;
const STEPS_UNTIL_IT_LIES_STILL: u64 = 720;
const SHARE_A_SHAPE_FILLS: f64 = 0.64;
const DEEPEST_FOR_ITS_WIDTH: f64 = 0.6;
const LEAST_HALF: f64 = 0.01;
const MOVES_FROM: f64 = 0.04;
const SPLASHES_FROM: f64 = 1.2;
const SPLASHES_WHOLLY_FROM: f64 = 6.0;
const SPLASHES_FALLING_FROM: f64 = 1.5;
const SPLASHES_FALLING_WHOLLY_FROM: f64 = 6.0;
const LEAST_DRAUGHT_THAT_SHOWS: f64 = 1e-4;
const LEAST_CHURN_THAT_SHOWS: f64 = 1e-2;
const SPREADS_THE_WASH: f64 = 1.3;
const SPINS_THAT_FOAM: f64 = 15.0;
const SPINS_THAT_FOAM_WHOLLY: f64 = 150.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stir {
    pub whose: u64,
    pub at: DVec3,
    pub right: Vec2,
    pub half: Vec2,
    pub carried: Vec2,
    pub draught: f32,
    pub churn: f32,
    pub is_round: bool,
    pub is_a_piece: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stirred {
    pub step: u64,
    pub stirs: Vec<Stir>,
}

#[derive(Debug, Default, Resource)]
pub struct Stirs {
    past: VecDeque<Stirred>,
    moved_last: Option<u64>,
    wakes: Wakes,
}

impl Stirs {
    pub fn past(&self) -> impl Iterator<Item = &Stirred> {
        self.past.iter()
    }

    pub(crate) const fn wakes(&self) -> &Wakes {
        &self.wakes
    }

    pub fn lies_still(&self) -> bool {
        match (self.past.back(), self.moved_last) {
            (Some(latest), Some(moved)) => {
                latest.step.saturating_sub(moved) > STEPS_UNTIL_IT_LIES_STILL
            }

            _ => true,
        }
    }

    fn hears(&mut self, stirred: Stirred, moves: bool) {
        if self
            .past
            .back()
            .is_some_and(|last| last.step >= stirred.step)
        {
            self.past.clear();
            self.moved_last = None;
        }

        if moves {
            self.moved_last = Some(stirred.step);
        }

        let count = self.past.len();
        let is_between = count >= 2
            && !self.past[count - 1]
                .step
                .is_multiple_of(STEPS_BETWEEN_TWO_KEPT);

        if is_between {
            self.past.pop_back();
        }

        self.past.push_back(stirred);

        if self.past.len() > MOST_KEPT {
            self.past.pop_front();
        }
    }
}

type Filled<'a> = (Entity, &'a Fluid, &'a InSolids);

fn stirred_by(
    flow: &Flow<'_>,
    solid: &Collider,
    body: &RigidBody,
    walking: Option<&Walking>,
) -> Option<(Stir, bool)> {
    let around = solid.compute_aabb();
    let [least, most] = [around.mins, around.maxs].map(wide);

    let middle = (least + most) * 0.5;
    let high = most.y - least.y;
    let water = flow.over(middle)?;

    let sunk = (water.top - least.y).clamp(0.0, high);

    if sunk <= 0.0 || high <= 0.0 {
        return None;
    }

    let itself = solid.shape().compute_local_aabb();
    let half = wide(itself.half_extents());
    let turned = DMat3::from_quat(turn_of(*solid.position()));
    let flat = |axis: DVec3| axis.with_y(0.0);

    let ahead = [turned.z_axis, turned.x_axis, turned.y_axis]
        .map(flat)
        .into_iter()
        .max_by(|one, other| one.length_squared().total_cmp(&other.length_squared()))?
        .normalize_or(DVec3::Z);
    let right = DVec3::new(ahead.z, 0.0, -ahead.x);
    let reaches = |way: DVec3| {
        [turned.x_axis, turned.y_axis, turned.z_axis]
            .into_iter()
            .zip(half.to_array())
            .map(|(axis, half)| axis.dot(way).abs() * half)
            .sum::<f64>()
    };

    let [wide_by, long_by] = [right, ahead].map(reaches);

    if wide_by.min(long_by) < LEAST_HALF {
        return None;
    }

    let is_round = walking.is_some();
    let displaced = volume_of(solid) * sunk / high;
    let under = (water.top - most.y).max(0.0);

    let draught = (displaced / (4.0 * wide_by * long_by * SHARE_A_SHAPE_FILLS))
        .min(DEEPEST_FOR_ITS_WIDTH * wide_by.min(long_by))
        * (-under / wide_by.min(long_by)).exp();

    let goes = walking.map_or_else(|| wide(body.linvel()), Walking::goes) - water.velocity;
    let across = flat(goes).length();

    let churn = smoothly(SPLASHES_FROM, SPLASHES_WHOLLY_FROM, across).max(smoothly(
        SPLASHES_FALLING_FROM,
        SPLASHES_FALLING_WHOLLY_FROM,
        goes.y.abs(),
    )) * (-under).exp();

    if draught < LEAST_DRAUGHT_THAT_SHOWS && churn < LEAST_CHURN_THAT_SHOWS {
        return None;
    }

    Some((
        Stir {
            whose: solid.user_data as u64,
            at: middle.with_y(water.top),
            right: Vec2::new(right.x as f32, right.z as f32),
            half: Vec2::new(wide_by as f32, long_by as f32),
            carried: flow.runs_at(&water),
            draught: draught as f32,
            churn: churn as f32,
            is_round,
            is_a_piece: is_a_piece(solid.user_data),
        },
        goes.length() > MOVES_FROM,
    ))
}

fn runs_nearest(stirs: &[Stir], at: DVec3) -> Vec2 {
    stirs
        .iter()
        .min_by(|one, other| {
            let [one, other] = [one, other].map(|stir| stir.at.distance_squared(at));

            one.total_cmp(&other)
        })
        .map_or(Vec2::ZERO, |stir| stir.carried)
}

fn washed_by(
    entity: Entity,
    screw: &Screw,
    rolling: &Rolling,
    (at, carried): (DVec3, Vec2),
) -> Option<Stir> {
    let churn = smoothly(SPINS_THAT_FOAM, SPINS_THAT_FOAM_WHOLLY, rolling.spins.abs());

    (rolling.touches && churn > 0.0).then(|| Stir {
        whose: entity.to_bits(),
        at,
        right: Vec2::X,
        half: Vec2::splat((f64::from(screw.across) * SPREADS_THE_WASH) as f32),
        carried,
        draught: 0.0,
        churn: churn as f32,
        is_round: true,
        is_a_piece: false,
    })
}

pub fn waters_are_stirred(
    mut stirs: ResMut<'_, Stirs>,
    physics: Res<'_, Physics>,
    clock: Res<'_, Clock>,
    whereabouts: Whereabouts<'_, '_>,
    (seas, rivers, basins, fluids): (
        Seas<'_, '_>,
        Res<'_, Rivers>,
        Res<'_, Basins>,
        Query<'_, '_, Filled<'_>>,
    ),
    walkers: Query<'_, '_, &Walking, With<Walker>>,
    screws: Query<'_, '_, (Entity, &Screw, &Rolling)>,
) {
    let sea = seas.now();

    let mut stirred = Stirred {
        step: clock.steps,
        stirs: Vec::new(),
    };
    let mut moves = false;

    let flows: Vec<Flow<'_>> = fluids
        .iter()
        .filter(|(entity, ..)| seas.is_in_a_water(&whereabouts, *entity))
        .flat_map(|(entity, fluid, held)| {
            let sheet = seas.over(&sea, &whereabouts, entity);
            let standing = whereabouts.standing(entity);

            physics.flows_of(entity, fluid, held, &standing, 0.0, sheet)
        })
        .chain(rivers.flows(wide(physics.world.gravity), 0.0))
        .chain(basins.flows(wide(physics.world.gravity), 0.0, &sea))
        .collect();

    for flow in &flows {
        let found = physics.world.intersect_aabb_conservative(
            flow.reaches_with_its_crests(),
            QueryFilter::exclude_fixed().exclude_sensors(),
        );
        let mut over_one_ground = None;

        for (_, solid) in found {
            let Some(body) = solid
                .parent()
                .and_then(|body| physics.world.bodies.get(body))
            else {
                continue;
            };
            let walking = owner(body.user_data).and_then(|entity| walkers.get(entity).ok());

            let Some((stir, is_moving)) = stirred_by(flow, solid, body, walking) else {
                continue;
            };
            let over_one_ground =
                over_one_ground.get_or_insert_with(|| flow.all_over_its_ground(&flows));

            if !flow.is_under_another(over_one_ground, stir.at) {
                stirred.stirs.push(stir);
                moves |= is_moving;
            }
        }
    }

    if !stirred.stirs.is_empty() {
        let washed: Vec<Stir> = screws
            .iter()
            .filter_map(|(entity, screw, rolling)| {
                let at = whereabouts.standing(entity).at;

                washed_by(
                    entity,
                    screw,
                    rolling,
                    (at, runs_nearest(&stirred.stirs, at)),
                )
            })
            .collect();

        stirred.stirs.extend(washed);
    }

    let foam = basins.foam(wide(physics.world.gravity).length());

    moves |= !foam.is_empty();
    stirred.stirs.extend(foam);
    stirs.wakes.hear(&stirred, clock.passed.as_secs_f64());
    stirs.hears(stirred, moves);
}
