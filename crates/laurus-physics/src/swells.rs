use bevy_ecs::{
    entity::Entity,
    query::With,
    system::{Query, Res, SystemParam},
    world::World,
};
use glam::{DVec2, DVec3, Vec2};
use laurus_core::sea::{
    Lifted, Sea, SeaNow,
    shore::Shoals,
    surf::{Ashore, Over},
};
use laurus_scene::{Clock, Tide, Water, Weather, Whole, Wind, wind_that_blows};

use crate::{
    hanging::{Hanging, Whereabouts},
    shores::Shores,
};

#[derive(SystemParam)]
pub struct Winds<'w, 's> {
    winds: Query<'w, 's, (&'static Wind, Option<&'static Weather>), With<Whole>>,
}

#[derive(SystemParam)]
pub struct Seas<'w, 's> {
    tide: Res<'w, Tide>,
    winds: Winds<'w, 's>,
    waters: Query<'w, 's, &'static Water>,
    shores: Res<'w, Shores>,
}

#[derive(Clone, Copy, Default)]
pub struct Sheet<'a> {
    pub is_there: bool,
    pub swells: Option<Swells<'a>>,
}

#[derive(Clone, Copy)]
pub struct Swells<'a> {
    sea: &'a SeaNow,
    over: Over<'a>,
}

impl Winds<'_, '_> {
    fn that_blows(&self) -> Option<Wind> {
        self.winds
            .iter()
            .next()
            .map(|(wind, weather)| wind.led_by(weather))
    }

    fn sea(&self) -> Sea {
        sea_of(self.that_blows().as_ref())
    }

    pub fn blow(&self) -> bool {
        self.that_blows().is_some_and(|wind| wind.speed > 0.0)
    }
}

impl Seas<'_, '_> {
    pub fn now(&self) -> SeaNow {
        self.winds.sea().at(self.tide.stepped)
    }

    fn above(&self, whereabouts: &Whereabouts<'_, '_>, fluid: Entity) -> Option<Entity> {
        whereabouts.itself_or_above(fluid, |entity| self.waters.contains(entity))
    }

    pub fn is_in_a_water(&self, whereabouts: &Whereabouts<'_, '_>, fluid: Entity) -> bool {
        self.above(whereabouts, fluid).is_some()
    }

    pub fn over<'a>(
        &'a self,
        sea: &'a SeaNow,
        whereabouts: &Whereabouts<'_, '_>,
        fluid: Entity,
    ) -> Sheet<'a> {
        let Some((sheet, water)) = self
            .above(whereabouts, fluid)
            .and_then(|sheet| Some((sheet, self.waters.get(sheet).ok()?)))
        else {
            return Sheet::default();
        };

        Sheet {
            is_there: true,
            swells: swells_of(
                water.ripples,
                sea,
                self.shores.shoals(sheet),
                whereabouts.standing(sheet).at,
            ),
        }
    }
}

fn swells_of<'a>(
    ripples: f32,
    sea: &'a SeaNow,
    shore: Option<&'a dyn Shoals>,
    middle: DVec3,
) -> Option<Swells<'a>> {
    let strength = f64::from(ripples);

    (strength > 0.0 && !sea.is_calm()).then(|| Swells {
        sea,
        over: Over {
            strength,
            ashore: shore.map(|shore| Ashore {
                shore,
                middle: DVec2::new(middle.x, middle.z),
            }),
        },
    })
}

fn sea_of(wind: Option<&Wind>) -> Sea {
    wind.map_or(Sea::CALM, |wind| {
        let [x, z] = wind.blows();

        Sea::raised_by(Vec2::new(x, z), wind.speed)
    })
}

pub(crate) fn seas_of_the_last(world: &World, steps: usize, seconds: f64) -> Vec<SeaNow> {
    let sea = sea_of(wind_that_blows(world).as_ref());

    let ahead = world.resource::<Tide>().ahead;
    let taken = world.resource::<Clock>().steps as f64;

    (0..steps)
        .map(|step| sea.at(ahead + (taken + step as f64 - steps as f64) * seconds))
        .collect()
}

pub(crate) fn sea_now(world: &World) -> SeaNow {
    sea_of(wind_that_blows(world).as_ref()).at(world.resource::<Tide>().stepped)
}

pub(crate) fn sheet_over<'a>(world: &'a World, sea: &'a SeaNow, fluid: Entity) -> Sheet<'a> {
    let is_a_sheet = |entity| world.get::<Water>(entity).is_some();
    let Some((sheet, water)) = Hanging::itself_or_above(world, fluid, is_a_sheet)
        .and_then(|sheet| Some((sheet, world.get::<Water>(sheet)?)))
    else {
        return Sheet::default();
    };

    Sheet {
        is_there: true,
        swells: swells_of(
            water.ripples,
            sea,
            world.resource::<Shores>().shoals(sheet),
            Hanging::standing(world, sheet).at,
        ),
    }
}

impl<'a> Swells<'a> {
    pub(crate) fn over_a_basin(ripples: f32, sea: &'a SeaNow) -> Option<Self> {
        swells_of(ripples, sea, None, DVec3::ZERO)
    }

    pub fn lifted(&self, at: DVec3, under: f64) -> Lifted {
        self.sea.lifted(DVec2::new(at.x, at.z), under, &self.over)
    }

    pub fn highest(&self) -> f64 {
        let highest = if self.over.ashore.is_some() {
            self.sea.highest_at_a_shore()
        } else {
            self.sea.highest()
        };

        highest * self.over.strength
    }
}
