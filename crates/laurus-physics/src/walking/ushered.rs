use std::mem;

use bevy_ecs::component::Component;
use glam::{DVec3, Vec3};
use rapier3d_f64::{
    parry::shape::{FeatureId, TypedShape},
    prelude::{InteractionGroups, QueryPipeline, Ray, RigidBodyHandle},
};

use super::{Gone, KEPT_FROM_WHAT_IS_MET, Nimble, Walk, Walking};
use crate::{form::vector, parts::Walker, physics::Physics, plane::within_the_plane};

const KEPT_FROM_WHAT_ONE_IS_USHERED_TO: f64 = 2e-4;
const FARTHEST_FELT_FOR_WHAT_CLOSES_ONE_IN: f64 = 1000.0;

#[derive(Clone, Copy, Debug, PartialEq, Component)]
pub struct Ushered {
    pub to: DVec3,
    pub through: bool,
    pub leaves_at: Option<Vec3>,
}

#[derive(Clone, Copy, Debug, PartialEq, Component)]
pub struct WentThrough {
    pub stood_free: DVec3,
}

fn is_behind_a_face(queries: &QueryPipeline<'_>, from: DVec3, toward: DVec3) -> bool {
    let ray = Ray::new(vector(from), vector(toward));

    let Some((solid, met)) =
        queries.cast_ray_and_get_normal(&ray, FARTHEST_FELT_FOR_WHAT_CLOSES_ONE_IN, true)
    else {
        return false;
    };

    let shape = queries.colliders.get(solid).map(|solid| solid.shape());

    match (shape.map(|shape| shape.as_typed_shape()), met.feature) {
        (Some(TypedShape::TriMesh(mesh)), FeatureId::Face(face)) => {
            face as usize >= mesh.indices().len()
        }

        _ => false,
    }
}

fn is_under_a_terrain(queries: &QueryPipeline<'_>, from: DVec3) -> bool {
    let ray = Ray::new(vector(from), vector(DVec3::Y));

    queries
        .cast_ray(&ray, FARTHEST_FELT_FOR_WHAT_CLOSES_ONE_IN, true)
        .and_then(|(solid, _)| queries.colliders.get(solid))
        .is_some_and(|solid| matches!(solid.shape().as_typed_shape(), TypedShape::HeightField(_)))
}

impl Walk<'_> {
    fn is_inside_something(&self, middle: DVec3) -> bool {
        self.queries
            .intersect_point(vector(middle))
            .next()
            .is_some()
            || is_under_a_terrain(&self.queries, middle)
            || [DVec3::Y, DVec3::NEG_Y]
                .into_iter()
                .all(|toward| is_behind_a_face(&self.queries, middle, toward))
    }

    fn stands_free(&self, middle: DVec3) -> bool {
        let is_pressed = self
            .around
            .deepest(&self.bar_at(middle))
            .is_some_and(|(_, depth)| depth > KEPT_FROM_WHAT_IS_MET);

        !is_pressed && !self.is_inside_something(middle)
    }
}

impl Walking {
    fn is_ushered(&mut self, ushered: &Ushered, goes: DVec3) {
        *self = Self {
            wanted: ushered.leaves_at.unwrap_or_default(),
            stands: true,
            goes: ushered.leaves_at.map_or(goes, Vec3::as_dvec3),
            nimble: Nimble::default(),
            ..Self::default()
        };
    }
}

impl Physics {
    pub(super) fn meets_nothing_while(&mut self, body: RigidBodyHandle, goes_through: bool) {
        let legs: Vec<_> = self
            .world
            .bodies
            .get(body)
            .map(|body| body.colliders().to_vec())
            .unwrap_or_default();
        let pushes = if goes_through {
            InteractionGroups::none()
        } else {
            InteractionGroups::all()
        };

        for legs in legs {
            if let Some(legs) = self.world.colliders.get_mut(legs)
                && legs.solver_groups() != pushes
            {
                legs.set_solver_groups(pushes);
            }
        }
    }

    fn around_as_tall_as_now(
        &self,
        walker: &Walker,
        body: RigidBodyHandle,
        feet: DVec3,
        goes_by: f64,
    ) -> Walk<'_> {
        let mut walk = self.walk_of(walker, body);

        walk.looks_around(feet, goes_by, None, [0.0; 2]);
        walk.stands_as_tall_as(walker);
        walk
    }

    pub(super) fn where_there_is_room(
        &self,
        walker: &Walker,
        body: RigidBodyHandle,
        stood: DVec3,
        through: &WentThrough,
    ) -> DVec3 {
        let walk = self.around_as_tall_as_now(walker, body, stood, 0.0);
        let to_the_middle = DVec3::Y * walk.half_its_height;

        let freed = walk.freed(stood + to_the_middle);

        if walk.stands_free(freed) {
            freed - to_the_middle
        } else {
            through.stood_free
        }
    }

    pub(super) fn is_free_at(&self, walker: &Walker, body: RigidBodyHandle, feet: DVec3) -> bool {
        let walk = self.around_as_tall_as_now(walker, body, feet, 0.0);

        walk.stands_free(feet + DVec3::Y * walk.half_its_height)
    }

    pub(super) fn gone_where_ushered(
        &self,
        walking: &mut Walking,
        (walker, body): (&Walker, RigidBodyHandle),
        stood: DVec3,
        ushered: &Ushered,
        seconds: f64,
    ) -> Gone {
        let by = if self.plane.is_some() {
            within_the_plane(ushered.to - stood)
        } else {
            ushered.to - stood
        };

        if ushered.through {
            walking.is_ushered(ushered, by / seconds);

            return Gone {
                now: stood + by,
                met: Vec::new(),
                pushes_at: DVec3::ZERO,
            };
        }

        let mut walk = self.around_as_tall_as_now(walker, body, stood, by.length());

        walk.keeps = KEPT_FROM_WHAT_ONE_IS_USHERED_TO;

        let to_the_middle = DVec3::Y * walk.half_its_height;
        let from = walk.freed(stood + to_the_middle);
        let to = stood + by + to_the_middle;

        let (at, _) = walk.slid(from, to - from, true);
        let now = at - to_the_middle;

        walking.is_ushered(ushered, (now - stood) / seconds);

        Gone {
            now,
            met: mem::take(&mut walk.met),
            pushes_at: by / seconds,
        }
    }
}
