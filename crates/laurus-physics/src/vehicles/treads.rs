use std::f64::consts::FRAC_PI_2;

use bevy_ecs::{
    entity::{Entity, EntityHashSet},
    query::{With, Without},
    world::World,
};
use glam::{DQuat, DVec3};
use laurus_scene::{Model, Strewn, Terrain};
use rapier3d_f64::{
    parry::{
        bounding_volume::BoundingVolume,
        query::{ShapeCastOptions, cast_shapes},
    },
    prelude::{Cylinder, Pose, Shape as _, SharedShape, Vector},
};

use super::{Vehicle, Wheel};
use crate::{
    breaking::Shard,
    bulk::all_one_with,
    fluids::Fluid,
    form::{Forms, LaidForm, pose, vector},
    hanging::{Hanging, would_be_a_body},
    layers::Layers,
    parts::{Solid, SolidByItself},
    physics::{pose_of, turn_of, wide},
    sorting::{Looks, Made},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tread {
    pub hub: DVec3,
    pub up: DVec3,
    pub axle: DVec3,
    pub radius: f64,
    pub width: f64,
    pub travel: f64,
    pub sunk: Option<f64>,
}

impl Tread {
    pub fn stands(&self) -> DVec3 {
        self.hub + self.up * self.sunk.unwrap_or_default()
    }
}

struct Ground {
    at: Pose,
    shape: SharedShape,
}

fn ground_of(world: &World, car: Entity) -> Vec<Ground> {
    let Some(forms) = world.get_resource::<Forms>() else {
        return Vec::new();
    };
    let own: EntityHashSet = all_one_with(world, car).into_iter().collect();
    let mut layers = Layers::default();

    let mut meets = |solid: &Solid| layers.of(&solid.layer, &solid.passes);

    let of_the_car = Solid::of(world, car).map(&mut meets);
    let said = world.try_query_filtered::<Entity, With<Solid>>();
    let by_themselves = world.try_query_filtered::<Entity, (With<SolidByItself>, Without<Solid>)>();
    let solids = said
        .into_iter()
        .flat_map(|mut said| said.iter(world).collect::<Vec<_>>())
        .chain(
            by_themselves
                .into_iter()
                .flat_map(|mut others| others.iter(world).collect::<Vec<_>>()),
        );

    let mut grounds = Vec::new();

    for entity in solids {
        let Some(solid) = Solid::of(world, entity) else {
            continue;
        };
        let is_passed = own.contains(&entity)
            || solid.lets_through
            || world.get::<Fluid>(entity).is_some()
            || world.get::<Strewn>(entity).is_some()
            || of_the_car.is_some_and(|car| !car.test(meets(solid)));

        if is_passed {
            continue;
        }

        let looks = Looks {
            model: world.get::<Model>(entity),
            terrain: world.get::<Terrain>(entity),
            laid: world.get::<LaidForm>(entity),
            is_by_itself: world.get::<SolidByItself>(entity).is_some(),
            tilemap: None,
            shape: None,
            shard: world.get::<Shard>(entity),
        };
        let Some(made) = Made::of(solid, looks, forms) else {
            continue;
        };
        let standing = world.standing(entity);
        let stands = pose_of(&standing);

        grounds.extend(
            made.shapes(f64::from(standing.scale()), false, false)
                .into_iter()
                .map(|part| Ground {
                    at: stands * part.at,
                    shape: part.shape,
                }),
        );
    }

    grounds
}

fn wheels_of(world: &World, car: Entity) -> Vec<Entity> {
    let mut wheels = Vec::new();

    world.each_below(car, |below| {
        if below != car && would_be_a_body(world, below) {
            return false;
        }

        if world.get::<Wheel>(below).is_some() {
            wheels.push(below);
        }

        true
    });

    wheels.sort();
    wheels
}

fn sunk_by(tread: &Tread, grounds: &[Ground], turned: DQuat) -> Option<f64> {
    let shape = Cylinder::new(tread.width / 2.0, tread.radius);
    let from = pose(
        tread.hub + tread.up * tread.travel,
        turned * DQuat::from_rotation_z(-FRAC_PI_2),
    );
    let down = vector(-tread.up);
    let options = ShapeCastOptions {
        max_time_of_impact: tread.travel,
        stop_at_penetration: false,
        ..ShapeCastOptions::default()
    };

    let swept =
        shape.compute_swept_aabb(&from, &(Pose::from_translation(down * tread.travel) * from));

    grounds
        .iter()
        .filter(|ground| ground.shape.compute_aabb(&ground.at).intersects(&swept))
        .filter_map(|ground| {
            cast_shapes(
                &from,
                down,
                &shape,
                &ground.at,
                Vector::ZERO,
                &*ground.shape,
                options,
            )
            .ok()
            .flatten()
        })
        .map(|hit| hit.time_of_impact)
        .min_by(f64::total_cmp)
        .map(|met| (tread.travel - met).clamp(0.0, tread.travel))
}

pub fn treads_of(world: &World, car: Entity) -> Vec<Tread> {
    if world.get::<Vehicle>(car).is_none() {
        return Vec::new();
    }

    let grounds = ground_of(world, car);

    wheels_of(world, car)
        .into_iter()
        .filter_map(|entity| {
            let wheel = world.get::<Wheel>(entity)?;
            let stands = pose_of(&world.standing(entity));
            let turned = turn_of(stands);

            let tread = Tread {
                hub: wide(stands.translation),
                up: turned * DVec3::Y,
                axle: turned * DVec3::X,
                radius: f64::from(wheel.radius),
                width: f64::from(wheel.width),
                travel: f64::from(wheel.travel),
                sunk: None,
            };

            Some(Tread {
                sunk: sunk_by(&tread, &grounds, turned),
                ..tread
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use bevy_ecs::{hierarchy::ChildOf, world::World};
    use laurus_scene::Place;

    use super::treads_of;
    use crate::{Forms, Solid, Vehicle, Wheel};

    fn standing_at(at: [f64; 3]) -> Place {
        Place {
            at,
            ..Place::default()
        }
    }

    fn a_slab(at: [f64; 3], lets_through: bool) -> (Place, Solid) {
        let solid = Solid {
            size: [4.0, 1.0, 4.0],
            lets_through,
            ..Solid::default()
        };

        (standing_at(at), solid)
    }

    #[test]
    fn a_wheel_touches_solid_ground_within_its_travel_and_hangs_past_it() {
        let mut world = World::new();

        world.init_resource::<Forms>();

        let car = world
            .spawn((Vehicle::default(), standing_at([0.0, 1.0, 0.0])))
            .id();
        let wheel = Wheel::default();

        for across in [-0.8, 0.8] {
            world.spawn((
                wheel.clone(),
                standing_at([across, -0.25, 0.0]),
                ChildOf(car),
            ));
        }

        world.spawn(a_slab([0.0, -0.1, 0.0], true));

        let hanging = treads_of(&world, car);

        let ground = 0.75 - f64::from(wheel.radius) + 0.05;

        world.spawn(a_slab([0.0, ground - 0.5, 0.0], false));

        let touching = treads_of(&world, car);

        assert_eq!(hanging.len(), 2);
        assert!(hanging.iter().all(|tread| tread.sunk.is_none()));

        for tread in touching {
            let sunk = tread.sunk.expect("it touches");

            assert!((sunk - 0.05).abs() < 1e-3, "{sunk}");
            assert!((tread.stands().y - tread.radius - ground).abs() < 1e-3);
        }
    }
}
