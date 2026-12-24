use bevy_ecs::{entity::Entity, world::World};
use glam::DVec3;
use laurus_core::MOST_POINTS;
use laurus_physics::{Catenary, Plane, Rope, joint_of};
use laurus_scene::{Id, Known, Standing};

use super::Cable;
use crate::cutscenes::points_of;

const LONGER_THAN_ITS_WAY: f64 = 1.02;
const METRES_ONE_HANGS_WHOSE_LENGTH_IS_NOT_SAID: f64 = 2.0;
const PLACES_A_WAY_IS_TOLD_BY: u32 = 24;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub by: Entity,
    pub at: DVec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub from: Held,
    pub to: Option<Held>,
    pub metres: f64,
    pub falls: DVec3,
}

fn length_of(cable: &Cable, rope: Option<&Rope>, scale: f64) -> Option<f64> {
    cable
        .length
        .map(|length| f64::from(length) * scale)
        .or(rope.map(|rope| f64::from(rope.length)))
}

fn falls_in(plane: Option<Plane>, apart: DVec3) -> DVec3 {
    match plane {
        Some(plane) if plane.is_seen_from_above() => apart
            .cross(DVec3::Z)
            .try_normalize()
            .unwrap_or(DVec3::NEG_Y),

        _ => DVec3::NEG_Y,
    }
}

impl Span {
    pub fn holders(&self) -> impl Iterator<Item = Held> {
        [Some(self.from), self.to].into_iter().flatten()
    }

    pub fn is_held_as(&self, other: &Self) -> bool {
        self.holders()
            .map(|held| held.by)
            .eq(other.holders().map(|held| held.by))
    }

    pub fn apart(&self) -> Option<f64> {
        self.to.map(|to| to.at.distance(self.from.at))
    }

    pub fn hangs_toward(&self, falls: DVec3) -> Catenary {
        self.to.map_or_else(
            || Catenary::loose(self.from.at, self.metres, falls),
            |to| Catenary::between([self.from.at, to.at], self.metres, falls),
        )
    }

    pub fn hangs(&self) -> Catenary {
        self.hangs_toward(self.falls)
    }

    pub fn way(&self) -> Vec<DVec3> {
        let hangs = self.hangs();

        (0..=PLACES_A_WAY_IS_TOLD_BY)
            .map(|place| hangs.at(f64::from(place) / f64::from(PLACES_A_WAY_IS_TOLD_BY)))
            .collect()
    }
}

pub fn spans_of(world: &World, entity: Entity, stands: impl Fn(Entity) -> Standing) -> Vec<Span> {
    let Some(cable) = world.get::<Cable>(entity) else {
        return Vec::new();
    };
    let plane = Plane::of_the_world(world);
    let own = stands(entity);
    let scale = f64::from(own.scale());

    let held = |by: Entity| {
        let at = stands(by).at;

        Held {
            by,
            at: if plane.is_some() { at.with_z(0.0) } else { at },
        }
    };
    let loose = |from: Held, metres: Option<f64>| Span {
        from,
        to: None,
        metres: metres.unwrap_or(METRES_ONE_HANGS_WHOSE_LENGTH_IS_NOT_SAID * scale),
        falls: if plane.is_some_and(Plane::is_seen_from_above) {
            (own.turned.as_dmat3() * DVec3::NEG_Y)
                .with_z(0.0)
                .normalize_or(DVec3::NEG_Y)
        } else {
            DVec3::NEG_Y
        },
    };
    let between = |from: Held, to: Held, metres: f64| Span {
        from,
        to: Some(to),
        metres,
        falls: falls_in(plane, to.at - from.at),
    };

    let rope = world.get::<Rope>(entity);
    let metres = length_of(cable, rope, scale);

    if rope.is_some_and(|rope| rope.is_broken) {
        return vec![loose(held(entity), metres)];
    }

    let hang_from_it: Vec<Entity> = rope
        .and_then(|_| joint_of(world, entity))
        .map(|joint| {
            joint
                .holds
                .iter()
                .filter_map(|hold| hold.other.map(|end| end.of))
                .collect()
        })
        .unwrap_or_default();

    if !hang_from_it.is_empty() {
        let from = held(entity);

        return hang_from_it
            .into_iter()
            .map(held)
            .map(|to| {
                let apart = from.at.distance(to.at);

                between(from, to, metres.unwrap_or(apart).max(apart))
            })
            .collect();
    }

    let to = match Id::new(&cable.to) {
        Some(id) => {
            let found = world
                .get_resource::<Known>()
                .and_then(|known| known.found_from(world.get::<Id>(entity), &id));

            match found.filter(|found| world.get::<Standing>(*found).is_some()) {
                Some(found) => Some(held(found)),
                None => return Vec::new(),
            }
        }

        None => None,
    };
    let mut ends: Vec<Held> = points_of(world, entity)
        .into_iter()
        .take(MOST_POINTS)
        .map(|(point, _)| held(point))
        .collect();

    if ends.is_empty() {
        ends.push(held(entity));
    }

    ends.extend(to);

    if let [only] = ends[..] {
        return vec![loose(only, metres)];
    }

    let way: f64 = ends
        .windows(2)
        .map(|ends| ends[0].at.distance(ends[1].at))
        .sum();
    let longer = metres.map_or(LONGER_THAN_ITS_WAY, |metres| (metres / way).max(1.0));

    ends.windows(2)
        .map(|ends| {
            let apart = ends[0].at.distance(ends[1].at);
            let metres = if way > 0.0 {
                apart * longer
            } else {
                metres.unwrap_or_default() / (ends.len() - 1) as f64
            };

            between(ends[0], ends[1], metres)
        })
        .collect()
}
