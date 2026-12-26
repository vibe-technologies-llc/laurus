use bevy_ecs::entity::{Entity, EntityHashSet};
use glam::{DVec3, Vec3};
use rapier3d_f64::prelude::{Collider, ColliderHandle, QueryFilter, Ray};

use crate::{
    form::vector,
    physics::{Met, Physics, near, owner, wide},
};

const METRES_A_LINE_BEGINS_BEFORE_ITS_START: f64 = 1.0e-4;

impl Physics {
    pub fn bounds_of_the_solids_of(&self, entities: &EntityHashSet) -> Vec<[DVec3; 2]> {
        self.world
            .colliders
            .iter()
            .filter(|(_, solid)| !solid.is_sensor())
            .filter(|(_, solid)| {
                owner(solid.user_data).is_some_and(|owner| entities.contains(&owner))
            })
            .map(|(_, solid)| {
                let bounds = solid.compute_aabb();

                [wide(bounds.mins), wide(bounds.maxs)]
            })
            .collect()
    }

    pub fn first_crossed_into(
        &self,
        from: DVec3,
        toward: Vec3,
        farthest: f64,
        is_asked: impl Fn(Entity) -> bool,
    ) -> Option<Met> {
        let toward = self.along(toward).try_normalize()?;
        let start = from - toward * METRES_A_LINE_BEGINS_BEFORE_ITS_START;
        let is_met =
            |_: ColliderHandle, solid: &Collider| owner(solid.user_data).is_some_and(&is_asked);
        let filter = QueryFilter::new().exclude_sensors().predicate(&is_met);

        let ray = Ray::new(vector(self.felt_at(start)), vector(toward));

        self.world
            .query_pipeline_with_filter(filter)
            .intersect_ray(ray, farthest + METRES_A_LINE_BEGINS_BEFORE_ITS_START, true)
            .filter(|(_, _, hit)| hit.time_of_impact > 0.0)
            .filter_map(|(_, solid, hit)| {
                let distance = hit.time_of_impact - METRES_A_LINE_BEGINS_BEFORE_ITS_START;

                Some(Met {
                    entity: owner(solid.user_data)?,
                    at: from + toward * distance,
                    facing: near(hit.normal),
                    distance,
                    made_of: None,
                })
            })
            .min_by(|one, other| {
                one.distance
                    .total_cmp(&other.distance)
                    .then(one.entity.cmp(&other.entity))
            })
    }
}
