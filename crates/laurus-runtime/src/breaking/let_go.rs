use bevy_ecs::{
    entity::Entity,
    hierarchy::{ChildOf, Children},
    world::World,
};
use glam::DVec3;
use laurus_physics::{Basin, Body, Breaks, Fluid, Hangs, Shard, Solid};
use laurus_scene::{Clock, Effect, Lamp, Particles, Place, Standing, Water};

use crate::{motion::stands_now, ragdolls::is_told_from_elsewhere, sound::Sound};

const METRES_A_SECOND_A_VESSEL_DRAINS: f64 = 1.0;
const LIGHTEST_THAT_DRAINS: f32 = 100.0;
const HIGHEST_OF_A_SIZE: usize = 1;

enum Left {
    Shallower(Solid),
    Nothing,
}

struct Drains {
    entity: Entity,
    stands: Standing,
    sinks: f64,
    left: Option<Left>,
}

fn children_of(world: &World, entity: Entity) -> Vec<Entity> {
    world
        .get::<Children>(entity)
        .into_iter()
        .flatten()
        .copied()
        .collect()
}

fn it_and_all_below(world: &World, entity: Entity) -> Vec<Entity> {
    let mut all = vec![entity];
    let mut looked_at = 0;

    while let Some(next) = all.get(looked_at).copied() {
        all.extend(children_of(world, next));
        looked_at += 1;
    }

    all
}

pub fn holds_water(world: &World, entity: Entity) -> bool {
    it_and_all_below(world, entity).into_iter().any(|entity| {
        let is_wet = world
            .get::<Fluid>(entity)
            .is_some_and(|fluid| fluid.density >= LIGHTEST_THAT_DRAINS);

        is_wet || world.get::<Water>(entity).is_some() || world.get::<Basin>(entity).is_some()
    })
}

fn is_alight_or_heard(world: &World, entity: Entity) -> bool {
    it_and_all_below(world, entity).into_iter().any(|entity| {
        let entity = world.entity(entity);

        entity.contains::<Lamp>()
            || entity.contains::<Particles>()
            || entity.contains::<Effect>()
            || entity.contains::<Sound>()
    })
}

pub fn hangs_from(world: &mut World, child: Entity, from: Entity) {
    let place = stands_now(world, from).place_of(&stands_now(world, child));
    let mut child = world.entity_mut(child);

    if child.contains::<Place>() {
        child.insert(place);
    }

    child.insert(ChildOf(from));
}

pub fn goes_out(world: &mut World, entity: Entity) {
    let mut entity = world.entity_mut(entity);

    if let Some(mut lamp) = entity.get_mut::<Lamp>() {
        lamp.lumens = 0.0;
    }

    if let Some(mut particles) = entity.get_mut::<Particles>() {
        particles.plays = false;
    }

    if let Some(mut effect) = entity.get_mut::<Effect>() {
        effect.plays = false;
    }

    if let Some(mut sound) = entity.get_mut::<Sound>() {
        sound.plays = false;
    }
}

pub fn lets_go(world: &mut World, whole: Entity, piece: Entity, hangs: Hangs) {
    for child in children_of(world, piece) {
        match hangs {
            Hangs::Falls => {}

            Hangs::GoesOut => {
                for entity in it_and_all_below(world, child) {
                    goes_out(world, entity);
                }
            }

            Hangs::Stays => {
                if is_alight_or_heard(world, child) {
                    hangs_from(world, child, whole);
                }
            }
        }
    }
}

pub fn lets_go_of_bodies(world: &mut World, piece: Entity) {
    let Some(whole) = world.get::<ChildOf>(piece).map(ChildOf::parent) else {
        return;
    };
    let mut below = children_of(world, piece);

    while let Some(entity) = below.pop() {
        if world.get::<Body>(entity).is_some() {
            hangs_from(world, entity, whole);
        } else {
            below.extend(children_of(world, entity));
        }
    }
}

fn shallower(solid: &Solid, metres: f64) -> Left {
    let high = solid.size[HIGHEST_OF_A_SIZE];
    let share = (high - metres) / high;

    if share.is_nan() || share <= 0.0 {
        return Left::Nothing;
    }

    let size = match solid.shape.as_str() {
        "box" | "cylinder" => [solid.size[0], high - metres, solid.size[2]],
        "ball" | "capsule" => solid.size.map(|along| along * share),
        _ => return Left::Nothing,
    };

    Left::Shallower(Solid {
        size,
        ..solid.clone()
    })
}

fn drains(world: &World, entity: Entity, metres: f64) -> Drains {
    let stands = stands_now(world, entity);
    let scale = f64::from(stands.scale()).max(f64::MIN_POSITIVE);

    let left = world
        .get::<Fluid>(entity)
        .filter(|fluid| fluid.density >= LIGHTEST_THAT_DRAINS)
        .and_then(|_| world.get::<Solid>(entity))
        .map(|solid| shallower(solid, metres / scale));

    let sinks = if left.is_some() {
        metres / 2.0
    } else if world.get::<Water>(entity).is_some() {
        metres
    } else {
        0.0
    };

    Drains {
        entity,
        stands,
        sinks,
        left,
    }
}

fn vessel_drains(world: &mut World, vessel: Entity, metres: f64) {
    let held: Vec<Drains> = children_of(world, vessel)
        .into_iter()
        .filter(|child| world.get::<Shard>(*child).is_none() && holds_water(world, *child))
        .flat_map(|child| it_and_all_below(world, child))
        .filter(|entity| world.get::<Body>(*entity).is_none())
        .filter(|entity| world.get::<Basin>(*entity).is_none())
        .map(|entity| drains(world, entity, metres))
        .collect();
    let is_dry = !held
        .iter()
        .any(|drains| matches!(drains.left, Some(Left::Shallower(_))));

    for Drains {
        entity,
        stands,
        sinks,
        left,
    } in held
    {
        let above = world.get::<ChildOf>(entity).map(ChildOf::parent);

        if let Some(above) = above
            && world.get::<Place>(entity).is_some()
        {
            let sunk = Standing {
                at: stands.at - DVec3::Y * sinks,
                ..stands
            };
            let place = stands_now(world, above).place_of(&sunk);

            world.entity_mut(entity).insert(place);
        }

        let mut entity = world.entity_mut(entity);

        match left {
            Some(Left::Shallower(solid)) => {
                entity.insert(solid);
            }

            Some(Left::Nothing) => {
                entity.remove::<(Fluid, Solid)>();
            }

            None => {}
        }

        if is_dry {
            entity.remove::<Water>();
        }
    }
}

pub fn vessels_drain(world: &mut World) {
    if is_told_from_elsewhere(world) {
        return;
    }

    let metres = world.resource::<Clock>().passed.as_secs_f64() * METRES_A_SECOND_A_VESSEL_DRAINS;
    let mut broken = world.query::<(Entity, &Breaks, &Children)>();

    let vessels: Vec<Entity> = broken
        .iter(world)
        .filter(|(_, breaks, _)| breaks.is_broken)
        .map(|(entity, ..)| entity)
        .collect();

    for vessel in vessels {
        vessel_drains(world, vessel, metres);
    }
}
