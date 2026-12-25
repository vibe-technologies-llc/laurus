mod crossed;
mod held;
mod leaning;
mod parting;
mod shown;
mod slung;
mod spans;
mod tube;

use std::f32::consts::PI;

use bevy_ecs::{entity::Entity, world::World};
use glam::DVec3;
use laurus_physics::Wears;
use laurus_scene::{self as scene, Kind};

pub use self::{
    crossed::{all_that_cross_take_what_is_due, what_crosses_goes_on},
    held::{hangs_to_be_climbed, ropes_to_climb_are_known},
    parting::{VERBS, parted_ropes_let_go},
    shown::Cables,
    slung::{Slung, SlungAs, cables_feel_a_step, cables_hang, ropes_to_climb},
    spans::{Span, spans_of},
};
use crate::motion::stands_now;

const MILLIMETRES_IN_A_METRE: f32 = 1000.0;
const HOW_STRONGLY_AIR_HOLDS_A_ROUND: f32 = 1.1;

scene::part! {
    "cable" => Cable says "A rope, a cable or a wire that hangs by its length and is drawn as a round. Beside a rope it is drawn from that joint to what hangs from it; otherwise it goes from its own place, or through the points right below its entity, to the entity it says." {
        to: String = String::new(), Kind::Entity, "The entity it goes to; nothing ends it at its last point, or lets it hang by one end from its own place.";
        length: Option<f32> = None, Kind::number(0.0, 1e4, "m"), "How long it is in all, in metres; nothing takes the length of the rope beside it, or a fiftieth more than the way it goes.";
        thick: f32 = 20.0, Kind::number(0.1, 5000.0, "mm"), "How thick it is, in millimetres.";
        meets_solids: bool = false, Kind::Flag, "Whether it swings by itself and lies over what is solid, worked out step by step; otherwise it only hangs and leans with the wind, for next to nothing.";
        meets_itself: bool = false, Kind::Flag, "Whether it is kept from going through itself, so that it falls in coils and heaps, where it meets what is solid.";
        meets_cables: bool = false, Kind::Flag, "Whether it is kept from going through other cables, and through cloths that meet cloths, where it meets what is solid; those that meet cables as well give way to it.";
        weighs: f32 = 0.3, Kind::number(1e-3, 1000.0, "kg/m"), "How heavy it is, in kilograms a metre.";
        drag: f32 = 1.0, Kind::number(0.0, 10.0, "×"), "How many times as strongly the wind takes it as it does a bare round of its thickness.";
        stiff: f32 = 0.1, Kind::number(0.0, 1.0, ""), "How hard it is to bend, from 0 for string to 1 for wire, where it meets what is solid.";
        friction: f32 = 0.6, Kind::number(0.0, 100.0, ""), "How well it grips what it lies on; 0 is ice.";
        passes: String = String::new(), Kind::Text, "The layers it goes through, named with commas between.";
        material: String = String::new(), Kind::Text, "The material of the project's own it wears.";
        covers: f32 = 0.25, Kind::number(1e-3, 1e4, "m"), "How many metres along it one time of the material's pictures covers.";
        parted: Option<f32> = None, Kind::number(-1e4, 1e4, "m"), "Where it is cut, in metres along it from its beginning, each half hanging by its own end; nothing is whole.";
        is_climbed: bool = false, Kind::Flag, "Whether a walker who comes to it takes hold of it, climbs it and swings from it, where it hangs by its beginning alone.";
    },
    shown: {
        "" [
            to as "Goes to",
            length in 0.0 .. 50.0,
            thick as "Thickness" in 1.0 .. 100.0,
            weighs as "Weight" in 0.01 .. 5.0,
            drag as "Air drag" in 0.0 .. 4.0,
        ]
        "Cut" [
            parted as "Parted at" in 0.0 .. 50.0,
        ]
        "Contact" [
            meets_solids as "Meets solids",
            meets_itself as "Meets itself",
            meets_cables as "Meets cables and cloths",
            stiff as "Stiffness",
            friction in 0.0 .. 2.0,
            passes as "Goes through",
            is_climbed as "Can be climbed",
        ]
        "Look" [
            material,
            covers as "Picture size" in 0.05 .. 5.0,
        ]
    }
}

impl Cable {
    pub fn metres_thick(&self, scale: f32) -> f32 {
        self.thick / MILLIMETRES_IN_A_METRE * scale
    }

    pub fn wears(&self, scale: f32) -> Wears {
        Wears {
            weighs: self.weighs,
            stiff: self.stiff,
            drag: self.drag * HOW_STRONGLY_AIR_HOLDS_A_ROUND * self.metres_thick(scale),
            thick: self.metres_thick(scale) * 0.5,
            friction: self.friction,
            meets_itself: self.meets_solids && self.meets_itself,
            meets_cloths: false,
            meets_cables: self.meets_solids && self.meets_cables,
        }
    }

    pub fn times_round(&self) -> f32 {
        self.metres_thick(1.0) * PI / self.covers
    }
}

pub fn way_of(world: &World, entity: Entity) -> Vec<Vec<DVec3>> {
    spans_of(world, entity, |entity| stands_now(world, entity))
        .iter()
        .map(Span::way)
        .collect()
}

#[cfg(test)]
mod tests;
