use std::sync::LazyLock;

use bevy_ecs::{
    component::Component,
    entity::Entity,
    query::{Or, With},
    world::World,
};
use laurus_scene::Kind;
use rapier3d_f64::prelude::SharedShape;

use crate::{form::Cast, sounds::Sounds};

const BOX: &str = "box";
const BALL: &str = "ball";
const CAPSULE: &str = "capsule";
const CYLINDER: &str = "cylinder";
const HULL: &str = "hull";
const MESH: &str = "mesh";

const LOOSE: &str = "loose";
const LED: &str = "led";

const NO_AXIS: &str = "none";
const SETS_OF_AXES: [&str; 8] = [NO_AXIS, "x", "y", "z", "xy", "xz", "yz", "xyz"];

const METRES: Kind = Kind::number(0.01, 1000.0, "m");
const KILOGRAMS: Kind = Kind::number(1e-4, 1e9, "kg");
const DENSITY: Kind = Kind::number(1e-3, 1e6, "kg/m³");
const A_SECOND: Kind = Kind::number(0.0, 1000.0, "1/s");
const SECONDS: Kind = Kind::number(0.0, 60.0, "s");
const METRES_OR_NONE: Kind = Kind::number(0.0, 100.0, "m");

static UNSAID: LazyLock<Solid> = LazyLock::new(Solid::default);

#[derive(Clone, Copy, Debug, Default, Component)]
pub struct SolidByItself;

pub type IsSolid = Or<(With<Solid>, With<SolidByItself>)>;

laurus_scene::part! {
    "solid" => Solid says "What a thing is made of to the touch, which stands still unless a body moves it." {
        shape: String = BOX.to_owned(), Kind::OneOf(&[BOX, BALL, CAPSULE, CYLINDER, HULL, MESH]), "Its shape: box, ball, capsule, cylinder, or the hull or the mesh of its own model, tiles or flat shape.";
        size: [f64; 3] = [1.0; 3], Kind::Size, "How far it goes across each way, in metres.";
        friction: f32 = 0.7, Kind::number(0.0, 100.0, ""), "How well it grips what slides over it; 0 is ice.";
        bounce: f32 = 0.0, Kind::number(0.0, 1.0, ""), "How much of a fall it gives back, from 0 to 1.";
        density: f32 = 700.0, DENSITY, "How heavy it is for its size, in kilograms a cubic metre, where its body says no weight.";
        lets_through: bool = false, Kind::Flag, "Whether it stops nothing and only tells who is in it.";
        is_climbed: bool = false, Kind::Flag, "Whether one that walks into it climbs it, as a ladder. In a flat scene one that lets through is climbed in front of.";
        is_a_platform: bool = false, Kind::Flag, "Whether one leaps up through it and stands on it, and drops through it by leaping crouched or with a wish down.";
        layer: String = String::new(), Kind::Text, "The name of the layer it is on.";
        passes: String = String::new(), Kind::Text, "The layers it goes through, named with commas between.";
        sounds_like: String = Sounds::Stone.name().to_owned(), Kind::OneOf(&Sounds::NAMES), "What it is made of to sound: stone, wood, glass, cloth, metal, earth or water.";
    },
    shown: {
        "" [
            shape,
            size,
        ]
        "Surface" [
            friction in 0.0 .. 2.0,
            bounce,
            density in 0.0 .. 8000.0,
            sounds_like as "Sounds like",
        ]
        "Contact" [
            lets_through as "Lets through",
            is_climbed as "Can be climbed",
            is_a_platform as "Is a platform",
            layer,
            passes as "Goes through",
        ]
    }
}

laurus_scene::part! {
    "body" => Body says "Makes a solid move: loose, by what pushes it, or led, by the game." {
        moves: String = LOOSE.to_owned(), Kind::OneOf(&[LOOSE, LED]), "Whether it is loose, pushed by what meets it, or led by the game, which shoves what it meets.";
        kilograms: Option<f32> = None, KILOGRAMS, "How heavy it is, in kilograms; nothing weighs what its solids' density says.";
        gravity: f32 = 1.0, Kind::number(-100.0, 100.0, "×"), "How many times as strongly it falls as other things do.";
        drag: f32 = 0.0, A_SECOND, "How fast it loses speed as it goes, a share every second.";
        spin_drag: f32 = 0.1, A_SECOND, "How fast it loses spin as it turns, a share every second.";
        blown: f32 = 0.0, Kind::number(0.0, 100.0, "×"), "How much of the scene's wind it catches: 1 is what a blunt thing of its size does, more what is spread as a sail, and 0 none.";
        kept_from_moving: String = NO_AXIS.to_owned(), Kind::OneOf(&SETS_OF_AXES), "Which of the world's axes a loose body does not move along.";
        kept_from_turning: String = NO_AXIS.to_owned(), Kind::OneOf(&SETS_OF_AXES), "Which of the world's axes a loose body does not turn about.";
        heavy_at: Option<[f32; 3]> = None, Kind::Place, "Where the middle of its mass lies, in metres from its place in its own axes; nothing is where its solids have it.";
        hard_to_turn: f32 = 1.0, Kind::number(0.01, 100.0, "×"), "How many times as hard to turn it is as its solids make it.";
    },
    shown: {
        "" [
            moves,
            kilograms as "Mass",
            gravity in -2.0 .. 2.0,
            drag in 0.0 .. 5.0,
            spin_drag as "Spin drag" in 0.0 .. 5.0,
            blown as "Caught by wind" in 0.0 .. 4.0,
        ]
        "Balance" [
            heavy_at as "Heavy at",
            hard_to_turn as "Hard to turn" in 0.1 .. 10.0,
        ]
        "Kept still" [
            kept_from_moving as "Moving along",
            kept_from_turning as "Turning about",
        ]
    }
}

laurus_scene::part! {
    "walker" => Walker says "Someone who stands upright on their feet where their place is, and is led by a person or a script." {
        height: f32 = 1.8, METRES, "How tall they stand, in metres.";
        width: f32 = 0.5, METRES, "How wide they are, in metres.";
        step: f32 = 0.35, Kind::number(0.0, 100.0, "m"), "The highest edge they step up on, in metres.";
        slope: f32 = 50.0, Kind::number(0.0, 89.0, "°"), "The steepest ground they can walk up, in degrees.";
        kilograms: f32 = 80.0, KILOGRAMS, "How heavy they are, in kilograms.";
        density: f32 = 850.0, DENSITY, "How heavy they are for their size, in kilograms a cubic metre, which says whether they float.";
        crouched: f32 = 1.1, METRES, "How tall they stand crouched, in metres.";
        crouches: bool = false, Kind::Flag, "Whether they are asked to crouch.";
        is_low: bool = false, Kind::Flag, "Whether they are crouched now.";
        lets_by: bool = false, Kind::Flag, "Whether they stand back now in a flat scene seen from the side, so that whoever walks goes by them.";
        gravity: f32 = 1.0, Kind::number(0.0, 100.0, "×"), "How many times as strongly they fall as other things do.";
        gathers: f32 = 0.08, SECONDS, "How many seconds they take to come most of the way to the pace they are asked to go at, or to a stop.";
        keeps: f32 = 0.0, SECONDS, "How many seconds speed beyond what they are asked to go at takes to fall away; 0 loses it at once.";
        leaps_late: f32 = 0.0, SECONDS, "How many seconds after running off an edge they can still leap.";
        leaps_early: f32 = 0.0, SECONDS, "How many seconds a leap asked for in the air is remembered, so it is made on landing.";
        slides: f32 = 0.0, SECONDS, "How many seconds the speed of a slide takes to fall away, begun by crouching at a run; 0 never slides.";
        vaults: f32 = 0.0, METRES_OR_NONE, "The highest thing they go over at a run without a leap, in metres; 0 never vaults.";
        reaches: f32 = 0.0, METRES_OR_NONE, "The highest edge their hands take hold of from the air, in metres above their feet; 0 takes none.";
        runs_on_walls: f32 = 0.0, SECONDS, "How many seconds they run along a wall they leap beside; 0 never does.";
        kicks_off: f32 = 0.0, Kind::number(0.0, 100.0, "m/s"), "How fast a leap pushes them away from a wall they are at in the air, in metres a second; 0 never does.";
        layer: String = String::new(), Kind::Text, "The name of the layer they are on.";
        passes: String = String::new(), Kind::Text, "The layers they go through, named with commas between.";
    },
    shown: {
        "" [
            height,
            width,
            crouched as "Crouch height",
            kilograms as "Mass",
            density in 0.0 .. 2000.0,
        ]
        "Ground" [
            step as "Step up" in 0.0 .. 1.0,
            slope as "Steepest slope",
            gathers as "Gathers pace" in 0.0 .. 1.0,
            keeps as "Keeps speed" in 0.0 .. 3.0,
            slides in 0.0 .. 3.0,
        ]
        "Air" [
            gravity in 0.0 .. 3.0,
            leaps_late as "Leaps late" in 0.0 .. 0.5,
            leaps_early as "Leaps early" in 0.0 .. 0.5,
        ]
        "Agility" [
            vaults as "Vaults up to",
            reaches as "Grabs up to",
            runs_on_walls as "Runs on walls" in 0.0 .. 3.0,
            kicks_off as "Kicks off walls" in 0.0 .. 10.0,
        ]
        "Contact" [
            layer,
            passes as "Goes through",
        ]
        "Now" folded [
            crouches,
            is_low as "Is crouched",
            lets_by as "Stands back",
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Box,
    Ball,
    Capsule,
    Cylinder,
    Cast(Cast),
}

impl Solid {
    pub(crate) fn said_or_not(said: Option<&Self>) -> &Self {
        said.unwrap_or(&UNSAID)
    }

    pub fn of(world: &World, entity: Entity) -> Option<&Self> {
        let entity = world.get_entity(entity).ok()?;

        entity
            .get::<Self>()
            .or_else(|| entity.contains::<SolidByItself>().then_some(&*UNSAID))
    }

    pub fn shape(&self) -> Shape {
        match self.shape.as_str() {
            BALL => Shape::Ball,
            CAPSULE => Shape::Capsule,
            CYLINDER => Shape::Cylinder,
            HULL => Shape::Cast(Cast::Hull),
            MESH => Shape::Cast(Cast::Mesh),
            _ => Shape::Box,
        }
    }

    pub(crate) fn is_hollow(&self) -> bool {
        self.shape() == Shape::Cast(Cast::Mesh)
    }

    pub fn cast(&self) -> Option<Cast> {
        match self.shape() {
            Shape::Cast(cast) => Some(cast),
            _ => None,
        }
    }

    pub fn cast_along(&self) -> Cast {
        self.cast().unwrap_or(Cast::Mesh)
    }
}

impl Walker {
    pub(crate) fn round(&self, height: f64) -> f64 {
        f64::from(self.width).min(height) / 2.0
    }

    pub(crate) fn height(&self, is_low: bool) -> f64 {
        f64::from(if is_low {
            self.crouched.min(self.height)
        } else {
            self.height
        })
    }

    pub(crate) fn seen_from_above(&self) -> SharedShape {
        SharedShape::ball(f64::from(self.width) / 2.0)
    }

    pub(crate) fn capsule(&self) -> SharedShape {
        let height = self.height(self.is_low);
        let round = self.round(height);

        SharedShape::capsule_y(height / 2.0 - round, round)
    }
}

impl Body {
    pub fn is_led(&self) -> bool {
        self.moves == LED
    }

    #[must_use]
    pub fn led(self) -> Self {
        Self {
            moves: LED.to_owned(),
            ..self
        }
    }
}
