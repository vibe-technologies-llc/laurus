use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use glam::DVec3;
use laurus_physics::Walker;
use laurus_scene::{Part, Place, truly_standing};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb};

use super::{
    agents::Navigates,
    tiles::{Kind, Navigation},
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

            let (mesh, from) = match call.said(0) {
                Said::Entity(walker) => {
                    let kind = world.get::<Walker>(*walker).map(Kind::of);

                    (
                        kind.and_then(|kind| navigation.mesh_of(&kind)),
                        feet_of(world, *walker),
                    )
                }

                Said::Vector(from) => (navigation.meshes().next(), *from),

                _ => return Err(call.refusal(0, Takes::Anything)),
            };

            let way = mesh.and_then(|mesh| mesh.way(from, to).ok());

            Ok(way.map_or(Said::Nothing, |way| {
                Said::List(way.points.into_iter().map(Said::Vector).collect())
            }))
        },
    },
];

pub(crate) fn reaches(world: &World, walker: Entity, from: DVec3, to: DVec3) -> bool {
    let Some(kind) = world.get::<Walker>(walker).map(Kind::of) else {
        return false;
    };

    world
        .resource::<Navigation>()
        .mesh_of(&kind)
        .is_some_and(|mesh| mesh.way(from, to).is_ok())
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

    let mut walker = world.entity_mut(walker);

    let mut navigates = walker.entry::<Navigates>().or_default();

    let mut navigates = navigates.get_mut();
    let to = to.map(|to| to.to_array());

    if navigates.to != to {
        navigates.to = to;
        navigates.arrived = false;
    }

    Ok(Said::Nothing)
}
