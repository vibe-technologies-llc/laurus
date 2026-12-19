use std::sync::mpsc;

use bevy_ecs::{
    component::Component,
    entity::{Entity, EntityHashSet},
    lifecycle::HookContext,
    resource::Resource,
    world::DeferredWorld,
};
use glam::{DQuat, DVec3, Vec3};
use laurus_scene::{Place, Standing};
use rapier3d_f64::prelude::{
    Collider, ColliderHandle, ColliderSet, CollisionEvent, ContactPair, EventHandler,
    ImpulseJointHandle, PhysicsWorld, Pose, QueryFilter, Ray, RigidBodyBuilder, RigidBodyHandle,
    RigidBodySet, SoftBodySet, SoftBodyTearEvent, Vector,
};

use crate::form::{pose, vector};

#[derive(Clone, Copy, Debug, Default, PartialEq, Component)]
pub struct Moving {
    pub velocity: Vec3,
    pub spin: Vec3,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Resource)]
pub struct Touches {
    pub began: Vec<[Entity; 2]>,
    pub ended: Vec<[Entity; 2]>,
    pub broke: Vec<Entity>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Met {
    pub entity: Entity,
    pub at: DVec3,
    pub facing: Vec3,
    pub distance: f64,
}

#[derive(Default, Resource)]
pub struct Physics {
    pub(crate) world: PhysicsWorld,
    let_go_bodies: Vec<RigidBodyHandle>,
    let_go_solids: Vec<ColliderHandle>,
    ground: Option<RigidBodyHandle>,
}

#[derive(Component)]
#[component(on_discard = a_body_is_let_go)]
pub struct Embodied {
    pub body: RigidBodyHandle,
    pub stood: Place,
    pub moved: Moving,
}

#[derive(Component)]
#[component(on_discard = solids_are_let_go)]
pub struct InSolids {
    pub solids: Vec<(Pose, ColliderHandle)>,
    pub scale: f32,
    pub waits_for_its_form: bool,
}

impl Default for InSolids {
    fn default() -> Self {
        Self {
            solids: Vec::new(),
            scale: 1.0,
            waits_for_its_form: false,
        }
    }
}

pub struct Heard(mpsc::Sender<CollisionEvent>);

fn a_body_is_let_go(mut world: DeferredWorld<'_>, context: HookContext) {
    let body = world
        .get::<Embodied>(context.entity)
        .map(|embodied| embodied.body);

    if let (Some(body), Some(mut physics)) = (body, world.get_resource_mut::<Physics>()) {
        physics.let_go_bodies.push(body);
    }
}

fn solids_are_let_go(mut world: DeferredWorld<'_>, context: HookContext) {
    let solids: Vec<ColliderHandle> = world
        .get::<InSolids>(context.entity)
        .into_iter()
        .flat_map(|held| held.solids.iter().map(|(_, solid)| *solid))
        .collect();

    if let Some(mut physics) = world.get_resource_mut::<Physics>() {
        physics.let_go_solids.extend(solids);
    }
}

pub fn owner(of: u128) -> Option<Entity> {
    u64::try_from(of).ok().and_then(Entity::try_from_bits)
}

pub fn owned_by(entity: Entity) -> u128 {
    u128::from(entity.to_bits())
}

pub fn pose_of(standing: &Standing) -> Pose {
    let turned = standing.turned.as_dmat3() * (1.0 / f64::from(standing.scale()));

    pose(standing.at, DQuat::from_mat3(&turned).normalize())
}

pub fn wide(one: Vector) -> DVec3 {
    DVec3::from_array(one.to_array())
}

pub fn near(one: Vector) -> Vec3 {
    wide(one).as_vec3()
}

impl Touches {
    pub(crate) fn hear(&mut self, physics: &Physics, events: impl Iterator<Item = CollisionEvent>) {
        self.began.clear();
        self.ended.clear();

        for event in events {
            let (one, other) = (event.collider1(), event.collider2());

            if let (Some(one), Some(other)) = (physics.owner_of(one), physics.owner_of(other)) {
                if event.started() {
                    self.began.push([one, other]);
                } else {
                    self.ended.push([one, other]);
                }
            }
        }
    }
}

impl Heard {
    pub fn listening() -> (Self, mpsc::Receiver<CollisionEvent>) {
        let (events, heard) = mpsc::channel();

        (Self(events), heard)
    }
}

impl EventHandler for Heard {
    fn handle_collision_event(
        &self,
        _: &RigidBodySet,
        _: &ColliderSet,
        event: CollisionEvent,
        _: Option<&ContactPair>,
    ) {
        self.0.send(event).ok();
    }

    fn handle_contact_force_event(
        &self,
        _: f64,
        _: &RigidBodySet,
        _: &ColliderSet,
        _: &ContactPair,
        _: f64,
    ) {
    }

    fn handle_soft_body_tear_event(&self, _: &SoftBodySet, _: &SoftBodyTearEvent) {}
}

impl Physics {
    pub fn ray(
        &self,
        from: DVec3,
        toward: Vec3,
        farthest: f64,
        but: Option<Entity>,
    ) -> Option<Met> {
        let toward = toward.as_dvec3().try_normalize()?;
        let is_met =
            |_: ColliderHandle, solid: &Collider| but.is_none() || owner(solid.user_data) != but;
        let filter = QueryFilter::new().exclude_sensors().predicate(&is_met);
        let ray = Ray::new(vector(from), vector(toward));

        let (handle, hit) = self
            .world
            .cast_ray_and_get_normal(&ray, farthest, true, filter)?;

        Some(Met {
            entity: self.owner_of(handle)?,
            at: from + toward * hit.time_of_impact,
            facing: near(hit.normal),
            distance: hit.time_of_impact,
        })
    }

    pub(crate) fn ground(&mut self) -> RigidBodyHandle {
        let Self { world, ground, .. } = self;

        *ground.get_or_insert_with(|| world.insert_body(RigidBodyBuilder::fixed()))
    }

    pub(crate) fn pull_of(&self, joint: ImpulseJointHandle, seconds: f64) -> Option<f64> {
        let joint = self.world.impulse_joints.get(joint)?;
        let turns_a_step = self.world.integration_parameters.num_solver_iterations as f64;

        let along = |axis: usize| {
            joint.impulses[axis] + joint.data.limits[axis].impulse + joint.data.motors[axis].impulse
        };
        let of_a_turn = DVec3::new(along(0), along(1), along(2));

        Some(of_a_turn.length() * turns_a_step / seconds)
    }

    pub(crate) fn owner_of(&self, solid: ColliderHandle) -> Option<Entity> {
        owner(self.world.colliders.get(solid)?.user_data)
    }

    pub(crate) fn lets_go(&mut self) -> EntityHashSet {
        let mut left_without_a_body = EntityHashSet::default();

        for body in self.let_go_bodies.drain(..) {
            let carried = self
                .world
                .bodies
                .get(body)
                .into_iter()
                .flat_map(|body| body.colliders())
                .filter_map(|solid| owner(self.world.colliders.get(*solid)?.user_data));

            left_without_a_body.extend(carried);
            self.world.remove_body_with_colliders(body, true);
        }

        for solid in self.let_go_solids.drain(..) {
            self.world.remove_collider(solid);
        }

        left_without_a_body
    }
}
