use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    mem,
    sync::Arc,
};

use bevy_ecs::{
    change_detection::DetectChanges,
    component::Component,
    entity::Entity,
    hierarchy::ChildOf,
    query::With,
    system::{Query, Res, ResMut},
};
use glam::{DQuat, DVec2, DVec3, Quat, Vec2, Vec3};
use laurus_scene::{Standing, Strewn};
use rapier3d_f64::prelude::{Aabb, ColliderHandle, PhysicsWorld, Pose, RigidBody, SharedShape};

use crate::{
    form::{Forms, pose},
    hanging::{Hanging, Whereabouts},
    parts::{Solid, Walker},
    physics::{Embodied, Physics, pose_of, solid_of, wide},
    sorting::{made_of, plain_shape_of},
};

const METRES_OF_A_CELL: f64 = 8.0;
const FELT_AHEAD: f64 = 1.0;
const STEPS_FELT_AHEAD: f64 = 2.0;
const STEPS_KEPT_WHILE_NOTHING_IS_NEAR: u32 = 120;
const WIDEST_THAT_FEELS: f64 = 1000.0;

type Cell = [i32; 2];
type Growing<'a> = (Entity, &'a Thicket, &'a Strewn, &'a Solid, &'a ChildOf);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stem {
    pub at: Vec3,
    pub turned: Quat,
    pub size: f32,
}

pub trait Grows: Send + Sync {
    fn largest(&self) -> f32;

    fn grown_between(&self, least: Vec2, most: Vec2) -> Vec<Stem>;
}

#[derive(Clone, Component)]
pub struct Thicket(pub Arc<dyn Grows>);

struct Stood {
    solids: Vec<ColliderHandle>,
    steps_unneeded: u32,
}

struct Felt {
    grows: Arc<dyn Grows>,
    solid: Solid,
    model: String,
    standing: Standing,
    reach: f64,
    cells: BTreeMap<Cell, Stood>,
}

#[derive(Default)]
pub struct Thickets(BTreeMap<Entity, Felt>);

struct Near {
    middle: DVec3,
    reach: f64,
}

impl Thickets {
    pub(crate) fn holds(&self, entity: Entity) -> bool {
        self.0.contains_key(&entity)
    }
}

impl Thicket {
    pub fn is_of(&self, grows: &Arc<dyn Grows>) -> bool {
        Arc::ptr_eq(&self.0, grows)
    }
}

fn shapes_of(solid: &Solid, model: &str, forms: &Forms, scale: f64) -> Vec<(Pose, SharedShape)> {
    match solid.cast() {
        Some(cast) => forms
            .of(model, cast)
            .map(|form| form.scaled(scale))
            .unwrap_or_default(),

        None => plain_shape_of(solid, scale)
            .map(|shape| (Pose::IDENTITY, shape))
            .into_iter()
            .collect(),
    }
}

fn farthest_from_its_foot(shapes: &[(Pose, SharedShape)]) -> f64 {
    shapes
        .iter()
        .map(|(pose, shape)| {
            let around = shape.compute_aabb(pose);

            wide(around.mins)
                .abs()
                .max(wide(around.maxs).abs())
                .length()
        })
        .fold(0.0, f64::max)
}

impl Near {
    fn to(world: &PhysicsWorld, body: &RigidBody, seconds: f64) -> Option<Self> {
        let around: Aabb = body
            .colliders()
            .iter()
            .filter_map(|solid| world.colliders.get(*solid))
            .map(|solid| {
                let within = solid
                    .position_wrt_parent()
                    .copied()
                    .unwrap_or(Pose::IDENTITY);

                solid.shape().compute_aabb(&(*body.position() * within))
            })
            .reduce(|one, other| Aabb::new(one.mins.min(other.mins), one.maxs.max(other.maxs)))?;
        let [least, most] = [around.mins, around.maxs].map(wide);

        let near = Self {
            middle: (least + most) * 0.5,
            reach: (most - least).length() * 0.5
                + FELT_AHEAD
                + wide(body.linvel()).length() * seconds * STEPS_FELT_AHEAD,
        };

        (near.middle.is_finite() && near.reach < WIDEST_THAT_FEELS).then_some(near)
    }
}

impl Felt {
    fn is_still_what_grows(
        &self,
        Thicket(grows): &Thicket,
        strewn: &Strewn,
        solid: &Solid,
        standing: &Standing,
    ) -> bool {
        Arc::ptr_eq(&self.grows, grows)
            && self.model == strewn.model
            && self.solid == *solid
            && self.standing == *standing
    }

    fn of(
        Thicket(grows): &Thicket,
        strewn: &Strewn,
        solid: &Solid,
        standing: Standing,
        forms: &Forms,
    ) -> Self {
        Self {
            grows: Arc::clone(grows),
            solid: solid.clone(),
            model: strewn.model.clone(),
            standing,
            reach: farthest_from_its_foot(&shapes_of(solid, &strewn.model, forms, 1.0))
                * f64::from(grows.largest()),
            cells: BTreeMap::new(),
        }
    }

    fn cells_about(&self, near: &Near) -> impl Iterator<Item = Cell> + use<> {
        let scale = f64::from(self.standing.scale()).max(f64::MIN_POSITIVE);
        let within = self.standing.turned.transpose().as_dmat3() * (near.middle - self.standing.at)
            / (scale * scale);
        let reach = near.reach / scale + self.reach;

        let cells = move |at: f64| {
            ((at - reach) / METRES_OF_A_CELL).floor() as i32
                ..=((at + reach) / METRES_OF_A_CELL).floor() as i32
        };

        cells(within.z).flat_map(move |z| cells(within.x).map(move |x| [x, z]))
    }

    fn stood_in(
        &self,
        cell: Cell,
        entity: Entity,
        physics: &mut Physics,
        forms: &Forms,
    ) -> Vec<ColliderHandle> {
        let least = DVec2::from(cell.map(f64::from)) * METRES_OF_A_CELL;
        let most = least + METRES_OF_A_CELL;

        let turned = pose_of(&self.standing);
        let scale = f64::from(self.standing.scale());
        let meets = physics.layers.of(&self.solid.layer, &self.solid.passes);

        self.grows
            .grown_between(least.as_vec2(), most.as_vec2())
            .into_iter()
            .flat_map(|stem| {
                let stands = turned
                    * pose(
                        stem.at.as_dvec3() * scale,
                        DQuat::from_array(stem.turned.to_array().map(f64::from)).normalize(),
                    );

                shapes_of(
                    &self.solid,
                    &self.model,
                    forms,
                    scale * f64::from(stem.size),
                )
                .into_iter()
                .map(move |(part, shape)| (stands * part, shape))
            })
            .map(|(stands, shape)| {
                physics.world.insert_collider(
                    made_of(&self.solid, shape)
                        .position(stands)
                        .collision_groups(meets)
                        .user_data(solid_of(entity, &self.solid)),
                    None,
                )
            })
            .collect()
    }

    fn goes(self, world: &mut PhysicsWorld) {
        for stood in self.cells.into_values() {
            stood.goes(world);
        }
    }
}

impl Stood {
    fn goes(self, world: &mut PhysicsWorld) {
        for solid in self.solids {
            world.remove_collider(solid);
        }
    }
}

pub fn thickets_stand(
    mut physics: ResMut<'_, Physics>,
    forms: Res<'_, Forms>,
    whereabouts: Whereabouts<'_, '_>,
    growing: Query<'_, '_, Growing<'_>>,
    walkers: Query<'_, '_, &Embodied, With<Walker>>,
) {
    if growing.is_empty() && physics.thickets.0.is_empty() {
        return;
    }

    let physics = &mut *physics;
    let seconds = physics.world.integration_parameters.dt;
    let mut thickets = mem::take(&mut physics.thickets.0);
    let mut stand = BTreeMap::new();

    let walk = walkers
        .iter()
        .filter_map(|embodied| physics.world.bodies.get(embodied.body));
    let near: Vec<Near> = physics
        .world
        .bodies
        .iter()
        .map(|(_, body)| body)
        .filter(|body| body.is_dynamic())
        .chain(walk)
        .filter_map(|body| Near::to(&physics.world, body, seconds))
        .collect();

    for (entity, thicket, strewn, solid, hangs_from) in &growing {
        let standing = whereabouts.standing(hangs_from.parent());
        let is_cast_anew = forms.is_changed() && solid.cast().is_some();

        let before = thickets.remove(&entity).and_then(|felt| {
            let goes_on =
                !is_cast_anew && felt.is_still_what_grows(thicket, strewn, solid, &standing);

            if goes_on {
                return Some(felt);
            }

            felt.goes(&mut physics.world);

            None
        });
        let mut felt = before.unwrap_or_else(|| Felt::of(thicket, strewn, solid, standing, &forms));

        let needed: BTreeSet<Cell> = near
            .iter()
            .flat_map(|near| felt.cells_about(near))
            .collect();

        for stood in felt.cells.values_mut() {
            stood.steps_unneeded += 1;
        }

        for cell in needed {
            let solids = match felt.cells.entry(cell) {
                Entry::Occupied(mut stood) => {
                    stood.get_mut().steps_unneeded = 0;

                    continue;
                }

                Entry::Vacant(_) => felt.stood_in(cell, entity, physics, &forms),
            };

            felt.cells.insert(
                cell,
                Stood {
                    solids,
                    steps_unneeded: 0,
                },
            );
        }

        let unneeded = felt.cells.extract_if(.., |_, stood| {
            stood.steps_unneeded > STEPS_KEPT_WHILE_NOTHING_IS_NEAR
        });

        for (_, stood) in unneeded {
            stood.goes(&mut physics.world);
        }

        stand.insert(entity, felt);
    }

    for gone in thickets.into_values() {
        gone.goes(&mut physics.world);
    }

    physics.thickets.0 = stand;
}
