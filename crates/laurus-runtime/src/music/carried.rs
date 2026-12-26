use bevy_ecs::{
    component::Component,
    entity::Entity,
    hierarchy::{ChildOf, Children},
    resource::Resource,
    world::World,
};
use laurus_scene::{Id, Known};

use super::{HeardOfMusic, Layer, MeterChangePart, Music, playing::share_of};
use crate::prefabs::unused;

#[derive(Clone, Debug, PartialEq)]
struct Heard {
    id: Option<Id>,
    layer: Layer,
}

#[derive(Clone, Debug, PartialEq)]
struct Changes {
    id: Option<Id>,
    change: MeterChangePart,
}

#[derive(Clone, Debug, PartialEq, Resource)]
pub struct Carried {
    id: Option<Id>,
    music: Music,
    layers: Vec<Heard>,
    changes: Vec<Changes>,
}

impl Carried {
    pub fn out_of(world: &World) -> Option<Self> {
        let leads = world.get_resource::<HeardOfMusic>()?.leads?;
        let music = world
            .get::<Music>(leads)
            .filter(|music| music.carries && music.plays)?;

        let as_it_is_heard = |of: &Entity| {
            let layer = world.get::<Layer>(*of)?;

            Some(Heard {
                id: world.get::<Id>(*of).cloned(),
                layer: Layer {
                    share: share_of(world, *of),
                    mind: String::new(),
                    state: String::new(),
                    ..layer.clone()
                },
            })
        };

        let as_it_changes = |of: &Entity| {
            Some(Changes {
                id: world.get::<Id>(*of).cloned(),
                change: world.get::<MeterChangePart>(*of)?.clone(),
            })
        };

        Some(Self {
            id: world.get::<Id>(leads).cloned(),
            music: music.clone(),
            layers: world
                .get::<Children>(leads)
                .into_iter()
                .flatten()
                .filter_map(as_it_is_heard)
                .collect(),
            changes: world
                .get::<Children>(leads)
                .into_iter()
                .flatten()
                .filter_map(as_it_changes)
                .collect(),
        })
    }
}

fn the_same_piece_there(world: &World, id: Option<&Id>) -> Option<Entity> {
    let there = world.resource::<Known>().entity(id?)?;

    world.get::<Music>(there).map(|_| there)
}

fn known_as_before_or_anew(world: &mut World, id: Option<Id>) -> Option<Id> {
    id.filter(|id| !id.is_inside() && world.resource::<Known>().entity(id).is_none())
        .or_else(|| unused(world))
}

fn is_hung(world: &mut World, of: Entity, id: Option<Id>, part: impl Component) {
    let id = known_as_before_or_anew(world, id);
    let mut hung = world.spawn((part, ChildOf(of)));

    if let Some(id) = id {
        hung.insert(id);
    }
}

pub fn what_is_carried_goes_on(world: &mut World) {
    let Some(Carried {
        id,
        music,
        layers,
        changes,
    }) = world.remove_resource::<Carried>()
    else {
        return;
    };

    let of = if let Some(there) = the_same_piece_there(world, id.as_ref()) {
        if let Some(mut same) = world.get_mut::<Music>(there) {
            same.plays = true;
            same.seconds = music.seconds;
        }

        there
    } else {
        let id = known_as_before_or_anew(world, id);
        let of = world.spawn(music).id();

        if let Some(id) = id {
            world.entity_mut(of).insert(id);
        }

        for Heard { id, layer } in layers {
            is_hung(world, of, id, layer);
        }

        for Changes { id, change } in changes {
            is_hung(world, of, id, change);
        }

        of
    };

    world.resource_mut::<HeardOfMusic>().leads = Some(of);
}
