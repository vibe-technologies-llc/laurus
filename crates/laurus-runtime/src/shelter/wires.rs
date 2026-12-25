use bevy_ecs::{
    component::Component,
    entity::Entity,
    query::{With, Without},
    world::World,
};
use glam::DVec3;
use laurus_physics::Windbreak;
use toml::Value;

use super::{MOST_ASKED_IN_A_STEP, Sheltered, looked_for_at, unsolid::Walls, whose_turn_it_is};
use crate::{
    cables::{Cable, Slung, Span, spans_of},
    motion::stands_now,
    regions::Afar,
};

const METRES_A_SPAN_IS_LONGER_THAN_TO_BE_LOOKED_AT_IN_THREE: f64 = 8.0;
const MOST_PLACES_A_SPAN_IS_LOOKED_AT: usize = 3;
const MOST_WIRES_ASKED_IN_A_STEP: usize = MOST_ASKED_IN_A_STEP / MOST_PLACES_A_SPAN_IS_LOOKED_AT;

#[derive(Clone, Debug, Default, PartialEq, Component)]
pub struct ShelteredAlong(Vec<Vec<Sheltered>>);

impl ShelteredAlong {
    pub fn read(value: &Value) -> Option<Self> {
        value
            .as_array()?
            .iter()
            .map(|span| span.as_array()?.iter().map(Sheltered::read).collect())
            .collect::<Option<Vec<Vec<Sheltered>>>>()
            .map(Self)
    }

    pub fn written(&self) -> Option<Value> {
        self.0
            .iter()
            .map(|span| {
                span.iter()
                    .map(Sheltered::written)
                    .collect::<Option<Vec<_>>>()
                    .map(Value::Array)
            })
            .collect::<Option<Vec<_>>>()
            .map(Value::Array)
    }

    pub fn share_of_the_wind(&self, span: usize) -> f64 {
        let Some(places) = self.0.get(span).filter(|places| !places.is_empty()) else {
            return 1.0;
        };

        places
            .iter()
            .map(|place| place.share_of_the_wind().unwrap_or(1.0))
            .sum::<f64>()
            / places.len() as f64
    }

    fn eases(&mut self) {
        for place in self.0.iter_mut().flatten() {
            place.eases();
        }
    }
}

fn places_of(span: &Span) -> &'static [f64] {
    if span.metres > METRES_A_SPAN_IS_LONGER_THAN_TO_BE_LOOKED_AT_IN_THREE {
        &[0.25, 0.5, 0.75]
    } else {
        &[0.5]
    }
}

fn who_only_hangs(world: &mut World) -> Vec<Entity> {
    let mut wires = world.query_filtered::<(Entity, &Cable), (Without<Slung>, Without<Afar>)>();

    wires
        .iter(world)
        .filter(|(_, cable)| cable.drag > 0.0)
        .map(|(entity, _)| entity)
        .collect()
}

fn are_no_longer_wires(world: &mut World) {
    let mut slung = world.query_filtered::<Entity, (With<ShelteredAlong>, With<Slung>)>();
    let mut bare = world.query_filtered::<Entity, (With<ShelteredAlong>, Without<Cable>)>();

    let gone: Vec<Entity> = slung.iter(world).chain(bare.iter(world)).collect();

    for entity in gone {
        world.entity_mut(entity).remove::<ShelteredAlong>();
    }
}

fn looked_along(
    world: &World,
    (entity, wind): (Entity, DVec3),
    walls: &Walls,
    grown: &[Windbreak],
) -> ShelteredAlong {
    let were = world.get::<ShelteredAlong>(entity);
    let spans = spans_of(world, entity, |entity| stands_now(world, entity));

    let looked = spans.iter().enumerate().map(|(number, span)| {
        let hangs = span.hangs();

        places_of(span)
            .iter()
            .enumerate()
            .map(|(place, share)| {
                let was = were
                    .and_then(|were| were.0.get(number)?.get(place))
                    .copied()
                    .unwrap_or_default();

                looked_for_at(world, (entity, hangs.at(*share), wind), was, walls, grown)
            })
            .collect()
    });

    ShelteredAlong(looked.collect())
}

pub fn wires_are_looked_for(world: &mut World, wind: DVec3, walls: &Walls, grown: &[Windbreak]) {
    are_no_longer_wires(world);

    let wires = who_only_hangs(world);

    for entity in whose_turn_it_is(world, &wires, MOST_WIRES_ASKED_IN_A_STEP) {
        let looked = looked_along(world, (entity, wind), walls, grown);

        world.entity_mut(entity).insert(looked);
    }

    for entity in wires {
        if let Some(mut sheltered) = world.get_mut::<ShelteredAlong>(entity) {
            sheltered.eases();
        }
    }
}
