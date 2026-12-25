use std::collections::{BTreeMap, HashSet};

use bevy_ecs::{
    component::Component,
    entity::Entity,
    hierarchy::{ChildOf, Children},
    query::{Or, With, Without},
    world::World,
};
use laurus_scene::{
    Clock, EvenAtRest, Id, Known, MadeFrom, OutOfPlay, Parts, Place, Registry, Whole,
};
use laurus_script::{
    Allowance, Call, Deed, Gives, MOST_MADE, Refusal, Refuses, Said, Takes, Verb, a_script_did,
    a_script_takes_away,
};

use crate::{
    error::Error,
    interface::Easing,
    prefabs::{Instance, instance, stood, was_brought},
};

pub const MOST_BROUGHT: usize = 4_096;

const ENTITY: (&str, Takes) = ("entity", Takes::Entity);
const SCENE: (&str, Takes) = ("scene", Takes::Text);
const AT: (&str, Takes) = ("at", Takes::VectorOrEntity);

pub const VERBS: &[Verb] = &[
    Verb {
        name: "bring",
        takes: &[SCENE, AT],
        gives: Gives::OrNothing(&Gives::Entity),
        refuses: &[
            Refuses::NotBrought,
            Refuses::Gone,
            Refuses::TheSceneItself,
            Refuses::TooMany,
        ],
        says: "Brings in a scene file as one prefab standing at a place, or hung from an entity where that stands, and gives the entity at its top.",
        example: "let lantern = bring(\"lantern.toml\", stands_at(me) + vec(0, 0, -2));\n\nlantern.name = \"brought\";",
        does: bring,
    },
    Verb {
        name: "bring",
        takes: &[SCENE, AT, ("given", Takes::Table)],
        gives: Gives::OrNothing(&Gives::Entity),
        refuses: &[
            Refuses::NotBrought,
            Refuses::HoldsNothingCalled,
            Refuses::NotAnId,
            Refuses::NoSuchPart,
            Refuses::Part,
            Refuses::NotAPart,
            Refuses::Gone,
            Refuses::TheSceneItself,
            Refuses::TooMany,
        ],
        says: "The same, with fields of its own: a table of the ids within the file, each a table of parts, and each of those a table of what it says instead.",
        example: "bring(\"lantern.toml\", me, #{ lantern: #{ lamp: #{ lumens: 40.0 } } });",
        does: bring,
    },
    Verb {
        name: "goes_after",
        takes: &[ENTITY, ("seconds", Takes::Number)],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::TheSceneItself],
        says: "Takes the entity and all below it out of the world once so many seconds of the game have passed, and out of every save from now on.",
        example: "let lantern = bring(\"lantern.toml\", me);\n\nlantern.goes_after(2.5);",
        does: goes_after,
    },
    Verb {
        name: "goes_once_eased",
        takes: &[ENTITY],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::TheSceneItself],
        says: "Takes the entity and all below it out of the world once nothing of it fades, slides, grows or shakes any more, and out of every save from now on.",
        example: "let label = find(\"label\");\n\nlabel.fade(0.0, 0.5, \"in\");\nlabel.goes_once_eased();",
        does: goes_once_eased,
    },
];

type OnItsWayOut = Or<(With<GoesAt>, With<GoesOnceEased>)>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Component)]
pub struct Brought;

#[derive(Clone, Copy, Debug, PartialEq, Component)]
pub struct GoesAt(f64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Component)]
pub struct GoesOnceEased;

fn may_be_changed(world: &World, entity: Entity) -> Result<Entity, Refusal> {
    let is_the_scene = world
        .get_entity(entity)
        .map_err(|_| Refusal::Gone)?
        .contains::<Whole>();

    if is_the_scene {
        Err(Refusal::TheSceneItself)
    } else {
        Ok(entity)
    }
}

fn parts_in(registry: &Registry, said: &Said) -> Result<Parts, Refusal> {
    let Said::Table(parts) = said else {
        return Err(Refusal::NotAPart);
    };

    parts
        .iter()
        .map(|(name, said)| {
            let part = registry.part(name).ok_or_else(|| Refusal::NoSuchPart {
                name: name.to_owned(),
            })?;
            let table = said.as_a_part()?;

            part.check(&table).map_err(|source| Refusal::Part {
                part: part.name,
                source,
            })?;

            Ok((name.clone(), table))
        })
        .collect()
}

fn given_in(
    registry: &Registry,
    given: &BTreeMap<String, Said>,
) -> Result<BTreeMap<Id, Parts>, Refusal> {
    given
        .iter()
        .map(|(id, parts)| {
            let id = Id::new(id).ok_or_else(|| Refusal::NotAnId {
                text: id.to_owned(),
            })?;

            Ok((id, parts_in(registry, parts)?))
        })
        .collect()
}

fn there_is_room(world: &mut World) -> Result<(), Refusal> {
    let mut brought = world.query_filtered::<(), (With<Brought>, EvenAtRest)>();

    if brought.iter(world).count() < MOST_BROUGHT {
        Ok(())
    } else {
        Err(Refusal::TooMany {
            what: "things brought in stand at once",
            most: MOST_BROUGHT,
        })
    }
}

fn bring(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let file = call.text(0)?;

    let (place, hangs_from) = match call.said(1) {
        Said::Entity(entity) => (Place::default(), Some(may_be_changed(world, *entity)?)),

        _ => {
            let place = Place {
                at: call.vector(1)?.to_array(),
                ..Place::default()
            };

            (place, None)
        }
    };
    let given = match call.said(2) {
        Said::Nothing => BTreeMap::new(),
        _ => given_in(world.resource(), call.table(2)?)?,
    };

    let refused = || Refusal::NotBrought {
        file: file.to_owned(),
    };
    let said = |error: Error| {
        tracing::error!(
            error = &error as &dyn std::error::Error,
            file,
            "a scene is not brought in"
        );

        refused()
    };

    there_is_room(world)?;
    world.resource_mut::<Allowance>().makes(1)?;

    let Instance { id, scene, lacks } = instance(world, file, &place, given, MOST_MADE)
        .ok_or_else(refused)?
        .map_err(said)?;

    if let Some(lacks) = lacks {
        return Err(Refusal::HoldsNothingCalled {
            file: file.to_owned(),
            id: lacks.to_string(),
        });
    }

    world
        .resource_mut::<Allowance>()
        .makes(scene.entities.len().saturating_sub(1))?;

    let Some(brought) = stood(world, &id, &scene).map_err(said)? else {
        return Ok(Said::Nothing);
    };

    let mut top = world.entity_mut(brought);

    top.insert(Brought);

    if let Some(above) = hangs_from {
        top.insert(ChildOf(above));
    }

    for id in scene.entities.keys() {
        if let Some(made) = world.resource::<Known>().entity(id) {
            a_script_did(world, Deed::Made(made));
        }
    }

    Ok(Said::Entity(brought))
}

fn goes_after(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let entity = may_be_changed(world, call.entity(0)?)?;
    let now = world.resource::<Clock>().since_the_start.as_secs_f64();
    let when = now + call.number(1)?.max(0.0);

    world.entity_mut(entity).insert(GoesAt(when));

    Ok(Said::Nothing)
}

fn goes_once_eased(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let entity = may_be_changed(world, call.entity(0)?)?;

    world.entity_mut(entity).insert(GoesOnceEased);

    Ok(Said::Nothing)
}

pub fn what_was_brought_is_counted_again(world: &mut World) {
    let mut placed =
        world.query_filtered::<(Entity, &Id), (With<MadeFrom>, Without<Brought>, EvenAtRest)>();

    let brought: Vec<Entity> = placed
        .iter(world)
        .filter(|(_, id)| was_brought(id))
        .map(|(entity, _)| entity)
        .collect();

    for entity in brought {
        world.entity_mut(entity).insert(Brought);
    }
}

pub fn on_their_way_out(world: &mut World) -> HashSet<Entity> {
    let mut going = world.query_filtered::<Entity, (OnItsWayOut, EvenAtRest)>();

    let mut left: Vec<Entity> = going.iter(world).collect();
    let mut found = HashSet::new();

    while let Some(entity) = left.pop() {
        if found.insert(entity) {
            left.extend(world.get::<Children>(entity).into_iter().flatten());
        }
    }

    found
}

fn still_eased(world: &World, now: f64) -> HashSet<Entity> {
    let mut eased = HashSet::new();

    for of in world
        .get_resource::<Easing>()
        .into_iter()
        .flat_map(|easing| easing.go_on(now))
    {
        let mut at = Some(of);

        while let Some(entity) = at.filter(|entity| eased.insert(*entity)) {
            at = world.get::<ChildOf>(entity).map(ChildOf::parent);
        }
    }

    eased
}

pub fn what_is_let_go_goes(world: &mut World) {
    let now = world.resource::<Clock>().since_the_start.as_secs_f64();
    let passed = world.resource::<Clock>().passed.as_secs_f64();
    let mut at_rest = world.query_filtered::<&mut GoesAt, With<OutOfPlay>>();

    for mut goes in at_rest.iter_mut(world) {
        goes.0 += passed;
    }

    let mut timed = world.query::<(Entity, &GoesAt)>();
    let mut waiting = world.query_filtered::<Entity, With<GoesOnceEased>>();

    let mut gone: Vec<Entity> = timed
        .iter(world)
        .filter(|(_, GoesAt(when))| *when <= now)
        .map(|(entity, _)| entity)
        .collect();
    let waiting: Vec<Entity> = waiting.iter(world).collect();

    if !waiting.is_empty() {
        let eased = still_eased(world, now);

        gone.extend(waiting.into_iter().filter(|entity| !eased.contains(entity)));
    }

    for entity in gone {
        if world.get_entity(entity).is_ok() {
            a_script_takes_away(world, entity);
        }
    }
}

#[cfg(test)]
mod sample;
#[cfg(test)]
mod tests;
