use std::f64::consts::PI;

use bevy_ecs::entity::Entity;
use glam::DVec3;
use rapier3d_f64::{
    parry::shape::{Cuboid, SupportMap},
    prelude::{Collider, InteractionGroups, Pose, RigidBody},
};

use crate::{
    form::vector,
    physics::{Physics, owner, wide},
    steps::METRES_A_STEP_THAT_ARE_A_LEAP,
    walking::Walking,
};

const MOST_ROUNDS_ALONG_A_THING: f64 = 6.0;
const LONGER_THAN_WIDE_BY: f64 = 0.1;
const LEAST_OF_AN_AXIS_SEEN_FROM_ABOVE: f64 = 0.1;
const DIRECTIONS_FELT_ROUND: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Comes {
    pub body: Entity,
    pub middle: DVec3,
    pub round: f64,
    pub lowest: f64,
    pub highest: f64,
    pub velocity: DVec3,
    pub is_loose: bool,
    meets: InteractionGroups,
}

pub(crate) struct Shadow<'a> {
    shape: &'a dyn SupportMap,
    pose: Pose,
    up: DVec3,
}

#[derive(Clone, Copy)]
pub(crate) struct Span {
    pub along: DVec3,
    least: f64,
    most: f64,
}

impl Span {
    pub fn wide(self) -> f64 {
        self.most - self.least
    }

    pub fn middle(self) -> DVec3 {
        self.along * f64::midpoint(self.least, self.most)
    }
}

impl Shadow<'_> {
    pub fn felt<T>(solid: &Collider, up: DVec3, feels: impl FnOnce(&Shadow<'_>) -> T) -> T {
        let around = solid.shape().compute_local_aabb();
        let boxed = Cuboid::new(around.half_extents());

        feels(&match solid.shape().as_support_map() {
            Some(shape) => Shadow {
                shape,
                pose: *solid.position(),
                up,
            },

            None => Shadow {
                shape: &boxed,
                pose: *solid.position() * Pose::from_translation(around.center()),
                up,
            },
        })
    }

    fn farthest(&self, toward: DVec3) -> f64 {
        wide(self.shape.support_point(&self.pose, vector(toward))).dot(toward)
    }

    fn span(&self, along: DVec3) -> Span {
        Span {
            along,
            least: -self.farthest(-along),
            most: self.farthest(along),
        }
    }

    pub fn across_and_along(&self) -> [Span; 2] {
        let sides = [DVec3::X, DVec3::Y, DVec3::Z]
            .into_iter()
            .map(|axis| wide(self.pose.rotation * vector(axis)).reject_from_normalized(self.up))
            .filter(|side| side.length() > LEAST_OF_AN_AXIS_SEEN_FROM_ABOVE)
            .map(DVec3::normalize)
            .flat_map(|side| [side, self.up.cross(side)]);

        let across = sides
            .map(|side| self.span(side))
            .min_by(|one, other| one.wide().total_cmp(&other.wide()))
            .unwrap_or_else(|| self.span(self.up.any_orthonormal_vector()));

        [across, self.span(self.up.cross(across.along))]
    }

    fn round_about(&self, middle: DVec3) -> f64 {
        let ahead = self.up.any_orthonormal_vector();
        let beside = self.up.cross(ahead);

        (0..DIRECTIONS_FELT_ROUND)
            .map(|part| f64::from(part) / f64::from(DIRECTIONS_FELT_ROUND) * 2.0 * PI)
            .map(|turned| ahead * turned.cos() + beside * turned.sin())
            .map(|toward| self.farthest(toward) - middle.dot(toward))
            .fold(0.0, f64::max)
    }

    fn rounds(&self) -> Vec<(DVec3, f64)> {
        let [across, along] = self.across_and_along();
        let height = self.span(self.up);

        let middle = across.middle() + along.middle() + height.middle();
        let many = (along.wide() / across.wide().max(f64::EPSILON) - LONGER_THAN_WIDE_BY)
            .ceil()
            .clamp(1.0, MOST_ROUNDS_ALONG_A_THING);

        if many <= 1.0 {
            return vec![(middle, self.round_about(middle))];
        }

        let apart = along.wide() / many;
        let round = (across.wide() / 2.0).hypot(apart / 2.0);

        (0..many as u32)
            .map(|nth| f64::from(nth) - (many - 1.0) / 2.0)
            .map(|from_the_middle| (middle + along.along * (from_the_middle * apart), round))
            .collect()
    }
}

impl Physics {
    fn comes(&self, body: &RigidBody, solid: &Collider) -> Vec<Comes> {
        let Some(entity) = owner(body.user_data) else {
            return Vec::new();
        };

        let up = if self.plane.is_some() {
            DVec3::Z
        } else {
            DVec3::Y
        };

        let (height, rounds) = Shadow::felt(solid, up, |shadow| (shadow.span(up), shadow.rounds()));
        let seconds = self.world.integration_parameters.dt;
        let is_set_down = wide(body.linvel()).length() * seconds > METRES_A_STEP_THAT_ARE_A_LEAP;

        rounds
            .into_iter()
            .map(|(middle, round)| Comes {
                body: entity,
                middle,
                round,
                lowest: height.least,
                highest: height.most,
                velocity: if is_set_down {
                    DVec3::ZERO
                } else {
                    wide(body.velocity_at_point(vector(middle)))
                },
                is_loose: body.is_dynamic(),
                meets: solid.collision_groups(),
            })
            .collect()
    }

    pub fn what_comes(&self) -> Vec<Comes> {
        self.what_stirred_lately()
            .flat_map(|body| body.colliders().iter().map(move |solid| (body, *solid)))
            .filter_map(|(body, solid)| Some((body, self.world.colliders.get(solid)?)))
            .filter(|(_, solid)| !solid.is_sensor())
            .flat_map(|(body, solid)| self.comes(body, solid))
            .collect()
    }

    pub fn is_stopped_by(&self, comes: &Comes, passes: &str) -> bool {
        self.layers.past(passes).test(comes.meets)
    }

    pub fn bears(&self, walking: &Walking) -> Option<Entity> {
        let solid = self.world.colliders.get(walking.bearer()?)?;

        owner(self.world.bodies.get(solid.parent()?)?.user_data)
    }
}
