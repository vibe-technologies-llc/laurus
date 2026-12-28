#[cfg(test)]
mod tests;

use std::{borrow::Cow, collections::BTreeSet, marker::PhantomData};

use bevy_ecs::{
    change_detection::DetectChangesMut,
    component::{Component, Mutable},
    entity::Entity,
    lifecycle::RemovedComponents,
    query::{Changed, Or, With},
    resource::Resource,
    system::{Query, SystemState},
    world::{Mut, World},
};
use laurus_interface::{
    Alternative, Bar, Panel, Picture, Scrolls, Sees, Slider, Style, TakesIn, Tick, Wearer, Words,
    colour_meant,
};
use laurus_physics::Basin;
use laurus_scene::{
    Decal, EvenAtRest, FlatShape, Fog, Ground, Id, Known, Lamp, Model, Murk, Part, River, Sprite,
    Tilemap, Water,
};

use crate::{interface::Pointing, outline::Outline};

pub trait Coloured: Component<Mutability = Mutable> + Clone + Part {
    const WAITS_TO_BE_MARKED_CHANGED: bool;

    fn means(&self) -> &str;

    fn is_coloured(&mut self, colour: [f32; 3]);
}

enum Drawn {
    WhereMarkedChanged,
    AsReadEveryFrame,
}

#[derive(Component)]
#[component(summary_tick)]
pub(crate) struct Meant<P: Coloured> {
    colour: [f32; 3],
    of: PhantomData<P>,
}

type ChangedParts = Or<(
    Changed<Sprite>,
    Changed<FlatShape>,
    Changed<Decal>,
    Changed<Lamp>,
    Changed<Outline>,
    Changed<Tilemap>,
    Changed<Water>,
    Changed<River>,
    Changed<Fog>,
    Changed<Murk>,
    Changed<Model>,
    Changed<Ground>,
    Changed<Basin>,
)>;

type ChangedStyles = (
    With<Style>,
    Or<(
        Changed<Style>,
        Changed<Panel>,
        Changed<Words>,
        Changed<Picture>,
        Changed<Bar>,
        Changed<Tick>,
        Changed<Slider>,
        Changed<Scrolls>,
        Changed<Alternative>,
        Changed<TakesIn>,
    )>,
);

type WhatChanges = (
    Query<'static, 'static, Entity, (ChangedParts, EvenAtRest)>,
    Query<'static, 'static, (), (ChangedStyles, EvenAtRest)>,
    RemovedComponents<'static, 'static, Style>,
);

#[derive(Default, Resource)]
struct Meanings {
    sees: Sees,
    watches: Option<SystemState<WhatChanges>>,
    said: BTreeSet<(Wearer, String)>,
}

macro_rules! coloured {
    ($part:ty, $colour:ident, $drawn:expr) => {
        impl Coloured for $part {
            const WAITS_TO_BE_MARKED_CHANGED: bool = matches!($drawn, Drawn::WhereMarkedChanged);

            fn means(&self) -> &str {
                &self.means
            }

            fn is_coloured(&mut self, colour: [f32; 3]) {
                self.$colour = colour;
            }
        }
    };
}

coloured!(Sprite, tint, Drawn::WhereMarkedChanged);
coloured!(FlatShape, colour, Drawn::WhereMarkedChanged);
coloured!(Decal, tint, Drawn::WhereMarkedChanged);
coloured!(Lamp, tint, Drawn::WhereMarkedChanged);
coloured!(Outline, colour, Drawn::WhereMarkedChanged);
coloured!(Tilemap, tint, Drawn::AsReadEveryFrame);
coloured!(Water, colour, Drawn::AsReadEveryFrame);
coloured!(River, colour, Drawn::AsReadEveryFrame);
coloured!(Fog, colour, Drawn::AsReadEveryFrame);
coloured!(Murk, colour, Drawn::AsReadEveryFrame);
coloured!(Model, tint, Drawn::AsReadEveryFrame);
coloured!(Ground, tint, Drawn::AsReadEveryFrame);
coloured!(Basin, colour, Drawn::AsReadEveryFrame);

pub(crate) fn as_meant_with<'a, P: Coloured>(part: &'a P, meant: Option<&Meant<P>>) -> Cow<'a, P> {
    match meant {
        Some(meant) => {
            let mut shown = part.clone();

            shown.is_coloured(meant.colour);

            Cow::Owned(shown)
        }

        None => Cow::Borrowed(part),
    }
}

pub fn as_meant<'a, P: Coloured>(world: &World, entity: Entity, part: &'a P) -> Cow<'a, P> {
    as_meant_with(part, world.get::<Meant<P>>(entity))
}

pub fn colour_named(
    world: &World,
    asking: Option<&Id>,
    named: &str,
    sees: Sees,
) -> Option<[f32; 3]> {
    let id = Id::new(named)?;
    let style = world.resource::<Known>().found_from(asking, &id)?;

    colour_meant(world, style, sees)
}

impl Meanings {
    fn colour_of<P: Coloured>(&mut self, world: &World, entity: Entity) -> Option<[f32; 3]> {
        let named = world.get::<P>(entity)?.means();

        if named.is_empty() {
            return None;
        }

        let found = colour_named(world, world.get::<Id>(entity), named, self.sees);

        if found.is_none() {
            let wearer = Wearer::of(world, entity);

            if self.said.insert((wearer.clone(), named.to_owned())) {
                tracing::warn!(
                    %wearer,
                    means = named,
                    "a colour is meant by no style that says one, and the written one stays"
                );
            }
        }

        found
    }

    fn colours<P: Coloured>(&mut self, world: &mut World, entity: Entity) {
        let colour = self.colour_of::<P>(world, entity);
        let was = world.get::<Meant<P>>(entity).map(|meant| meant.colour);

        if was == colour {
            return;
        }

        let Ok(mut held) = world.get_entity_mut(entity) else {
            return;
        };

        match colour {
            Some(colour) => {
                held.insert(Meant::<P> {
                    colour,
                    of: PhantomData,
                });
            }

            None => {
                held.remove::<Meant<P>>();
            }
        }

        if P::WAITS_TO_BE_MARKED_CHANGED
            && let Some(mut part) = held.get_mut::<P>()
        {
            part.set_changed();
        }
    }
}

fn every_coloured(world: &mut World) -> Vec<Entity> {
    world
        .query_filtered::<Entity, (
            Or<(
                With<Sprite>,
                With<FlatShape>,
                With<Decal>,
                With<Lamp>,
                With<Outline>,
                With<Tilemap>,
                With<Water>,
                With<River>,
                With<Fog>,
                With<Murk>,
                With<Model>,
                With<Ground>,
                With<Basin>,
            )>,
            EvenAtRest,
        )>()
        .iter(world)
        .collect()
}

pub fn colours_by_meaning(world: &mut World) {
    let sees = world
        .get_resource::<Pointing>()
        .map_or_else(Sees::default, |pointing| pointing.sees);

    world.init_resource::<Meanings>();
    world.resource_scope(|world, mut meanings: Mut<'_, Meanings>| {
        let mut watches = meanings
            .watches
            .take()
            .unwrap_or_else(|| SystemState::new(world));

        let (changed, styles, mut gone) = watches
            .get_mut(world)
            .expect("queries that only read a world");

        let was_unsaid = meanings.sees != sees;
        let is_said_anew = was_unsaid || !styles.is_empty() || gone.read().count() > 0;
        let changed: Vec<Entity> = if is_said_anew {
            Vec::new()
        } else {
            changed.iter().collect()
        };

        meanings.watches = Some(watches);
        meanings.sees = sees;

        let looked_at = if is_said_anew {
            every_coloured(world)
        } else {
            changed
        };

        for entity in looked_at {
            meanings.colours::<Sprite>(world, entity);
            meanings.colours::<FlatShape>(world, entity);
            meanings.colours::<Decal>(world, entity);
            meanings.colours::<Lamp>(world, entity);
            meanings.colours::<Outline>(world, entity);
            meanings.colours::<Tilemap>(world, entity);
            meanings.colours::<Water>(world, entity);
            meanings.colours::<River>(world, entity);
            meanings.colours::<Fog>(world, entity);
            meanings.colours::<Murk>(world, entity);
            meanings.colours::<Model>(world, entity);
            meanings.colours::<Ground>(world, entity);
            meanings.colours::<Basin>(world, entity);
        }
    });
}
