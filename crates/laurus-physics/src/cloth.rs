mod air;
mod catenary;
mod crossed;
mod hung;
mod met;
#[cfg(test)]
mod tests;
mod upon;
mod weave;

use laurus_scene::Kind;

pub(crate) use self::met::{Meets, Spanned};
pub use self::{
    air::{Blowing, Gusts},
    catenary::Catenary,
    hung::{
        Around, Grasp, Hanging, HeldByHands, Holds, Hung, RopePiece, Still, Strung, Wears,
        go_on_together,
    },
    met::{Capsule, Nearby},
    weave::{MOST_CORNERS_OF_A_CLOTH, Unwoven, Weave},
};

laurus_scene::part! {
    "cloth" => Cloth says "Makes the model beside it a cloth, which hangs by the pins below it, is blown by the wind and meets what is solid." {
        weighs: f32 = 0.25, Kind::number(0.01, 100.0, "kg/m²"), "How heavy it is, in kilograms a square metre.";
        stiff: f32 = 0.15, Kind::number(0.0, 1.0, ""), "How hard it is to fold, from 0 for silk to 1 for card.";
        drag: f32 = 1.0, Kind::number(0.0, 10.0, "×"), "How many times as strongly the air holds it as it does a plain weave.";
        thick: f32 = 0.02, Kind::number(0.0, 1.0, "m"), "How far it is kept from what it lies on, in metres.";
        friction: f32 = 0.6, Kind::number(0.0, 100.0, ""), "How well it grips what it lies on; 0 is ice.";
        passes: String = String::new(), Kind::Text, "The layers it goes through, named with commas between.";
        meets_itself: bool = false, Kind::Flag, "Whether it is kept from going through itself where it folds.";
        meets_cloths: bool = false, Kind::Flag, "Whether it is kept from going through other cloths, and through cables that meet cables; those that meet cloths as well give way to it.";
    },
    shown: {
        "" [weighs as "Weight" in 0.0 .. 2.0, stiff as "Stiffness", drag as "Air drag" in 0.0 .. 4.0]
        "Contact" [thick as "Thickness" in 0.0 .. 0.1, friction in 0.0 .. 2.0, passes as "Goes through", meets_itself as "Meets itself", meets_cloths as "Meets cloths"]
    }
}

laurus_scene::part! {
    "pin" => Pin says "Holds some corners of the cloth above it, or some of the inside of the soft model above it, where its own entity stands, or at a joint of the figure a cloth hangs from." {
        at: [f64; 3] = [0.0; 3], Kind::Place, "The middle of what it holds, in the model above it as that was made, in metres.";
        size: [f64; 3] = [0.1; 3], Kind::Size, "How far what it holds goes across each way, in metres.";
        joint: String = String::new(), Kind::Text, "The joint the corners of a cloth go with, of the nearest figure above, or none to go with this entity.";
    },
    shown: {
        "" [at as "Position", size, joint]
    }
}

impl Cloth {
    pub fn wears(&self, scale: f32) -> Wears {
        Wears {
            weighs: self.weighs,
            stiff: self.stiff,
            drag: self.drag,
            thick: self.thick * scale,
            friction: self.friction,
            meets_itself: self.meets_itself,
            meets_cloths: self.meets_cloths,
            meets_cables: false,
        }
    }
}
