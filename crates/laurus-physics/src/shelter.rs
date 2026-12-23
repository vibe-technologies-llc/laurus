use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

use bevy_ecs::entity::Entity;
use glam::DVec3;
use rapier3d_f64::prelude::{Aabb, Collider, ColliderHandle, QueryFilter, Ray};

use crate::{
    form::vector,
    hearing::Drawn,
    physics::{Physics, near, owner, wide},
    plane::Plane,
    still::is_filled,
    thickets::{Screens, Windbreak},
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

#[derive(Clone, Copy, Default)]
pub struct Unsolid<'a> {
    pub drawn: Option<Drawn<'a>>,
    pub grown: &'a [Windbreak],
    pub itself: Option<Entity>,
}

pub struct Upwind<'a> {
    physics: &'a Physics,
    from: DVec3,
    toward: [DVec3; LOOKS_UPWIND.len()],
    level: DVec3,
    solids: Vec<(ColliderHandle, &'a Collider)>,
    drawn: Option<Drawn<'a>>,
    models: Vec<Entity>,
    grown: Vec<&'a Windbreak>,
}

struct Shelter {
    metres_off: f64,
    rises: f32,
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
        let level = against(wind);
        let across = level.cross(DVec3::Y);

        let (aside, ahead) = self.degrees_aside.to_radians().sin_cos();
        let (up, along) = self.degrees_up.to_radians().sin_cos();

        (level * ahead + across * aside) * along + DVec3::Y * up
    }
}

fn against(wind: DVec3) -> DVec3 {
    (-wind.with_y(0.0)).normalize_or_zero()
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

        if let Some(drawn) = self.drawn {
            drawn.barriers.are_told_apart_by(&self.models, &mut hasher);
        }

        for grown in &self.grown {
            grown.is_told_apart_by(&mut hasher);
        }

        hasher.finish()
    }

    pub fn share_of_the_wind_that_reaches(&self) -> f32 {
        let solids: Vec<ColliderHandle> = self
            .solids
            .iter()
            .filter(|(_, solid)| !self.is_within(solid))
            .map(|(handle, _)| *handle)
            .collect();
        let grown: Vec<Screens> = self
            .grown
            .iter()
            .flat_map(|grown| {
                grown.screens(self.from, self.level, METRES_UPWIND_A_SHELTER_IS_LOOKED_FOR)
            })
            .collect();

        if solids.is_empty() && self.models.is_empty() && grown.is_empty() {
            return 1.0;
        }

        let taken: f64 = self
            .toward
            .iter()
            .map(|toward| {
                let by_a_wall = self.met_within(*toward, &solids).map_or(0.0, share_taken);

                by_a_wall + (1.0 - by_a_wall) * self.taken_by_what_grows(*toward, &grown)
            })
            .sum();

        (1.0 - taken / self.toward.len() as f64) as f32
    }

    fn taken_by_what_grows(&self, toward: DVec3, grown: &[Screens]) -> f64 {
        let rises = toward.y / toward.with_y(0.0).length();

        let thick: f64 = grown
            .iter()
            .filter(|plant| {
                (plant.foot..=plant.top).contains(&(self.from.y + rises * plant.metres_off))
            })
            .map(|plant| plant.share * share_taken(plant.metres_off))
            .sum();

        1.0 - (-thick).exp()
    }

    fn is_within(&self, solid: &Collider) -> bool {
        is_filled(solid.shape())
            && solid
                .shape()
                .contains_point(solid.position(), vector(self.from))
    }

    fn solid_met(&self, toward: DVec3, solids: &[ColliderHandle]) -> Option<Shelter> {
        let is_one = |handle: ColliderHandle, _: &Collider| solids.contains(&handle);
        let ray = Ray::new(vector(self.from), vector(toward));

        self.physics
            .world
            .cast_ray_and_get_normal(
                &ray,
                METRES_UPWIND_A_SHELTER_IS_LOOKED_FOR,
                true,
                QueryFilter::new().predicate(&is_one),
            )
            .map(|(_, hit)| Shelter {
                metres_off: hit.time_of_impact,
                rises: if self.physics.plane.is_some_and(Plane::is_seen_from_above) {
                    0.0
                } else {
                    near(hit.normal).y
                },
            })
    }

    fn model_met(&self, toward: DVec3) -> Option<Shelter> {
        let is_one = |model: Entity| self.models.contains(&model);

        self.drawn?
            .barriers
            .first_met(
                self.from,
                toward,
                METRES_UPWIND_A_SHELTER_IS_LOOKED_FOR,
                is_one,
            )
            .map(|(met, _)| Shelter {
                metres_off: met.distance,
                rises: met.facing.y,
            })
    }

    fn met_within(&self, toward: DVec3, solids: &[ColliderHandle]) -> Option<f64> {
        let toward = toward.try_normalize()?;

        self.solid_met(toward, solids)
            .into_iter()
            .chain(self.model_met(toward))
            .min_by(|one, other| one.metres_off.total_cmp(&other.metres_off))
            .filter(|met| met.rises < RISE_OF_WHAT_FACES_UP_AS_GROUND_DOES)
            .map(|met| met.metres_off)
    }
}

impl Physics {
    pub fn laid_down(&self, wind: DVec3) -> DVec3 {
        if self.plane.is_some_and(Plane::is_seen_from_above) {
            DVec3::new(wind.x, -wind.z, 0.0)
        } else {
            wind
        }
    }

    pub fn upwind_of<'a>(&'a self, at: DVec3, wind: DVec3, unsolid: Unsolid<'a>) -> Upwind<'a> {
        let from = self.felt_at(at);
        let toward = LOOKS_UPWIND.map(|look| self.felt_at(self.laid_down(look.against(wind))));

        let mut region = Aabb::from_points([vector(from)]);

        for toward in &toward {
            region.take_point(vector(
                from + *toward * METRES_UPWIND_A_SHELTER_IS_LOOKED_FOR,
            ));
        }

        let is_of_itself = |solid: &Collider| {
            let borne_by = solid
                .parent()
                .and_then(|body| owner(self.world.bodies.get(body)?.user_data));

            unsolid.itself.is_some() && borne_by == unsolid.itself
        };
        let is_a_shelter = |_: ColliderHandle, solid: &Collider| {
            let is_strewn =
                owner(solid.user_data).is_some_and(|entity| self.thickets.holds(entity));

            !is_strewn && is_broad_enough(solid) && !is_of_itself(solid)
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

        let level = against(wind);
        let Unsolid { drawn, grown, .. } = if self.plane.is_some() {
            Unsolid::default()
        } else {
            unsolid
        };

        let models = drawn.map_or_else(Vec::new, |Drawn { barriers, is_felt }| {
            let mut broad = barriers.as_broad_as(NARROWEST_THAT_SHELTERS, &region);

            broad.retain(|model| !is_felt(*model));
            broad
        });

        Upwind {
            physics: self,
            from,
            toward,
            level,
            solids,
            drawn,
            models,
            grown: grown
                .iter()
                .filter(|grown| grown.is_upwind(from, level, METRES_UPWIND_A_SHELTER_IS_LOOKED_FOR))
                .collect(),
        }
    }
}
