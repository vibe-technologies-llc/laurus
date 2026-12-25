mod unsolid;
mod wires;

use bevy_ecs::{
    component::Component,
    entity::Entity,
    query::{With, Without},
    world::World,
};
use glam::DVec3;
use laurus_core::span;
use laurus_physics::{Blown, Cloth, Limbs, Physics, Windbreak, middle_of_a_body};
use laurus_scene::{Clock, Id};
use toml::Value;

pub use self::wires::ShelteredAlong;
use crate::{
    cables::Slung,
    cloths::{Hangs, wind_of},
    game::STEP,
    motion::Swings,
    regions::Afar,
    shelter::{
        unsolid::{Walls, all_that_grows},
        wires::wires_are_looked_for,
    },
};

const MOST_ASKED_IN_A_STEP: usize = 16;
const SECONDS_TO_COME_INTO_THE_WIND: f32 = 1.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Component)]
pub struct Sheltered {
    reached_by: Option<f32>,
    is_to_be_reached_by: f32,
    asked_as: Option<u64>,
}

impl Sheltered {
    pub fn read(value: &Value) -> Option<Self> {
        let reached_by = value
            .as_float()
            .filter(|share| (0.0..=1.0).contains(share))? as f32;

        Some(Self {
            reached_by: Some(reached_by),
            is_to_be_reached_by: reached_by,
            asked_as: None,
        })
    }

    pub fn written(&self) -> Option<Value> {
        self.reached_by.map(|share| Value::Float(f64::from(share)))
    }

    pub fn share_of_the_wind(&self) -> Option<f64> {
        self.reached_by.map(f64::from)
    }

    fn is_told(&mut self, asked_as: u64, reaches: impl FnOnce() -> f32) {
        if self.asked_as != Some(asked_as) {
            self.asked_as = Some(asked_as);
            self.is_to_be_reached_by = reaches();
        }
    }

    fn eases(&mut self) {
        let by = STEP.as_secs_f32() / SECONDS_TO_COME_INTO_THE_WIND;

        if self.asked_as.is_some() {
            self.reached_by = Some(self.reached_by.map_or(self.is_to_be_reached_by, |share| {
                share + (self.is_to_be_reached_by - share).clamp(-by, by)
            }));
        }
    }
}

fn who_is_blown(world: &mut World) -> Vec<Entity> {
    let mut cloths = world.query_filtered::<(Entity, &Hangs, &Cloth), Without<Afar>>();
    let mut cables = world.query_filtered::<(Entity, &Slung), Without<Afar>>();
    let mut figures = world.query_filtered::<Entity, With<Limbs>>();
    let mut swinging = world
        .query_filtered::<(Entity, &Swings), (Without<Limbs>, Without<Blown>, Without<Afar>)>();
    let mut bodies = world.query_filtered::<Entity, (With<Blown>, Without<Afar>)>();

    cloths
        .iter(world)
        .filter(|(_, hangs, cloth)| cloth.drag > 0.0 && hangs.feels_the_wind())
        .map(|(entity, ..)| entity)
        .chain(
            cables
                .iter(world)
                .filter(|(_, slung)| slung.feels_the_wind())
                .map(|(entity, _)| entity),
        )
        .chain(figures.iter(world))
        .chain(bodies.iter(world))
        .chain(
            swinging
                .iter(world)
                .filter(|(_, swings)| swings.feels_the_wind())
                .map(|(entity, _)| entity),
        )
        .collect()
}

fn whose_turn_it_is(world: &World, blown: &[Entity], most: usize) -> Vec<Entity> {
    let turns = blown.len().div_ceil(most);

    if turns <= 1 {
        return blown.to_vec();
    }

    let mut in_order: Vec<(Option<&Id>, Entity)> = blown
        .iter()
        .map(|entity| (world.get::<Id>(*entity), *entity))
        .collect();

    in_order.sort_unstable();

    let turn = (world.resource::<Clock>().steps % turns as u64) as usize;

    in_order
        .into_iter()
        .skip(turn)
        .step_by(turns)
        .map(|(_, entity)| entity)
        .collect()
}

fn where_it_is_blown(world: &World, entity: Entity) -> Option<DVec3> {
    let number = (world.resource::<Clock>().steps + 1) as f64;

    match world.get::<Hangs>(entity) {
        Some(hangs) => hangs.middle_at(world, number),
        None if world.get::<Blown>(entity).is_some() => middle_of_a_body(world, entity),
        None => match world.get::<Limbs>(entity) {
            Some(limbs) => limbs.middle(),
            None if world.get::<Slung>(entity).is_some() => Slung::middle_of(world, entity),
            None => world.get::<Swings>(entity)?.middle_of(world, entity),
        },
    }
}

fn looked_for_at(
    world: &World,
    (entity, at, wind): (Entity, DVec3, DVec3),
    mut sheltered: Sheltered,
    walls: &Walls,
    grown: &[Windbreak],
) -> Sheltered {
    walls.beside(world, entity, grown, |unsolid| {
        let upwind = world.resource::<Physics>().upwind_of(at, wind, unsolid);

        sheltered.is_told(upwind.as_it_was(), || {
            upwind.share_of_the_wind_that_reaches()
        });
    });

    sheltered
}

fn nothing_is_sheltered(world: &mut World) {
    let mut sheltered = world.query_filtered::<Entity, With<Sheltered>>();
    let mut along = world.query_filtered::<Entity, With<ShelteredAlong>>();

    for entity in sheltered.iter(world).collect::<Vec<_>>() {
        world.entity_mut(entity).remove::<Sheltered>();
    }

    for entity in along.iter(world).collect::<Vec<_>>() {
        world.entity_mut(entity).remove::<ShelteredAlong>();
    }
}

pub fn shelter_is_looked_for(world: &mut World) {
    let wind = wind_of(world);

    if wind == DVec3::ZERO {
        nothing_is_sheltered(world);

        return;
    }

    let blown = who_is_blown(world);

    let _looks = span("look for shelter");
    let mut walls = world.remove_resource::<Walls>().unwrap_or_default();

    walls.follows(world);

    let grown = all_that_grows(world);

    for entity in whose_turn_it_is(world, &blown, MOST_ASKED_IN_A_STEP) {
        let Some(at) = where_it_is_blown(world, entity) else {
            continue;
        };

        let was = world.get::<Sheltered>(entity).copied().unwrap_or_default();
        let sheltered = looked_for_at(world, (entity, at, wind), was, &walls, &grown);

        world.entity_mut(entity).insert(sheltered);
    }

    wires_are_looked_for(world, wind, &walls, &grown);
    world.insert_resource(walls);

    for entity in blown {
        if let Some(mut sheltered) = world.get_mut::<Sheltered>(entity) {
            sheltered.eases();
        }
    }
}

#[cfg(test)]
mod tests;
