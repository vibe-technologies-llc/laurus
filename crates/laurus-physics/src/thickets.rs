mod asked;
mod upwind;

use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    mem, slice,
    sync::Arc,
};

pub(crate) use asked::Line;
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
use rapier3d_f64::{
    parry::bounding_volume::BoundingVolume,
    prelude::{
        Aabb, ColliderHandle, InteractionGroups, PhysicsWorld, Pose, RigidBody, SharedShape,
    },
};
pub(crate) use upwind::Screens;
pub use upwind::{Stature, Windbreak};

use crate::{
    form::{Cast, Form, Forms, pose, vector},
    hanging::{Hanging, Whereabouts},
    parts::{Solid, Walker},
    physics::{Embodied, IS_STREWN, Physics, pose_of, solid_of, stuff_of, wide},
    sorting::{made_of, plain_shape_of},
    sounds::Sounds,
    still,
};

const METRES_OF_A_CELL: f64 = 8.0;
const FELT_AHEAD: f64 = 1.0;
const STEPS_FELT_AHEAD: f64 = 2.0;
const STEPS_KEPT_WHILE_NOTHING_IS_NEAR: u32 = 120;
const WIDEST_THAT_FEELS: f64 = 1000.0;

type Cell = [i32; 2];
type Growing<'a> = (
    Entity,
    &'a Thicket,
    Option<&'a Strewn>,
    &'a Solid,
    Option<&'a ChildOf>,
);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stem {
    pub at: Vec3,
    pub turned: Quat,
    pub size: f32,
    pub model: usize,
}

pub trait Grows: Send + Sync {
    fn largest(&self) -> f32;

    fn around(&self) -> [Vec3; 2];

    fn grown_between(&self, least: Vec2, most: Vec2) -> Vec<Stem>;

    fn models(&self) -> &[String] {
        &[]
    }
}

#[derive(Clone, Component)]
pub struct Thicket(pub Arc<dyn Grows>);

struct Stood {
    solids: Vec<ColliderHandle>,
    steps_unneeded: u32,
}

#[derive(Clone)]
struct Growth {
    grows: Arc<dyn Grows>,
    solid: Solid,
    cast: Option<Cast>,
    forms: Vec<Option<Form>>,
    standing: Standing,
}

struct Felt {
    growth: Growth,
    models: Vec<String>,
    meets: InteractionGroups,
    number: u64,
    reach: f64,
    cells: BTreeMap<Cell, Stood>,
}

#[derive(Clone)]
pub struct Grove {
    growth: Growth,
    reach: f64,
    between: [DVec3; 2],
}

#[derive(Default)]
pub struct Thickets {
    felt: BTreeMap<Entity, Felt>,
    made: u64,
}

struct Near {
    middle: DVec3,
    reach: f64,
}

impl Thickets {
    fn met(&self, past: InteractionGroups) -> impl Iterator<Item = &Felt> {
        self.felt.values().filter(move |felt| felt.is_met(past))
    }

    pub(crate) fn numbers_met(&self, past: InteractionGroups) -> impl Iterator<Item = u64> {
        self.met(past).map(|felt| felt.number)
    }

    pub(crate) fn groves_between(
        &self,
        least: DVec3,
        most: DVec3,
        past: InteractionGroups,
    ) -> Vec<Grove> {
        self.met(past)
            .map(|felt| Grove {
                growth: felt.growth.clone(),
                reach: felt.reach,
                between: [least, most],
            })
            .collect()
    }
}

impl Thicket {
    pub fn is_of(&self, grows: &Arc<dyn Grows>) -> bool {
        Arc::ptr_eq(&self.0, grows)
    }
}

fn models_of<'a>(grows: &'a dyn Grows, strewn: Option<&'a Strewn>) -> &'a [String] {
    strewn.map_or_else(|| grows.models(), |strewn| slice::from_ref(&strewn.model))
}

fn cast_of(solid: &Solid, strewn: Option<&Strewn>) -> Option<Cast> {
    match strewn {
        Some(_) => solid.cast(),
        None => Some(solid.cast_along()),
    }
}

fn shapes_of(
    (solid, cast): (&Solid, Option<Cast>),
    form: Option<&Form>,
    scale: f64,
) -> Vec<(Pose, SharedShape)> {
    match cast {
        Some(_) => form.map(|form| form.scaled(scale)).unwrap_or_default(),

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

impl Growth {
    fn solids_between(
        &self,
        least: DVec2,
        most: DVec2,
    ) -> impl Iterator<Item = (Pose, SharedShape)> {
        self.grows
            .grown_between(least.as_vec2(), most.as_vec2())
            .into_iter()
            .flat_map(|stem| self.stood(&stem))
    }

    fn stood(&self, stem: &Stem) -> Vec<(Pose, SharedShape)> {
        let scale = f64::from(self.standing.scale());
        let stands = pose_of(&self.standing)
            * pose(
                stem.at.as_dvec3() * scale,
                DQuat::from_array(stem.turned.to_array().map(f64::from)).normalize(),
            );

        let form = self.forms.get(stem.model).and_then(Option::as_ref);

        shapes_of((&self.solid, self.cast), form, scale * f64::from(stem.size))
            .into_iter()
            .map(|(part, shape)| (stands * part, shape))
            .collect()
    }
}

impl Grove {
    pub fn felt(&self) -> Vec<still::Felt> {
        let [least, most] = self.between;
        let standing = &self.growth.standing;
        let scale = f64::from(standing.scale()).max(f64::MIN_POSITIVE);

        let from_the_world = standing.turned.transpose().as_dmat3() * (1.0 / (scale * scale));

        let corners = [
            [least.x, least.z],
            [least.x, most.z],
            [most.x, least.z],
            [most.x, most.z],
        ]
        .map(|[x, z]| from_the_world * (DVec3::new(x, standing.at.y, z) - standing.at))
        .map(|corner| DVec2::new(corner.x, corner.z));
        let [first, last] = [
            corners.into_iter().fold(DVec2::INFINITY, DVec2::min) - self.reach,
            corners.into_iter().fold(DVec2::NEG_INFINITY, DVec2::max) + self.reach,
        ];
        let region = Aabb::new(vector(least), vector(most));

        self.growth
            .solids_between(first, last)
            .filter(|(stands, shape)| shape.compute_aabb(stands).intersects(&region))
            .filter_map(|(stands, shape)| {
                still::felt(&*shape.0, stands, region, self.growth.solid.is_climbed)
            })
            .collect()
    }
}

impl Felt {
    fn is_met(&self, past: InteractionGroups) -> bool {
        !self.growth.solid.lets_through && self.meets.test(past)
    }

    fn made_of(&self, entity: Entity) -> Option<Sounds> {
        stuff_of(solid_of(entity, &self.growth.solid))
    }

    fn is_still_what_grows(
        &self,
        Thicket(grows): &Thicket,
        strewn: Option<&Strewn>,
        solid: &Solid,
        standing: &Standing,
    ) -> bool {
        Arc::ptr_eq(&self.growth.grows, grows)
            && self.models == models_of(&**grows, strewn)
            && self.growth.solid == *solid
            && self.growth.standing == *standing
    }

    fn of(
        Thicket(grows): &Thicket,
        strewn: Option<&Strewn>,
        solid: &Solid,
        standing: Standing,
        forms: &Forms,
        meets: InteractionGroups,
        number: u64,
    ) -> Self {
        let cast = cast_of(solid, strewn);
        let models = models_of(&**grows, strewn).to_vec();
        let forms: Vec<Option<Form>> = models
            .iter()
            .map(|model| cast.and_then(|cast| forms.of(model, cast)).cloned())
            .collect();

        let reach = forms
            .iter()
            .map(|form| farthest_from_its_foot(&shapes_of((solid, cast), form.as_ref(), 1.0)))
            .fold(0.0, f64::max);

        Self {
            models,
            meets,
            number,
            reach: reach * f64::from(grows.largest()),
            cells: BTreeMap::new(),
            growth: Growth {
                grows: Arc::clone(grows),
                solid: solid.clone(),
                cast,
                forms,
                standing,
            },
        }
    }

    fn cells_about(&self, near: &Near) -> impl Iterator<Item = Cell> + use<> {
        let standing = &self.growth.standing;
        let scale = f64::from(standing.scale()).max(f64::MIN_POSITIVE);

        let within =
            standing.turned.transpose().as_dmat3() * (near.middle - standing.at) / (scale * scale);
        let reach = near.reach / scale + self.reach;

        let cells = move |at: f64| {
            ((at - reach) / METRES_OF_A_CELL).floor() as i32
                ..=((at + reach) / METRES_OF_A_CELL).floor() as i32
        };

        cells(within.z).flat_map(move |z| cells(within.x).map(move |x| [x, z]))
    }

    fn stood_in(&self, cell: Cell, entity: Entity, physics: &mut Physics) -> Vec<ColliderHandle> {
        let least = DVec2::from(cell.map(f64::from)) * METRES_OF_A_CELL;
        let solid = &self.growth.solid;

        self.growth
            .solids_between(least, least + METRES_OF_A_CELL)
            .map(|(stands, shape)| {
                physics.world.insert_collider(
                    made_of(solid, shape)
                        .position(stands)
                        .collision_groups(self.meets)
                        .user_data(solid_of(entity, solid) | IS_STREWN),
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
    if growing.is_empty() && physics.thickets.felt.is_empty() {
        return;
    }

    let physics = &mut *physics;
    let seconds = physics.world.integration_parameters.dt;
    let mut thickets = mem::take(&mut physics.thickets.felt);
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
        let own = whereabouts.standing(entity);
        let standing = match (strewn, hangs_from) {
            (None, _) => own,

            (Some(strewn), hangs_from) => match (strewn.box_about(&own), hangs_from) {
                (Some((bottom, _)), _) => bottom,
                (None, Some(hangs_from)) => whereabouts.standing(hangs_from.parent()),
                (None, None) => continue,
            },
        };
        let is_cast_anew = forms.is_changed() && cast_of(solid, strewn).is_some();

        let before = thickets.remove(&entity).and_then(|felt| {
            let goes_on =
                !is_cast_anew && felt.is_still_what_grows(thicket, strewn, solid, &standing);

            if goes_on {
                return Some(felt);
            }

            felt.goes(&mut physics.world);

            None
        });
        let mut felt = before.unwrap_or_else(|| {
            let meets = physics.layers.of(&solid.layer, &solid.passes);

            physics.thickets.made += 1;

            Felt::of(
                thicket,
                strewn,
                solid,
                standing,
                &forms,
                meets,
                physics.thickets.made,
            )
        });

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

                Entry::Vacant(_) => felt.stood_in(cell, entity, physics),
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

    physics.thickets.felt = stand;
}
