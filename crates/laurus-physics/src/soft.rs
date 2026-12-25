mod innards;
mod lump;
mod meeting;
mod step;

use laurus_scene::Kind;

pub(crate) use self::step::SoftlyTouched;
pub use self::{
    innards::{
        FINEST_LATTICE, Hollow, Innards, MOST_CORNERS_OF_A_SOFT_ONE, MOST_NODES_OF_A_SOFT_ONE,
    },
    lump::{Crumpled, Feel},
    step::{LiesSoft, MOST_NODES_OF_ALL_SOFT_ONES, Softened, soft_ones_give, stays_stiff_beside},
};

laurus_scene::part! {
    "soft" => Soft says "Makes the model beside it soft, as jelly, a cushion or a tyre is: it gives where it is pressed, bulges and springs back, lies on what is solid, and is held by the pins below it." {
        stiff: f32 = 0.4, Kind::number(0.0, 1.0, ""), "How hard it is to press, from 0 for jelly to 1 for the rubber of a tyre.";
        weighs: f32 = 300.0, Kind::number(1.0, 1e5, "kg/m³"), "How heavy it is for its size, in kilograms a cubic metre.";
        settles: f32 = 0.5, Kind::number(0.0, 1.0, ""), "How soon it is still after a push, from 0, which quivers for long, to 1, which hardly does.";
        fine: u32 = 4, Kind::number(1.0, 24.0, ""), "How many cells its longest side is divided into, each of which gives by itself; more bend more finely and cost more.";
        friction: f32 = 0.6, Kind::number(0.0, 100.0, ""), "How well it grips what it lies on; 0 is ice.";
        layer: String = String::new(), Kind::Text, "The name of the layer it is on.";
        passes: String = String::new(), Kind::Text, "The layers it goes through, named with commas between.";
        meets_soft: bool = true, Kind::Flag, "Whether it is kept from going through others that are soft and meet them as well.";
    },
    shown: {
        "" [stiff as "Stiffness", weighs as "Weight" in 0.0 .. 2000.0, settles as "Settles", fine as "Cells across" in 1.0 .. 12.0]
        "Contact" [friction in 0.0 .. 2.0, layer, passes as "Goes through", meets_soft as "Meets other soft ones"]
    }
}

impl Soft {
    pub fn feel(&self) -> Feel {
        Feel {
            stiff: self.stiff,
            weighs: self.weighs,
            settles: self.settles,
            friction: self.friction,
        }
    }
}
