use bevy_ecs::{component::Component, entity::Entity, world::World};
use glam::DVec3;
use laurus_scene::Kind;

use crate::{
    form::Cuts,
    limbs::{Blow, Pressed, pressed_by},
};

const BLOW: Kind = Kind::number(0.0, 1e9, "N·s");
const METRES: Kind = Kind::number(0.0, 1000.0, "m");
const SECONDS: Kind = Kind::number(0.0, 3600.0, "s");
const PIECES: Kind = Kind::number(2.0, 128.0, "");
const ANY_NUMBER: Kind = Kind::number(0.0, u32::MAX as f64, "");

laurus_scene::part! {
    "breaks" => Breaks says "Breaks the model of its entity into pieces where it is struck hard enough." {
        struck_over: f32 = 60.0, BLOW, "How hard a blow breaks it, in newton-seconds.";
        pieces: u32 = 24, PIECES, "How many pieces it is cut into beforehand.";
        seed: u32 = 1, ANY_NUMBER, "Which of the ways it may be cut into so many it is cut.";
        inside: [f32; 3] = [0.32, 0.3, 0.28], Kind::Colour, "The colour of the faces it breaks along, unless light goes through it.";
        reaches: f32 = 0.6, METRES, "How far around a blow it only just gives way to pieces come loose, in metres; a harder one reaches further.";
        holds_below: f32 = 0.0, METRES, "How high above its foot its pieces hold to where they stand, in metres; at 0 none do, and all of it falls.";
        goes_after: f32 = 30.0, SECONDS, "How many seconds after a piece came loose it goes; 0 leaves it lying.";
        is_broken: bool = false, Kind::Flag, "Whether it broke.";
    },
    shown: {
        "" [struck_over as "Breaks over" in 0.0 .. 1000.0, pieces in 2.0 .. 100.0, inside as "Colour inside", seed]
        "Pieces" [reaches as "Come loose in" in 0.0 .. 3.0, holds_below as "Holds below" in 0.0 .. 3.0, goes_after as "Gone after" in 0.0 .. 60.0]
        "Now" folded [is_broken as "Is broken"]
    }
}

laurus_scene::part! {
    "shard" => Shard says "One of the pieces of what broke above it, wearing its part of the same model." {
        number: u32 = 0, ANY_NUMBER, "Which of the pieces it is.";
        pieces: u32 = 24, PIECES, "How many pieces the model was cut into.";
        seed: u32 = 1, ANY_NUMBER, "Which way it was cut.";
        inside: [f32; 3] = [0.32, 0.3, 0.28], Kind::Colour, "The colour of the faces it broke along.";
        loose_since: Option<f64> = None, Kind::number(0.0, 1e12, "s"), "The second of the game it came loose in, or nothing while it stands.";
        goes_at: Option<f64> = None, Kind::number(0.0, 1e12, "s"), "The second of the game it goes in, or nothing while it stays.";
    }
}

impl Breaks {
    pub const fn cuts(&self) -> Cuts {
        Cuts {
            pieces: self.pieces,
            seed: self.seed,
        }
    }
}

impl Shard {
    pub const fn cuts(&self) -> Cuts {
        Cuts {
            pieces: self.pieces,
            seed: self.seed,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Component)]
pub struct Borne(DVec3);

pub fn jolted(world: &mut World, entity: Entity) -> Option<Pressed> {
    let pressed = pressed_by(world, entity, |_| true);
    let now = pressed.map_or(DVec3::ZERO, |pressed| pressed.blow.impulse);

    let was = world.get::<Borne>(entity).copied();

    if was != Some(Borne(now)) {
        world.entity_mut(entity).insert(Borne(now));
    }

    let Borne(was) = was?;

    pressed
        .filter(|pressed| pressed.blow.impulse.length() > was.length())
        .map(|pressed| Pressed {
            blow: Blow {
                impulse: now - was,
                ..pressed.blow
            },
            ..pressed
        })
}
