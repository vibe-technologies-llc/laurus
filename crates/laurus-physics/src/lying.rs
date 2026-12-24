use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

use glam::DVec3;
use rapier3d_f64::{
    parry::bounding_volume::{Aabb, BoundingVolume},
    prelude::{Collider, ColliderHandle, Pose, RigidBody, RigidBodyHandle},
};

use crate::{
    form::vector,
    physics::{Past, Physics, wide},
    still::Stood,
};

const LIGHTEST_GONE_AROUND: f64 = 20.0;
const STEPS_UNTIL_IT_LIES: u32 = 30;
const METRES_IT_MAY_STIR: f64 = 0.05;
const RADIANS_IT_MAY_STIR: f64 = 0.1;
const CREEPS_BELOW: f64 = 0.1;

#[derive(Clone, Copy, Debug)]
struct Lies {
    pose: Pose,
    around: Aabb,
    steps: u32,
}

#[derive(Debug, Default)]
pub(crate) struct Lying {
    bodies: BTreeMap<(u32, u32), Lies>,
}

impl Lies {
    fn at(body: &RigidBody, around: Aabb, steps: u32) -> Self {
        Self {
            pose: *body.position(),
            around,
            steps,
        }
    }

    fn is_where(&self, pose: &Pose) -> bool {
        let turned = self.pose.rotation.angle_between(pose.rotation);

        (self.pose.translation - pose.translation).length() <= METRES_IT_MAY_STIR
            && turned <= RADIANS_IT_MAY_STIR
    }

    const fn is_at_rest(&self) -> bool {
        self.steps >= STEPS_UNTIL_IT_LIES
    }
}

fn moves(body: &RigidBody) -> bool {
    wide(body.linvel()).length() + wide(body.angvel()).length() > CREEPS_BELOW
}

impl Physics {
    fn is_gone_around(&self, handle: RigidBodyHandle, body: &RigidBody) -> bool {
        body.is_dynamic()
            && body.is_enabled()
            && body.mass() >= LIGHTEST_GONE_AROUND
            && self
                .world
                .impulse_joints
                .attached_joints(handle)
                .next()
                .is_none()
    }

    pub(crate) fn solids_around(&self, body: &RigidBody) -> Option<Aabb> {
        body.colliders()
            .iter()
            .filter_map(|solid| self.world.colliders.get(*solid))
            .filter(|solid| !solid.is_sensor())
            .map(Collider::compute_aabb)
            .reduce(|one, other| one.merged(&other))
    }

    pub fn notes_what_lies(&mut self) {
        let mut lying = BTreeMap::new();

        for (handle, body) in self.world.bodies.iter() {
            if !self.is_gone_around(handle, body) {
                continue;
            }

            let key = handle.into_raw_parts();
            let lies = match self.lying.bodies.get(&key) {
                Some(lay) if lay.is_where(body.position()) => Some(Lies {
                    steps: lay.steps.saturating_add(1),
                    ..*lay
                }),

                known => {
                    let lay = known.is_none_or(Lies::is_at_rest);
                    let steps = if lay && !moves(body) {
                        STEPS_UNTIL_IT_LIES
                    } else {
                        0
                    };

                    self.solids_around(body)
                        .map(|around| Lies::at(body, around, steps))
                }
            };

            if let Some(lies) = lies {
                lying.insert(key, lies);
            }
        }

        self.lying.bodies = lying;
    }

    pub fn forgets_what_lies(&mut self) {
        self.lying.bodies.clear();
    }

    fn lying_within(
        &self,
        region: Aabb,
        past: Past<'_>,
    ) -> impl Iterator<Item = (ColliderHandle, Pose, &Collider)> {
        let groups = self.layers.past(past.layers);

        self.lying
            .bodies
            .iter()
            .filter(move |(_, lies)| lies.is_at_rest() && lies.around.intersects(&region))
            .filter_map(|((index, generation), lies)| {
                let handle = RigidBodyHandle::from_raw_parts(*index, *generation);

                Some((lies.pose, self.world.bodies.get(handle)?))
            })
            .flat_map(|(pose, body)| body.colliders().iter().map(move |solid| (pose, *solid)))
            .filter_map(move |(pose, handle)| {
                let solid = self.world.colliders.get(handle)?;
                let within = solid.position_wrt_parent().copied().unwrap_or_default();
                let is_met = !solid.is_sensor() && groups.test(solid.collision_groups());

                is_met.then_some((handle, pose * within, solid))
            })
    }

    pub fn lying_as_it_did(&self, least: DVec3, most: DVec3, past: Past<'_>) -> u64 {
        let mut hasher = DefaultHasher::new();

        for (handle, pose, solid) in self.lying_within(Aabb::new(vector(least), vector(most)), past)
        {
            handle.into_raw_parts().hash(&mut hasher);
            pose.translation
                .to_array()
                .map(f64::to_bits)
                .hash(&mut hasher);
            pose.rotation.to_array().map(f64::to_bits).hash(&mut hasher);
            Arc::as_ptr(&solid.shared_shape().0)
                .cast::<()>()
                .hash(&mut hasher);
        }

        hasher.finish()
    }

    pub fn lying_between(&self, least: DVec3, most: DVec3, past: Past<'_>) -> Vec<Stood> {
        let region = Aabb::new(vector(least), vector(most));

        self.lying_within(region, past)
            .map(|(_, pose, solid)| Stood::loose(solid.shared_shape().clone(), pose, region))
            .collect()
    }
}
