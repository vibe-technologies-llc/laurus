use bevy_ecs::{
    entity::Entity,
    query::With,
    system::{Query, Res, SystemParam},
    world::World,
};
use glam::{DVec2, DVec3, Vec2};
use laurus_core::sea::{Lifted, Sea, SeaNow};
use laurus_scene::{Clock, Tide, Water, Whole, Wind};

use crate::hanging::{Hanging, Whereabouts};

#[derive(SystemParam)]
pub struct Seas<'w, 's> {
    tide: Res<'w, Tide>,
    winds: Query<'w, 's, &'static Wind, With<Whole>>,
    waters: Query<'w, 's, &'static Water>,
}

#[derive(Clone, Copy)]
pub struct Swells<'a> {
    sea: &'a SeaNow,
    strength: f64,
}

impl Seas<'_, '_> {
    pub fn now(&self) -> SeaNow {
        sea_of(self.winds.iter().next()).at(self.tide.stepped)
    }

    fn above(&self, whereabouts: &Whereabouts<'_, '_>, fluid: Entity) -> Option<Entity> {
        whereabouts.itself_or_above(fluid, |entity| self.waters.contains(entity))
    }

    pub fn is_in_a_water(&self, whereabouts: &Whereabouts<'_, '_>, fluid: Entity) -> bool {
        self.above(whereabouts, fluid).is_some()
    }

    pub fn over<'a>(
        &self,
        sea: &'a SeaNow,
        whereabouts: &Whereabouts<'_, '_>,
        fluid: Entity,
    ) -> Option<Swells<'a>> {
        let sheet = self.above(whereabouts, fluid)?;
        let strength = f64::from(self.waters.get(sheet).ok()?.ripples);

        (strength > 0.0 && !sea.is_calm()).then_some(Swells { sea, strength })
    }
}

fn sea_of(wind: Option<&Wind>) -> Sea {
    wind.map_or(Sea::CALM, |wind| {
        let [x, z] = wind.blows();

        Sea::raised_by(Vec2::new(x, z), wind.speed)
    })
}

pub(crate) fn seas_of_the_last(world: &World, steps: usize, seconds: f64) -> Vec<SeaNow> {
    let mut winds = world.try_query_filtered::<&Wind, With<Whole>>();
    let sea = sea_of(winds.as_mut().and_then(|winds| winds.iter(world).next()));

    let ahead = world.resource::<Tide>().ahead;
    let taken = world.resource::<Clock>().steps as f64;

    (0..steps)
        .map(|step| sea.at(ahead + (taken + step as f64 - steps as f64) * seconds))
        .collect()
}

pub(crate) fn swells_in<'a>(world: &World, sea: &'a SeaNow, fluid: Entity) -> Option<Swells<'a>> {
    let is_a_sheet = |entity| world.get::<Water>(entity).is_some();
    let sheet = Hanging::itself_or_above(world, fluid, is_a_sheet)?;
    let strength = f64::from(world.get::<Water>(sheet)?.ripples);

    (strength > 0.0 && !sea.is_calm()).then_some(Swells { sea, strength })
}

impl Swells<'_> {
    pub fn lifted(&self, at: DVec3, under: f64) -> Lifted {
        self.sea
            .lifted(DVec2::new(at.x, at.z), under, self.strength)
    }

    pub fn highest(&self) -> f64 {
        self.sea.highest() * self.strength
    }
}
