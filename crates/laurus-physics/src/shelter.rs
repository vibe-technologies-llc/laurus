use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

use glam::DVec3;
use rapier3d_f64::prelude::{Aabb, Collider, ColliderHandle, QueryFilter, Ray};

use crate::{
    form::vector,
    physics::{Physics, near, owner, wide},
    still::is_filled,
};

const METRES_UPWIND_A_SHELTER_IS_LOOKED_FOR: f64 = 24.0;
const METRES_A_SHELTER_TAKES_ALL_THE_WIND_WITHIN: f64 = 8.0;
const NARROWEST_THAT_SHELTERS: f64 = 0.75;
const RISE_OF_WHAT_FACES_UP_AS_GROUND_DOES: f32 = 0.7;
const LOOKS_UPWIND: [LooksUpwind; 7] = [
    LooksUpwind::aside(0.0),
    LooksUpwind::aside(-8.0),
    LooksUpwind::aside(8.0),
    LooksUpwind::aside(-20.0),
    LooksUpwind::aside(20.0),
    LooksUpwind::up(15.0),
    LooksUpwind::up(35.0),
];

struct LooksUpwind {
    degrees_aside: f64,
    degrees_up: f64,
}

pub struct Upwind<'a> {
    physics: &'a Physics,
    from: DVec3,
    toward: [DVec3; LOOKS_UPWIND.len()],
    solids: Vec<(ColliderHandle, &'a Collider)>,
}

fn is_broad_enough(solid: &Collider) -> bool {
    let mut sides = wide(solid.shape().compute_local_aabb().extents()).to_array();

    sides.sort_by(f64::total_cmp);
    sides[1] >= NARROWEST_THAT_SHELTERS
}

fn share_taken(metres_off: f64) -> f64 {
    let fades_over =
        METRES_UPWIND_A_SHELTER_IS_LOOKED_FOR - METRES_A_SHELTER_TAKES_ALL_THE_WIND_WITHIN;

    1.0 - ((metres_off - METRES_A_SHELTER_TAKES_ALL_THE_WIND_WITHIN) / fades_over).clamp(0.0, 1.0)
}

impl LooksUpwind {
    const fn aside(degrees_aside: f64) -> Self {
        Self {
            degrees_aside,
            degrees_up: 0.0,
        }
    }

    const fn up(degrees_up: f64) -> Self {
        Self {
            degrees_aside: 0.0,
            degrees_up,
        }
    }

    fn against(&self, wind: DVec3) -> DVec3 {
        let level = (-wind.with_y(0.0)).normalize_or_zero();
        let across = level.cross(DVec3::Y);

        let (aside, ahead) = self.degrees_aside.to_radians().sin_cos();
        let (up, along) = self.degrees_up.to_radians().sin_cos();

        (level * ahead + across * aside) * along + DVec3::Y * up
    }
}

impl Upwind<'_> {
    pub fn as_it_was(&self) -> u64 {
        let mut hasher = DefaultHasher::new();

        for three in [self.from, self.toward[0]] {
            three.to_array().map(f64::to_bits).hash(&mut hasher);
        }

        for (handle, solid) in &self.solids {
            let stands = solid.position();

            handle.into_raw_parts().hash(&mut hasher);
            stands
                .translation
                .to_array()
                .map(f64::to_bits)
                .hash(&mut hasher);
            stands
                .rotation
                .to_array()
                .map(f64::to_bits)
                .hash(&mut hasher);
            Arc::as_ptr(&solid.shared_shape().0)
                .cast::<()>()
                .hash(&mut hasher);
        }

        hasher.finish()
    }

    pub fn share_of_the_wind_that_reaches(&self) -> f32 {
        let shelters: Vec<ColliderHandle> = self
            .solids
            .iter()
            .filter(|(_, solid)| !self.is_within(solid))
            .map(|(handle, _)| *handle)
            .collect();

        if shelters.is_empty() {
            return 1.0;
        }

        let taken: f64 = self
            .toward
            .iter()
            .filter_map(|toward| self.met_within(*toward, &shelters))
            .map(share_taken)
            .sum();

        (1.0 - taken / self.toward.len() as f64) as f32
    }

    fn is_within(&self, solid: &Collider) -> bool {
        is_filled(solid.shape())
            && solid
                .shape()
                .contains_point(solid.position(), vector(self.from))
    }

    fn met_within(&self, toward: DVec3, shelters: &[ColliderHandle]) -> Option<f64> {
        let is_one = |handle: ColliderHandle, _: &Collider| shelters.contains(&handle);
        let ray = Ray::new(vector(self.from), vector(toward.try_normalize()?));

        self.physics
            .world
            .cast_ray_and_get_normal(
                &ray,
                METRES_UPWIND_A_SHELTER_IS_LOOKED_FOR,
                true,
                QueryFilter::new().predicate(&is_one),
            )
            .filter(|(_, hit)| near(hit.normal).y < RISE_OF_WHAT_FACES_UP_AS_GROUND_DOES)
            .map(|(_, hit)| hit.time_of_impact)
    }
}

impl Physics {
    pub fn upwind_of(&self, at: DVec3, wind: DVec3) -> Upwind<'_> {
        let from = self.felt_at(at);
        let toward = LOOKS_UPWIND.map(|look| self.felt_at(look.against(wind)));

        let mut region = Aabb::from_points([vector(from)]);

        for toward in &toward {
            region.take_point(vector(
                from + *toward * METRES_UPWIND_A_SHELTER_IS_LOOKED_FOR,
            ));
        }

        let is_a_shelter = |_: ColliderHandle, solid: &Collider| {
            let is_strewn =
                owner(solid.user_data).is_some_and(|entity| self.thickets.holds(entity));

            !is_strewn && is_broad_enough(solid)
        };
        let filter = QueryFilter::new()
            .exclude_sensors()
            .predicate(&is_a_shelter);

        let mut solids: Vec<(ColliderHandle, &Collider)> = self
            .world
            .query_pipeline_with_filter(filter)
            .intersect_aabb_conservative(region)
            .map(|(handle, _)| handle)
            .filter_map(|handle| Some((handle, self.world.colliders.get(handle)?)))
            .collect();

        solids.sort_by_key(|(handle, _)| handle.into_raw_parts());

        Upwind {
            physics: self,
            from,
            toward,
            solids,
        }
    }
}
