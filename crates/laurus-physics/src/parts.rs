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

const METRES: Kind = Kind::number(0.01, 1000.0, "m");
const KILOGRAMS: Kind = Kind::number(1e-4, 1e9, "kg");
const DENSITY: Kind = Kind::number(1e-3, 1e6, "kg/m³");
const A_SECOND: Kind = Kind::number(0.0, 1000.0, "1/s");

laurus_scene::part! {
    "solid" => Solid {
        shape: String = BOX.to_owned(), Kind::OneOf(&[BOX, BALL, CAPSULE, CYLINDER, HULL, MESH]);
        size: [f64; 3] = [1.0; 3], Kind::Size;
        friction: f32 = 0.7, Kind::number(0.0, 100.0, "");
        bounce: f32 = 0.0, Kind::number(0.0, 1.0, "");
        density: f32 = 700.0, DENSITY;
        lets_through: bool = false, Kind::Flag;
        is_climbed: bool = false, Kind::Flag;
        layer: String = String::new(), Kind::Text;
        passes: String = String::new(), Kind::Text;
        sounds_like: String = Sounds::Stone.name().to_owned(), Kind::OneOf(&Sounds::NAMES);
    }
}

laurus_scene::part! {
    "body" => Body {
        moves: String = LOOSE.to_owned(), Kind::OneOf(&[LOOSE, LED]);
        kilograms: Option<f32> = None, KILOGRAMS;
        gravity: f32 = 1.0, Kind::number(-100.0, 100.0, "×");
        drag: f32 = 0.0, A_SECOND;
        spin_drag: f32 = 0.1, A_SECOND;
    }
}

laurus_scene::part! {
    "walker" => Walker {
        height: f32 = 1.8, METRES;
        width: f32 = 0.5, METRES;
        step: f32 = 0.35, Kind::number(0.0, 100.0, "m");
        slope: f32 = 50.0, Kind::number(0.0, 89.0, "°");
        kilograms: f32 = 80.0, KILOGRAMS;
        density: f32 = 850.0, DENSITY;
        crouched: f32 = 1.1, METRES;
        crouches: bool = false, Kind::Flag;
        is_low: bool = false, Kind::Flag;
        layer: String = String::new(), Kind::Text;
        passes: String = String::new(), Kind::Text;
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

    pub fn cast(&self) -> Option<Cast> {
        match self.shape() {
            Shape::Cast(cast) => Some(cast),
            _ => None,
        }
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
}
