use std::{collections::HashSet, iter};

use bevy_ecs::{
    entity::{Entity, EntityHashMap, EntityHashSet},
    hierarchy::{ChildOf, Children},
    system::{EntityCommands, Query, SystemParam},
};
use laurus_scene::{Between, Model, Place, Standing, Terrain, truly_standing};
use rapier3d_f64::prelude::{
    ActiveCollisionTypes, ActiveEvents, Collider, ColliderBuilder, ColliderHandle,
    InteractionGroups, MassProperties, Pose, RigidBody, RigidBodyBuilder, RigidBodyHandle,
    RigidBodyType, SharedShape, Vector,
};

use crate::{
    form::{Cast, Forms, vector},
    parts::{Body, Shape, Solid, Walker},
    physics::{Embodied, InSolids, Moving, Physics, owned_by, pose_of, solid_of},
    walking::Walking,
};

const A_BALL_OF_NOTHING_ELSE: f64 = 0.25;
const KILOGRAMS_OF_NOTHING_ELSE: f64 = 1.0;

#[derive(SystemParam)]
pub struct Whereabouts<'w, 's> {
    pub places: Query<'w, 's, &'static Place>,
    above: Query<'w, 's, &'static ChildOf>,
    below: Query<'w, 's, &'static Children>,
}

impl Whereabouts<'_, '_> {
    fn parent(&self, entity: Entity) -> Option<Entity> {
        self.above.get(entity).ok().map(ChildOf::parent)
    }

    pub fn all_above(&self, entity: Entity) -> impl Iterator<Item = Entity> {
        iter::successors(self.parent(entity), |entity| self.parent(*entity))
    }

    pub fn standing(&self, entity: Entity) -> Standing {
        truly_standing(
            entity,
            |entity| self.places.get(entity).ok().cloned(),
            |entity| self.parent(entity),
        )
    }

    pub fn each_below(&self, top: Entity, mut goes_on_below: impl FnMut(Entity) -> bool) {
        let mut to_see = vec![top];

        while let Some(entity) = to_see.pop() {
            if goes_on_below(entity)
                && let Ok(children) = self.below.get(entity)
            {
                to_see.extend(children.iter());
            }
        }
    }
}

fn kind_of(body: &Body) -> RigidBodyType {
    if body.is_led() {
        RigidBodyType::KinematicPositionBased
    } else {
        RigidBodyType::Dynamic
    }
}

pub fn dressed(body: &mut RigidBody, as_written: &Body) {
    body.set_body_type(kind_of(as_written), true);
    body.set_gravity_scale(f64::from(as_written.gravity), true);
    body.set_linear_damping(f64::from(as_written.drag));
    body.set_angular_damping(f64::from(as_written.spin_drag));
    body.enable_ccd(!as_written.is_led());
}

fn middle_of(walker: &Walker) -> Vector {
    Vector::new(0.0, walker.height(walker.is_low) / 2.0, 0.0)
}

fn capsule_of(walker: &Walker, entity: Entity, meets: InteractionGroups) -> Collider {
    ColliderBuilder::new(walker.capsule())
        .translation(middle_of(walker))
        .user_data(owned_by(entity))
        .collision_groups(meets)
        .friction(0.0)
        .build()
}

#[derive(Clone, Copy)]
pub struct Looks<'a> {
    pub model: Option<&'a Model>,
    pub terrain: Option<&'a Terrain>,
}

impl Looks<'_> {
    pub fn are_of_one_in(self, files: &HashSet<String>) -> bool {
        self.model.is_some_and(|model| files.contains(&model.file))
            || self
                .terrain
                .is_some_and(|terrain| files.contains(&terrain.heights))
    }
}

fn cast_of(
    cast: Cast,
    looks: Looks<'_>,
    forms: &Forms,
    scale: f64,
) -> Option<Vec<(Pose, SharedShape)>> {
    let terrain = looks.terrain.filter(|terrain| !terrain.heights.is_empty());

    if let Some(terrain) = terrain {
        let [across, rises] = [terrain.across, terrain.rises].map(|size| f64::from(size) * scale);

        return forms
            .of(&terrain.heights, Cast::Mesh)
            .map(|form| form.laid_out(across, rises));
    }

    match looks.model.filter(|model| !model.file.is_empty()) {
        Some(model) => forms.of(&model.file, cast).map(|form| form.scaled(scale)),
        None => Some(Vec::new()),
    }
}

fn shapes_of(
    solid: &Solid,
    looks: Looks<'_>,
    forms: &Forms,
    scale: f64,
) -> Option<Vec<(Pose, SharedShape)>> {
    match solid.cast() {
        Some(cast) => cast_of(cast, looks, forms, scale),
        None => plain_shape_of(solid, scale).map(|shape| vec![(Pose::IDENTITY, shape)]),
    }
}

pub fn plain_shape_of(solid: &Solid, scale: f64) -> Option<SharedShape> {
    let [width, height, depth] = solid.size.map(|across| across * scale / 2.0);

    match solid.shape() {
        Shape::Box => Some(SharedShape::cuboid(width, height, depth)),
        Shape::Ball => Some(SharedShape::ball(width)),
        Shape::Cylinder => Some(SharedShape::cylinder(height, width)),

        Shape::Capsule => {
            let round = width.min(height);

            Some(SharedShape::capsule_y(height - round, round))
        }

        Shape::Cast(_) => None,
    }
}

pub fn made_of(solid: &Solid, shape: SharedShape) -> ColliderBuilder {
    let told_of = if solid.lets_through {
        ActiveCollisionTypes::all()
    } else {
        ActiveCollisionTypes::default()
    };

    ColliderBuilder::new(shape)
        .friction(f64::from(solid.friction))
        .restitution(f64::from(solid.bounce))
        .density(f64::from(solid.density))
        .sensor(solid.lets_through)
        .active_collision_types(told_of)
        .active_events(if solid.lets_through {
            ActiveEvents::COLLISION_EVENTS
        } else {
            ActiveEvents::empty()
        })
}

pub struct Sorting<'a, 'w, 's> {
    pub physics: &'a mut Physics,
    pub whereabouts: &'a Whereabouts<'w, 's>,
    pub borne: EntityHashMap<(RigidBodyHandle, bool)>,
    pub to_build: EntityHashSet,
    pub to_weigh: EntityHashSet,
    pub held_up: EntityHashSet,
}

impl Sorting<'_, '_, '_> {
    pub fn made(
        &mut self,
        entity: Entity,
        walks: bool,
        commands: &mut EntityCommands<'_>,
    ) -> RigidBodyHandle {
        let standing = self.whereabouts.standing(entity);
        let place = self
            .whereabouts
            .places
            .get(entity)
            .cloned()
            .unwrap_or_default();
        let pose = if walks {
            Pose::from_translation(vector(standing.at))
        } else {
            pose_of(&standing)
        };

        let body = self.physics.world.insert_body(
            RigidBodyBuilder::kinematic_position_based()
                .pose(pose)
                .user_data(owned_by(entity)),
        );

        commands
            .insert((
                Embodied {
                    body,
                    stood: place.clone(),
                    moved: Moving::default(),
                },
                Between { before: place },
            ))
            .insert_if_new((Moving::default(), Place::default()));

        if walks {
            commands.insert_if_new(Walking::default());
        }

        body
    }

    fn its_own(&self, entity: Entity, body: RigidBodyHandle) -> Vec<ColliderHandle> {
        self.physics.world.bodies[body]
            .colliders()
            .iter()
            .copied()
            .filter(|solid| self.physics.owner_of(*solid) == Some(entity))
            .collect()
    }

    pub fn given_legs(&mut self, entity: Entity, body: RigidBodyHandle, walker: &Walker) {
        for old in self.its_own(entity, body) {
            self.physics.world.remove_collider(old);
        }

        let meets = self.physics.layers.of(&walker.layer, &walker.passes);

        self.physics
            .world
            .insert_collider(capsule_of(walker, entity, meets), Some(body));
    }

    pub fn given_other_legs(&mut self, entity: Entity, body: RigidBodyHandle, walker: &Walker) {
        let meets = self.physics.layers.of(&walker.layer, &walker.passes);

        for legs in self.its_own(entity, body) {
            if let Some(legs) = self.physics.world.colliders.get_mut(legs) {
                legs.set_shape(walker.capsule());
                legs.set_translation_wrt_parent(middle_of(walker));
                legs.set_collision_groups(meets);
            }
        }
    }

    pub fn is_put_where_it_stands(&mut self, entity: Entity, body: RigidBodyHandle) {
        let standing = self.whereabouts.standing(entity);
        let body = &mut self.physics.world.bodies[body];

        if body.is_dynamic() {
            body.set_position(pose_of(&standing), true);
        }
    }

    fn bearer(&self, entity: Entity) -> Option<Entity> {
        iter::successors(Some(entity), |entity| self.whereabouts.parent(*entity))
            .find(|entity| self.borne.contains_key(entity))
    }

    fn pose_within(&self, entity: Entity, bearer: Option<Entity>) -> (Pose, f32) {
        let standing = self.whereabouts.standing(entity);
        let pose = pose_of(&standing);

        let within = match bearer {
            Some(bearer) if bearer == entity => Pose::IDENTITY,
            Some(bearer) => pose_of(&self.whereabouts.standing(bearer)).inv_mul(&pose),
            None => pose,
        };

        (within, standing.scale())
    }

    pub fn rebuild_below(&mut self, top: Entity) {
        let Self {
            whereabouts,
            borne,
            to_build,
            ..
        } = self;

        whereabouts.each_below(top, |entity| {
            let is_its_own = entity != top && borne.contains_key(&entity);

            if !is_its_own {
                to_build.insert(entity);
            }

            !is_its_own
        });
    }

    pub fn placed_anew(&mut self, entity: Entity, held: &InSolids) {
        let bearer = self.bearer(entity);
        let (within, scale) = self.pose_within(entity, bearer);

        if scale != held.scale {
            self.to_build.insert(entity);

            return;
        }

        for (part, solid) in &held.solids {
            let Some(solid) = self.physics.world.colliders.get_mut(*solid) else {
                continue;
            };

            if bearer.is_some() {
                solid.set_position_wrt_parent(within * *part);
            } else {
                solid.set_position(within * *part);
            }
        }
    }

    pub fn built(
        &mut self,
        entity: Entity,
        solid: &Solid,
        is_a_fluid: bool,
        looks: Looks<'_>,
        forms: &Forms,
    ) -> InSolids {
        let bearer = self.bearer(entity);
        let (within, scale) = self.pose_within(entity, bearer);
        let body = bearer.and_then(|bearer| self.borne.get(&bearer).copied());
        let would_tumble = body.is_some_and(|(_, is_loose)| is_loose);

        if would_tumble && solid.shape() == Shape::Cast(Cast::Mesh) {
            tracing::warn!(
                %entity,
                "a loose body cannot be solid as a mesh; it is given no shape, a hull would do"
            );

            return InSolids {
                scale,
                ..InSolids::default()
            };
        }

        self.to_weigh.extend(bearer);

        let Some(shapes) = shapes_of(solid, looks, forms, f64::from(scale)) else {
            self.held_up.extend(bearer);

            return InSolids {
                scale,
                waits_for_its_form: true,
                ..InSolids::default()
            };
        };

        if shapes.is_empty() {
            tracing::warn!(%entity, "nothing to be solid as was found in its model");
        }

        let lets_through = solid.lets_through || is_a_fluid;
        let tells = if body.is_some() || lets_through {
            ActiveEvents::COLLISION_EVENTS
        } else {
            ActiveEvents::empty()
        };
        let meets = self.physics.layers.of(&solid.layer, &solid.passes);
        let told_of = if lets_through {
            ActiveCollisionTypes::all()
        } else {
            ActiveCollisionTypes::default()
        };

        let solids = shapes
            .into_iter()
            .map(|(part, shape)| {
                let built = made_of(solid, shape)
                    .position(within * part)
                    .sensor(lets_through)
                    .active_events(tells)
                    .active_collision_types(told_of)
                    .collision_groups(meets)
                    .user_data(solid_of(entity, solid));

                (
                    part,
                    self.physics
                        .world
                        .insert_collider(built, body.map(|(body, _)| body)),
                )
            })
            .collect();

        InSolids {
            solids,
            scale,
            waits_for_its_form: false,
        }
    }

    pub fn weighed(&mut self, body: RigidBodyHandle, as_written: &Body) {
        let world = &mut self.physics.world;
        let Some(body) = world.bodies.get_mut(body) else {
            return;
        };

        let weighing = |colliders: &[ColliderHandle]| -> f64 {
            colliders
                .iter()
                .filter_map(|solid| world.colliders.get(*solid))
                .filter(|solid| !solid.is_sensor())
                .map(Collider::volume)
                .sum()
        };
        let solids = body.colliders().to_vec();

        let volume = weighing(&solids);

        if volume <= 0.0 {
            let kilograms = as_written
                .kilograms
                .map_or(KILOGRAMS_OF_NOTHING_ELSE, f64::from);
            let density =
                kilograms / (4.0 / 3.0 * std::f64::consts::PI * A_BALL_OF_NOTHING_ELSE.powi(3));

            body.set_additional_mass_properties(
                MassProperties::from_ball(density, A_BALL_OF_NOTHING_ELSE),
                true,
            );
        } else {
            body.set_additional_mass(0.0, true);

            if let Some(kilograms) = as_written.kilograms {
                for solid in solids {
                    if let Some(solid) = world.colliders.get_mut(solid) {
                        solid.set_density(f64::from(kilograms) / volume);
                    }
                }
            }
        }
    }
}
