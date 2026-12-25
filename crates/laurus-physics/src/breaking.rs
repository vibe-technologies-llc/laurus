use std::collections::BTreeMap;

use bevy_ecs::{component::Component, entity::Entity, hierarchy::ChildOf, world::World};
use glam::DVec3;
use laurus_core::{
    FEWEST_PIECES_OF_A_PIECE, Further, MOST_PIECES_OF_A_PIECE, MOST_TIMES_A_PIECE_BREAKS, Through,
};
use laurus_scene::Kind;
use rapier3d_f64::prelude::ColliderHandle;

use crate::{
    form::Cuts,
    limbs::{Blow, Pressed, pressed_by, pressing_on},
    parts::Body,
    physics::{Embodied, Physics, owner, wide},
};

const BLOW: Kind = Kind::number(0.0, 1e9, "N·s");
const KILOGRAMS: Kind = Kind::number(0.0, 1e9, "kg");
const METRES: Kind = Kind::number(0.0, 1000.0, "m");
const SECONDS: Kind = Kind::number(0.0, 3600.0, "s");
const PIECES: Kind = Kind::number(2.0, 128.0, "");
const TIMES_FURTHER: Kind = Kind::number(0.0, MOST_TIMES_A_PIECE_BREAKS as f64, "");
const PIECES_OF_A_PIECE: Kind = Kind::number(
    FEWEST_PIECES_OF_A_PIECE as f64,
    MOST_PIECES_OF_A_PIECE as f64,
    "",
);
const ANY_NUMBER: Kind = Kind::number(0.0, u32::MAX as f64, "");
const FALLS: &str = "falls";
const GOES_OUT: &str = "goes_out";
const STAYS: &str = "stays";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hangs {
    Falls,
    GoesOut,
    Stays,
}

laurus_scene::part! {
    "breaks" => Breaks says "Breaks the model, the flat shape or the sprite of its entity into pieces where it is struck hard enough." {
        struck_over: f32 = 60.0, BLOW, "How hard a blow breaks it, in newton-seconds.";
        pieces: u32 = 24, PIECES, "How many pieces it is cut into beforehand.";
        seed: u32 = 1, ANY_NUMBER, "Which of the ways it may be cut into so many it is cut.";
        inside: [f32; 3] = [0.32, 0.3, 0.28], Kind::Colour, "The colour of the faces it breaks along, unless light goes through it; nothing flat shows any.";
        reaches: f32 = 0.6, METRES, "How far around a blow it only just gives way to pieces come loose, in metres; a harder one reaches further.";
        holds_below: f32 = 0.0, METRES, "How high above its foot its pieces hold to where they stand, in metres; at 0 none do, and all of it falls.";
        goes_after: f32 = 30.0, SECONDS, "How many seconds after a piece came loose it goes; 0 leaves it lying.";
        further: u32 = 0, TIMES_FURTHER, "How many times more a piece that came loose may break into smaller ones where it is struck hard enough; at 0 none does.";
        further_into: u32 = 5, PIECES_OF_A_PIECE, "How many pieces each piece breaks into.";
        further_over: f32 = 20.0, BLOW, "How hard a blow breaks a piece that came loose, in newton-seconds.";
        tells_over: f32 = 0.0, BLOW, "How hard a loose piece must strike something for scripts to be told, in newton-seconds; at 0 they never are.";
        what_hangs: String = FALLS.to_owned(), Kind::OneOf(&[FALLS, GOES_OUT, STAYS]), "What becomes of the lamps, flames, effects and sounds that hang from a piece as it comes loose: falls, with it and going on; goes_out; or stays, where they were.";
        is_broken: bool = false, Kind::Flag, "Whether it broke.";
        carries_up_to: f32 = 0.0, KILOGRAMS, "How many kilograms it bears before it gives way; at 0 any weight does no harm.";
    },
    shown: {
        "" [struck_over as "Breaks over" in 0.0 .. 1000.0, carries_up_to as "Bears up to" in 0.0 .. 1000.0, pieces in 2.0 .. 100.0, inside as "Colour inside", seed]
        "Pieces" [reaches as "Come loose in" in 0.0 .. 3.0, holds_below as "Holds below" in 0.0 .. 3.0, goes_after as "Gone after" in 0.0 .. 60.0, what_hangs as "What hangs"]
        "Pieces of pieces" [further as "Break again" in 0.0 .. 2.0, further_into as "Each into" in 2.0 .. 8.0, further_over as "Break over" in 0.0 .. 200.0, tells_over as "Told over" in 0.0 .. 200.0]
        "Now" folded [is_broken as "Is broken"]
    }
}

laurus_scene::part! {
    "shard" => Shard says "One of the pieces of what broke above it, wearing its part of the same model, flat shape or sprite." {
        number: u32 = 0, ANY_NUMBER, "Which of the pieces it is.";
        pieces: u32 = 24, PIECES, "How many pieces the whole was cut into.";
        seed: u32 = 1, ANY_NUMBER, "Which way it was cut.";
        inside: [f32; 3] = [0.32, 0.3, 0.28], Kind::Colour, "The colour of the faces it broke along.";
        loose_since: Option<f64> = None, Kind::number(0.0, 1e12, "s"), "The second of the game it came loose in, or nothing while it stands.";
        goes_at: Option<f64> = None, Kind::number(0.0, 1e12, "s"), "The second of the game it goes in, or nothing while it stays.";
        slips_until: Option<f64> = None, Kind::number(0.0, 1e12, "s"), "The second of the game until which it goes past the other pieces, or nothing while it meets them.";
        through: Option<[f32; 3]> = None, Kind::Place, "In a flat scene, the way through the picture in the model's own axes, along which it was cut from front to back, or nothing where it was cut in depth too.";
        further: u32 = 0, TIMES_FURTHER, "How many times the pieces of the whole were cut further.";
        further_into: u32 = 5, PIECES_OF_A_PIECE, "How many pieces each was cut further into.";
    }
}

impl Breaks {
    pub fn cuts(&self, through: Option<Through>) -> Cuts {
        Cuts {
            pieces: self.pieces,
            seed: self.seed,
            through,
            further: Further::of(self.further, self.further_into),
        }
    }

    pub fn hangs(&self) -> Hangs {
        match self.what_hangs.as_str() {
            GOES_OUT => Hangs::GoesOut,
            STAYS => Hangs::Stays,
            _ => Hangs::Falls,
        }
    }
}

impl Shard {
    pub fn cuts(&self) -> Cuts {
        Cuts {
            pieces: self.pieces,
            seed: self.seed,
            through: self.through.and_then(Through::written_as),
            further: Further::of(self.further, self.further_into),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Component)]
pub struct Borne(DVec3);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Striker {
    pub entity: Entity,
    pub kilograms: f64,
    pub velocity: DVec3,
    pub impulse: DVec3,
}

impl Borne {
    pub fn before(self, blow: &Blow) -> Self {
        Self(self.0 - blow.impulse)
    }
}

impl Striker {
    pub fn came_at(&self) -> DVec3 {
        self.velocity + self.impulse / self.kilograms
    }

    pub fn joules_lost(&self) -> f64 {
        0.5 * self.kilograms * (self.came_at().length_squared() - self.velocity.length_squared())
    }
}

pub fn weighs(world: &World, entity: Entity) -> Option<f64> {
    let embodied = world.get::<Embodied>(entity)?;
    let body = world
        .get_resource::<Physics>()?
        .world
        .bodies
        .get(embodied.body)?;

    Some(body.mass()).filter(|kilograms| *kilograms > 0.0 && body.is_dynamic())
}

fn whole_of(world: &World, entity: Entity) -> Option<Entity> {
    world.get::<Shard>(entity)?;

    world.get::<ChildOf>(entity).map(ChildOf::parent)
}

fn is_of_the_same_whole(world: &World, entity: Entity, solid: ColliderHandle) -> bool {
    let other = || world.get_resource::<Physics>()?.owner_of(solid);

    whole_of(world, entity)
        .is_some_and(|whole| other().and_then(|other| whole_of(world, other)) == Some(whole))
}

pub fn strikers_of(world: &World, entity: Entity) -> Vec<Striker> {
    let mut strikers: BTreeMap<Entity, Striker> = BTreeMap::new();

    let pressing = pressing_on(world, entity).unwrap_or_default();

    for pressing in pressing
        .iter()
        .filter(|pressing| !is_of_the_same_whole(world, entity, pressing.solid))
    {
        let Some(body) = pressing.by.filter(|body| body.is_dynamic()) else {
            continue;
        };
        let Some(entity) = owner(body.user_data).filter(|entity| {
            world
                .get::<Body>(*entity)
                .is_some_and(|body| !body.is_led())
        }) else {
            continue;
        };

        strikers
            .entry(entity)
            .or_insert_with(|| Striker {
                entity,
                kilograms: body.mass(),
                velocity: wide(body.linvel()),
                impulse: DVec3::ZERO,
            })
            .impulse += pressing.on_it;
    }

    strikers
        .into_values()
        .filter(|striker| striker.kilograms > 0.0 && striker.impulse.is_finite())
        .collect()
}

pub fn jolted(world: &mut World, entity: Entity) -> Option<Pressed> {
    let pressed = pressed_by(world, entity, |solid| {
        !is_of_the_same_whole(world, entity, solid)
    });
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
