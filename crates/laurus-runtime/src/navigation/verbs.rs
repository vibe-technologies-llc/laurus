use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    system::{Res, ResMut},
    world::World,
};
use glam::DVec3;
use laurus_navigation::{Able, Mesh};
use laurus_physics::{Physics, Walker};
use laurus_scene::{Part, Place, truly_standing};
use laurus_script::{
    Call, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_put, a_script_wrote,
};

use super::{
    agents::{Headings, Navigates},
    crossings,
    footings::{Footings, Underfoot},
    tiles::{Navigation, seen_in},
};

const WALKER: (&str, Takes) = ("walker", Takes::Entity);

pub const VERBS: &[Verb] = &[
    Verb {
        name: "go_to",
        takes: &[WALKER, ("place", Takes::Vector)],
        gives: Gives::Nothing,
        refuses: &[Refuses::Without],
        says: "Sends a walker to a place, round what stands in its way and others who walk.",
        example: "go_to(find(\"guard\"), vec(4, 0, -2));",
        does: |world, call| {
            let place = call.vector(1)?;

            if !place.is_finite() {
                return Err(call.refusal(1, Takes::Vector));
            }

            sends(world, call, Some(place))
        },
    },
    Verb {
        name: "stop",
        takes: &[WALKER],
        gives: Gives::Nothing,
        refuses: &[Refuses::Without],
        says: "Stops a walker that was sent somewhere where it now stands.",
        example: "stop(find(\"guard\"));",
        does: |world, call| sends(world, call, None),
    },
    Verb {
        name: "arrived",
        takes: &[WALKER],
        gives: Gives::Flag,
        refuses: &[],
        says: "Whether a walker sent somewhere is there.",
        example: "if arrived(find(\"guard\")) {\n    print(\"the guard is there\");\n}",
        does: |world, call| {
            let navigates = world.get::<Navigates>(call.entity(0)?);

            Ok(Said::Flag(
                navigates.is_some_and(|navigates| navigates.arrived),
            ))
        },
    },
    Verb {
        name: "path",
        takes: &[("from", Takes::Anything), ("to", Takes::Vector)],
        gives: Gives::OrNothing(&Gives::List(&Gives::Vector)),
        refuses: &[],
        says: "The points one walks through from a place, or from where a walker stands, to another, or () where nothing laid leads there.",
        example: "let points = path(find(\"guard\"), vec(4, 0, -2));",
        does: |world, call| {
            let to = call.vector(1)?;
            let navigation = world.resource::<Navigation>();

            let (mesh, able, from) = match call.said(0) {
                Said::Entity(walker) => {
                    let (mesh, able) = how_one_goes(world, *walker).unzip();

                    (mesh, able.unwrap_or_default(), feet_of(world, *walker))
                }

                Said::Vector(from) => (navigation.meshes().next(), Able::default(), *from),

                _ => return Err(call.refusal(0, Takes::Anything)),
            };

            let seen = navigation.seen();
            let [from, to_there] = [from, to].map(|at| seen.laid(at));

            let way = mesh.and_then(|mesh| mesh.way_of(&able, from, to_there).ok());

            Ok(way.map_or(Said::Nothing, |way| {
                let told = |at: DVec3| Said::Vector(seen.told(at, to.z));

                Said::List(way.points.into_iter().map(told).collect())
            }))
        },
    },
    Verb {
        name: "can_reach",
        takes: &[WALKER, ("place", Takes::Vector)],
        gives: Gives::Flag,
        refuses: &[],
        says: "Whether a walker that navigates finds a way to a place now, by the ground and by what it can climb, drop from, leap and vault.",
        example: "if !can_reach(find(\"guard\"), vec(4, 0, -2)) {\n    print(\"the guard cannot get there\");\n}",
        does: |world, call| {
            let walker = call.entity(0)?;
            let to = call.vector(1)?;

            Ok(Said::Flag(
                to.is_finite() && reaches(world, walker, feet_of(world, walker), to),
            ))
        },
    },
    Verb {
        name: "crosses_by",
        takes: &[WALKER],
        gives: Gives::OrNothing(&Gives::Text),
        refuses: &[],
        says: "How a walker sent somewhere leaves the ground of its way now: walk, door, climb, drop, leap, vault, lift or rope, or () while it walks on it.",
        example: "if crosses_by(find(\"guard\")) == \"climb\" {\n    print(\"the guard is on a ladder\");\n}",
        does: |world, call| {
            let by = world.resource::<Headings>().crosses_by(call.entity(0)?);

            Ok(by.map_or(Said::Nothing, |by| {
                Said::Text(crossings::said(by).to_owned())
            }))
        },
    },
    Verb {
        name: "ground_at",
        takes: &[("place", Takes::Vector)],
        gives: Gives::OrNothing(&Gives::Text),
        refuses: &[],
        says: "What kind of ground is at a place, as a footing, a cover of a terrain or a tile calls it, or () where none says.",
        example: "if ground_at(me.place.at) == \"mud\" {\n    print(\"it squelches\");\n}",
        does: |world, call| {
            let place = call.vector(0)?;

            Ok(kind_at(world, place).map_or(Said::Nothing, Said::Text))
        },
    },
];

fn footings_are_now(
    underfoot: Underfoot<'_, '_>,
    physics: Res<'_, Physics>,
    mut footings: ResMut<'_, Footings>,
) {
    underfoot.is_now(&mut footings, seen_in(&physics));
}

pub(crate) fn kind_at(world: &mut World, place: DVec3) -> Option<String> {
    if !place.is_finite() {
        return None;
    }

    if let Err(failed) = world.run_system_cached(footings_are_now) {
        tracing::warn!(%failed, "what kinds of ground there are could not be looked over");
    }

    world
        .resource::<Footings>()
        .kind_at(place)
        .map(str::to_owned)
}

fn how_one_goes(world: &World, walker: Entity) -> Option<(&Mesh, Able)> {
    let walks = world.get::<Walker>(walker)?;
    let navigates = world.get::<Navigates>(walker).cloned().unwrap_or_default();
    let navigation = world.resource::<Navigation>();

    let kind = navigation.kind_of(walks, &navigates);

    Some((
        navigation.mesh_of(&kind)?,
        navigation.able(&kind, walks, &navigates),
    ))
}

pub(crate) fn reaches(world: &World, walker: Entity, from: DVec3, to: DVec3) -> bool {
    let seen = world.resource::<Navigation>().seen();
    let [from, to] = [from, to].map(|at| seen.laid(at));

    how_one_goes(world, walker).is_some_and(|(mesh, able)| mesh.way_of(&able, from, to).is_ok())
}

pub(crate) fn feet_of(world: &World, walker: Entity) -> DVec3 {
    truly_standing(
        walker,
        |entity| world.get::<Place>(entity).cloned(),
        |entity| world.get::<ChildOf>(entity).map(ChildOf::parent),
    )
    .at
}

fn sends(world: &mut World, call: &Call<'_>, to: Option<DVec3>) -> Result<Said, Refusal> {
    let walker = call.entity(0)?;

    if world.get::<Walker>(walker).is_none() {
        return Err(Refusal::Without { part: Walker::NAME });
    }

    if to.is_none() && world.get::<Navigates>(walker).is_none() {
        return Ok(Said::Nothing);
    }

    if world.get::<Navigates>(walker).is_none() {
        world.entity_mut(walker).insert(Navigates::default());
        a_script_put(world, walker, Navigates::NAME);
    }

    let Some(mut navigates) = world.get_mut::<Navigates>(walker) else {
        return Err(Refusal::Gone);
    };
    let to = to.map(|to| to.to_array());

    if navigates.to != to {
        navigates.to = to;
        navigates.arrived = false;
        navigates.falls_short = false;
        navigates.stood_at = None;
    }

    a_script_wrote(
        world,
        walker,
        Navigates::NAME,
        &["to", "arrived", "falls_short", "stood_at"],
    );

    Ok(Said::Nothing)
}
