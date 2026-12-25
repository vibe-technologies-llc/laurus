use bevy_ecs::{entity::Entity, world::World};
use glam::{DVec3, FloatExt as _};
use laurus_audio::Parted;
use laurus_physics::lowest_and_highest_of_what_carries;

use super::{PlayedBy, engine::Engine, share};
use crate::{acoustics::Medium, depths::Depths};

const EITHER: &str = "either";
const AIR: &str = "air";
const WATER: &str = "water";
pub const SIDES: [&str; 3] = [EITHER, AIR, WATER];

const COMES_THROUGH_WITHIN: f64 = 0.5;
const EARS_ARE_FLOODED_OVER: f64 = 0.12;
const AS_GOOD_AS_THERE: f32 = 1e-3;
const SECONDS_A_SIDE_LEFT_IS_STILL_CAPTIONED: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stands {
    WhereItIs,
    Nowhere,
    InTheAir,
    InTheWater,
    OnTheFace,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sided {
    in_the_air: f32,
    in_the_water: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Flooded {
    are_under: bool,
    share: Option<f32>,
    seconds_since_in_the_air: f64,
    seconds_since_in_the_water: f64,
}

fn glides(was: f32, is: f32, by: f32) -> f32 {
    let next = was.lerp(is, by);

    if (is - next).abs() < AS_GOOD_AS_THERE {
        is
    } else {
        next
    }
}

impl Stands {
    pub fn of_all_around(named: &str) -> Self {
        match named {
            AIR => Self::InTheAir,
            WATER => Self::InTheWater,
            _ => Self::Nowhere,
        }
    }
}

impl Sided {
    const IN_THE_AIR: Self = Self {
        in_the_air: 1.0,
        in_the_water: 0.0,
    };
    const ON_BOTH: Self = Self {
        in_the_air: 1.0,
        in_the_water: 1.0,
    };

    pub fn of(
        world: &World,
        depths: &Depths,
        (of, stands): (Entity, Stands),
        (at, across): (DVec3, f32),
    ) -> Option<Self> {
        match stands {
            Stands::Nowhere => None,
            Stands::InTheAir => Some(Self::IN_THE_AIR),
            Stands::InTheWater | Stands::OnTheFace => Some(Self::ON_BOTH),
            Stands::WhereItIs if depths.are_none() => Some(Self::IN_THE_AIR),

            Stands::WhereItIs => {
                let within = (f64::from(across) / 2.0).max(COMES_THROUGH_WITHIN);

                Some(Self::by_its_place(world, depths, of, (at, within)))
            }
        }
    }

    fn by_its_place(
        world: &World,
        depths: &Depths,
        of: Entity,
        (at, within): (DVec3, f64),
    ) -> Self {
        let carried = || {
            let by = world.get::<PlayedBy>(of).map_or(of, |by| by.0);

            lowest_and_highest_of_what_carries(world, by).unwrap_or([at.y; 2])
        };
        let shakes_what_carries_it = world.get::<Engine>(of).is_some();

        let lowest = if shakes_what_carries_it {
            carried()[0].min(at.y)
        } else {
            at.y
        };

        let Some(face) = depths.face_no_lower_than(world, at, at.y - lowest + within) else {
            return Self::IN_THE_AIR;
        };
        let highest = if at.y < face || shakes_what_carries_it {
            carried()[1].max(at.y)
        } else {
            at.y
        };

        let comes_through =
            |metres_short_of_it: f64| (1.0 - metres_short_of_it / within).clamp(0.0, 1.0) as f32;

        Self {
            in_the_air: comes_through(face - highest),
            in_the_water: comes_through(lowest - face),
        }
    }

    pub fn medium_to(self, ears_are_under: bool) -> Medium {
        if ears_are_under && self.in_the_water >= 0.5 {
            Medium::Water
        } else {
            Medium::Air
        }
    }

    pub fn decibels_lost_to(self, ears_are_under: bool) -> f32 {
        Parted {
            ears_under: if ears_are_under { 1.0 } else { 0.0 },
            in_the_air: self.in_the_air,
            in_the_water: self.in_the_water,
        }
        .decibels_lost()
    }

    pub fn glides_toward(self, is: Self, passed: f64) -> Self {
        let by = share(passed, EARS_ARE_FLOODED_OVER) as f32;

        Self {
            in_the_air: glides(self.in_the_air, is.in_the_air, by),
            in_the_water: glides(self.in_the_water, is.in_the_water, by),
        }
    }
}

impl Flooded {
    pub fn follows(&mut self, are_under: bool, passed: f64) {
        let is = if are_under { 1.0 } else { 0.0 };
        let by = share(passed, EARS_ARE_FLOODED_OVER) as f32;
        let has_followed = self.share.is_some();
        let since = |was: f64, is_there: bool| match (is_there, has_followed) {
            (true, _) => 0.0,
            (false, true) => was + passed,
            (false, false) => f64::INFINITY,
        };

        self.seconds_since_in_the_air = since(self.seconds_since_in_the_air, !are_under);
        self.seconds_since_in_the_water = since(self.seconds_since_in_the_water, are_under);

        self.are_under = are_under;
        self.share = Some(self.share.map_or(is, |was| glides(was, is, by)));
    }

    pub fn share(&self) -> f32 {
        self.share.unwrap_or_default()
    }

    pub const fn medium(&self) -> Medium {
        if self.are_under {
            Medium::Water
        } else {
            Medium::Air
        }
    }

    pub fn medium_between(&self, sided: Option<Sided>) -> Medium {
        sided.map_or(Medium::Air, |sided| sided.medium_to(self.are_under))
    }

    pub fn decibels_lost_to_captions(&self, sided: Sided) -> f32 {
        [
            (self.seconds_since_in_the_air, false),
            (self.seconds_since_in_the_water, true),
        ]
        .into_iter()
        .filter(|(since, _)| *since < SECONDS_A_SIDE_LEFT_IS_STILL_CAPTIONED)
        .map(|(_, are_under)| sided.decibels_lost_to(are_under))
        .reduce(f32::min)
        .unwrap_or_default()
    }

    pub fn parts(&self, sided: Sided) -> Parted {
        Parted {
            ears_under: self.share(),
            in_the_air: sided.in_the_air,
            in_the_water: sided.in_the_water,
        }
    }
}
