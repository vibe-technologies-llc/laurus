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
    physics::{Past, Physics, are_legs, owner, wide},
    still::Stood,
};

const LIGHTEST_GONE_AROUND: f64 = 20.0;
const STEPS_UNTIL_IT_LIES: u32 = 30;
const STEPS_UNTIL_WHAT_LIES_IS_LAID: u32 = 30;
const STEPS_OF_WHAT_NEVER_STIRRED: u32 = STEPS_UNTIL_IT_LIES + STEPS_UNTIL_WHAT_LIES_IS_LAID;
const METRES_IT_MAY_STIR: f64 = 0.05;
const RADIANS_IT_MAY_STIR: f64 = 0.1;
const CREEPS_BELOW: f64 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Going {
    Loose,
    Led,
}

#[derive(Clone, Copy, Debug)]
struct Lies {
    pose: Pose,
    around: Aabb,
    steps: u32,
    going: Going,
    is_held: bool,
}

struct Lain<'a> {
    handle: ColliderHandle,
    pose: Pose,
    solid: &'a Collider,
    is_held: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Lying {
    bodies: BTreeMap<(u32, u32), Lies>,
}

impl Lies {
    fn at(body: &RigidBody, around: Aabb, steps: u32, going: Going) -> Self {
        Self {
            pose: *body.position(),
            around,
            steps,
            going,
            is_held: false,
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

    fn is_laid(&self) -> bool {
        self.going == Going::Loose && self.is_at_rest()
    }

    const fn stirred_lately(&self) -> bool {
        self.steps < STEPS_OF_WHAT_NEVER_STIRRED
    }
}

impl Lain<'_> {
    fn corners(&self) -> [DVec3; 8] {
        let around = self.solid.shape().compute_local_aabb();

        around.vertices().map(|corner| wide(self.pose * corner))
    }
}

fn moves(body: &RigidBody) -> bool {
    wide(body.linvel()).length() + wide(body.angvel()).length() > CREEPS_BELOW
}

impl Physics {
    fn is_on_legs(&self, body: &RigidBody) -> bool {
        body.colliders()
            .iter()
            .filter_map(|solid| self.world.colliders.get(*solid))
            .any(|solid| are_legs(solid.user_data))
    }

    fn is_gone_around(&self, body: &RigidBody) -> Option<Going> {
        let is_there = body.is_enabled() && owner(body.user_data).is_some();

        if !is_there {
            None
        } else if body.is_dynamic() {
            (body.mass() >= LIGHTEST_GONE_AROUND).then_some(Going::Loose)
        } else {
            (body.is_kinematic() && !self.is_on_legs(body)).then_some(Going::Led)
        }
    }

    pub(crate) fn what_stirred_lately(&self) -> impl Iterator<Item = &RigidBody> {
        self.lying
            .bodies
            .iter()
            .filter(|(_, lies)| lies.stirred_lately())
            .filter_map(|((index, generation), _)| {
                self.world
                    .bodies
                    .get(RigidBodyHandle::from_raw_parts(*index, *generation))
            })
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
            let Some(going) = self.is_gone_around(body) else {
                continue;
            };

            let key = handle.into_raw_parts();
            let lies = match self.lying.bodies.get(&key) {
                Some(lay) if lay.going == going && lay.is_where(body.position()) => Some(Lies {
                    steps: lay.steps.saturating_add(1),
                    ..*lay
                }),

                known => {
                    let lay = known.is_none_or(Lies::is_at_rest);
                    let steps = match going {
                        _ if moves(body) => 0,
                        Going::Led if known.is_none() => STEPS_OF_WHAT_NEVER_STIRRED,
                        Going::Loose if lay => STEPS_UNTIL_IT_LIES,
                        Going::Loose | Going::Led => 0,
                    };

                    self.solids_around(body)
                        .map(|around| Lies::at(body, around, steps, going))
                }
            };

            if let Some(lies) = lies {
                let is_held = self.is_held_by_a_joint(handle);

                lying.insert(key, Lies { is_held, ..lies });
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
        is_left_out: impl Fn([DVec3; 8]) -> bool,
    ) -> impl Iterator<Item = Lain<'_>> {
        let groups = self.layers.past(past.layers);

        self.lying
            .bodies
            .iter()
            .filter(move |(_, lies)| lies.is_laid() && lies.around.intersects(&region))
            .filter_map(|((index, generation), lies)| {
                let handle = RigidBodyHandle::from_raw_parts(*index, *generation);

                Some((lies, self.world.bodies.get(handle)?))
            })
            .flat_map(|(lies, body)| body.colliders().iter().map(move |solid| (lies, *solid)))
            .filter_map(move |(lies, handle)| {
                let solid = self.world.colliders.get(handle)?;
                let within = solid.position_wrt_parent().copied().unwrap_or_default();
                let is_met = !solid.is_sensor() && groups.test(solid.collision_groups());

                is_met.then_some(Lain {
                    handle,
                    pose: lies.pose * within,
                    solid,
                    is_held: lies.is_held,
                })
            })
            .filter(move |lain| !lain.is_held || !is_left_out(lain.corners()))
    }

    pub fn lying_as_it_did(
        &self,
        [least, most]: [DVec3; 2],
        past: Past<'_>,
        is_left_out: impl Fn([DVec3; 8]) -> bool,
    ) -> u64 {
        let mut hasher = DefaultHasher::new();
        let region = Aabb::new(vector(least), vector(most));

        for Lain {
            handle,
            pose,
            solid,
            ..
        } in self.lying_within(region, past, is_left_out)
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

    pub fn lying_between(
        &self,
        [least, most]: [DVec3; 2],
        past: Past<'_>,
        is_left_out: impl Fn([DVec3; 8]) -> bool,
    ) -> Vec<Stood> {
        let region = Aabb::new(vector(least), vector(most));

        self.lying_within(region, past, is_left_out)
            .map(|lain| Stood::loose(lain.solid.shared_shape().clone(), lain.pose, region))
            .collect()
    }
}
