use bevy_ecs::{
    entity::Entity,
    query::{Changed, With, Without},
    world::World,
};
use laurus_physics::{Air, Blowing, Blown, Body, Physics, is_blown};

use crate::{
    cloths::{Blows, wind_of},
    shelter::Sheltered,
};

fn who_is_asked_to_be_blown(world: &mut World) {
    let mut said_anew = world.query_filtered::<(Entity, &Body, Option<&Blown>), Changed<Body>>();
    let mut left = world.query_filtered::<Entity, (With<Blown>, Without<Body>)>();

    let said_anew: Vec<(Entity, bool)> = said_anew
        .iter(world)
        .filter(|(_, body, blown)| is_blown(body) != blown.is_some())
        .map(|(entity, body, _)| (entity, is_blown(body)))
        .collect();
    let left: Vec<Entity> = left.iter(world).collect();

    for (entity, is_blown) in said_anew
        .into_iter()
        .chain(left.into_iter().map(|left| (left, false)))
    {
        if is_blown {
            world.entity_mut(entity).insert(Blown::default());
        } else {
            world.entity_mut(entity).remove::<(Blown, Sheltered)>();
        }
    }
}

pub fn wind_blows_on_bodies(world: &mut World) {
    who_is_asked_to_be_blown(world);

    let mut bodies = world.query::<(&mut Blown, Option<&Sheltered>)>();

    if bodies.iter(world).next().is_none() {
        return;
    }

    let blowing = Blowing {
        velocity: wind_of(world),
        blown: world.resource::<Blows>().has_blown().unwrap_or_default(),
    };
    let physics = world.resource::<Physics>();

    let laid_down = Blowing {
        velocity: physics.laid_down(blowing.velocity),
        blown: physics.laid_down(blowing.blown),
    };

    world.resource_mut::<Air>().0 = laid_down;

    for (mut blown, sheltered) in bodies.iter_mut(world) {
        blown.share = sheltered
            .and_then(Sheltered::share_of_the_wind)
            .unwrap_or_default();
    }
}

#[cfg(test)]
mod tests;
