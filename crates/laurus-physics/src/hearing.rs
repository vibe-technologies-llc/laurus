use bevy_ecs::entity::Entity;
use glam::DVec3;
use rapier3d_f64::prelude::{ColliderHandle, Ray};

use crate::{
    barriers::Barriers,
    form::vector,
    physics::{Met, Past, Physics},
    sounds::Sounds,
};

const PAST_A_CROSSING: f64 = 1e-3;
const DRAWN_AROUND_A_SOLID: f64 = 0.5;
const MOST_FACES_MET: usize = 32;

#[derive(Clone, Copy)]
pub struct Drawn<'a> {
    pub barriers: &'a Barriers,
    pub is_felt: &'a (dyn Fn(Entity) -> bool + Sync),
}

#[derive(Clone, Copy)]
pub struct Hearing<'a> {
    pub physics: &'a Physics,
    pub drawn: Option<Drawn<'a>>,
    pub of: Option<Entity>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum By {
    ASolid(ColliderHandle),
    AModel(Entity),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stopped {
    pub met: Met,
    pub sounds: Sounds,
    by: By,
}

impl<'a> Hearing<'a> {
    pub const fn by_the_solids(physics: &'a Physics, of: Option<Entity>) -> Self {
        Self {
            physics,
            drawn: None,
            of,
        }
    }

    const fn past(&self) -> Past<'a> {
        Past {
            one: self.of,
            others: &[],
            layers: "",
        }
    }

    fn drawn_met(
        &self,
        from: DVec3,
        toward: DVec3,
        farthest: f64,
        crossed: &[Stopped],
    ) -> Option<Stopped> {
        let Drawn { barriers, is_felt } = self.drawn?;

        if self.physics.plane.is_some() {
            return None;
        }

        let has_no_more_to_say = |entity: Entity| {
            barriers.is_alike(entity)
                && crossed
                    .iter()
                    .any(|stopped| stopped.by == By::AModel(entity))
        };
        let is_met = |entity: Entity| {
            Some(entity) != self.of && !has_no_more_to_say(entity) && !is_felt(entity)
        };

        barriers
            .first_met(from, toward, farthest, is_met)
            .map(|(met, sounds)| Stopped {
                met,
                sounds,
                by: By::AModel(met.entity),
            })
    }

    pub fn first_met(&self, from: DVec3, toward: DVec3, farthest: f64) -> Option<Stopped> {
        let toward = toward.try_normalize()?;
        let solid = self
            .physics
            .solids_crossed(from, toward.as_vec3(), farthest, self.past(), 1)
            .into_iter()
            .next()
            .map(|(by, met, sounds)| Stopped {
                met,
                sounds,
                by: By::ASolid(by),
            });
        let nearest = solid.map_or(farthest, |stopped| stopped.met.distance);

        self.drawn_met(from, toward, nearest, &[]).or(solid)
    }

    pub fn crossed(&self, from: DVec3, toward: DVec3, farthest: f64, most: usize) -> Vec<Stopped> {
        let Some(toward) = toward.try_normalize() else {
            return Vec::new();
        };

        let mut crossed: Vec<Stopped> = self
            .physics
            .solids_crossed(from, toward.as_vec3(), farthest, self.past(), most)
            .into_iter()
            .map(|(by, met, sounds)| Stopped {
                met,
                sounds,
                by: By::ASolid(by),
            })
            .collect();

        let solids = crossed.len();
        let mut gone = 0.0;

        for _ in 0..MOST_FACES_MET {
            if crossed.len() >= solids + most || gone >= farthest {
                break;
            }

            let Some(mut stopped) = self.drawn_met(
                from + toward * gone,
                toward,
                farthest - gone,
                &crossed[solids..],
            ) else {
                break;
            };

            stopped.met.distance += gone;
            gone = stopped.met.distance + PAST_A_CROSSING;

            let is_counted = crossed[solids..]
                .iter()
                .any(|other| (other.by, other.sounds) == (stopped.by, stopped.sounds));

            if !is_counted {
                crossed.push(stopped);
            }
        }

        let (solids, drawn) = crossed.split_at(solids);
        let is_drawn_of_a_solid = |stopped: &Stopped| {
            solids.iter().any(|solid| {
                (solid.met.distance - stopped.met.distance).abs() < DRAWN_AROUND_A_SOLID
            })
        };

        let mut heard: Vec<Stopped> = solids
            .iter()
            .chain(drawn.iter().filter(|stopped| !is_drawn_of_a_solid(stopped)))
            .copied()
            .collect();

        heard.sort_by(|one, other| one.met.distance.total_cmp(&other.met.distance));
        heard.truncate(most);
        heard
    }

    pub fn stopped_between(&self, from: DVec3, to: DVec3, short_by: f64) -> Option<Stopped> {
        let reaches = from.distance(to) - short_by;

        if reaches <= 0.0 {
            return None;
        }

        self.first_met(from, to - from, reaches)
    }

    pub fn is_stopped_by(&self, stopped: &Stopped, from: DVec3, to: DVec3) -> bool {
        let Some(toward) = (to - from).try_normalize() else {
            return false;
        };
        let reaches = from.distance(to);

        match stopped.by {
            By::ASolid(handle) => self
                .physics
                .world
                .colliders
                .get(handle)
                .is_some_and(|solid| {
                    let ray = Ray::new(
                        vector(self.physics.felt_at(from)),
                        vector(self.physics.felt_at(toward)),
                    );

                    solid
                        .shape()
                        .intersects_ray(solid.position(), &ray, reaches)
                }),

            By::AModel(entity) => self.drawn.is_some_and(|drawn| {
                drawn
                    .barriers
                    .met_by(entity, from, toward, reaches)
                    .is_some()
            }),
        }
    }
}

#[cfg(test)]
mod tests;
