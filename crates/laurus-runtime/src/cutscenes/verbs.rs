use std::collections::BTreeMap;

use bevy_ecs::{entity::Entity, world::World};
use laurus_scene::{LONGEST_CUTSCENE, Part};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb};

use super::{is_skipped, parts::Cutscene, voices_of};

const CUTSCENE: (&str, Takes) = ("cutscene", Takes::Entity);
const REFUSES: &[Refuses] = &[Refuses::Gone, Refuses::Without];

pub const VERBS: &[Verb] = &[
    Verb {
        name: "play_cutscene",
        takes: &[CUTSCENE],
        gives: Gives::Nothing,
        refuses: REFUSES,
        says: "Plays a cutscene from where it stands, which is its start unless it was sent elsewhere.",
        example: "let arrival = make();\n\narrival.cutscene = #{ lasts: 12.0 };\nplay_cutscene(arrival);",
        does: |world, call| changed(world, call, |cutscene| cutscene.plays = true),
    },
    Verb {
        name: "stop_cutscene",
        takes: &[CUTSCENE],
        gives: Gives::Nothing,
        refuses: REFUSES,
        says: "Stops a cutscene where it is, leaves all it moved as it stands, puts it back to its start and calls ends.",
        example: "let arrival = make();\n\narrival.cutscene = #{ plays: true };\nstop_cutscene(arrival);",
        does: |world, call| changed(world, call, |cutscene| cutscene.plays = false),
    },
    Verb {
        name: "skip_cutscene",
        takes: &[CUTSCENE],
        gives: Gives::Nothing,
        refuses: REFUSES,
        says: "Ends a cutscene that plays as if all that is left of it had played: what it would have told is told, and ends is called.",
        example: "let arrival = make();\n\narrival.cutscene = #{ plays: true };\nskip_cutscene(arrival);",
        does: |world, call| {
            let cutscene = with_a_cutscene(world, call)?;

            is_skipped(world, cutscene);

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "asked_to_skip",
        takes: &[CUTSCENE],
        gives: Gives::Table(&[("asked", Gives::Count), ("of", Gives::Count)]),
        refuses: REFUSES,
        says: "How many of those who play have asked to skip a cutscene, and how many must.",
        example: "let arrival = make();\n\narrival.cutscene = #{ plays: true };\n\nlet voices = asked_to_skip(arrival);\n\nprint(`${voices.asked} of ${voices.of}`);",
        does: |world, call| {
            let cutscene = with_a_cutscene(world, call)?;
            let voices = voices_of(world, cutscene);

            Ok(Said::Table(BTreeMap::from([
                ("asked".to_owned(), Said::Count(voices.asked.into())),
                ("of".to_owned(), Said::Count(voices.of.into())),
            ])))
        },
    },
    Verb {
        name: "seek_cutscene",
        takes: &[CUTSCENE, ("seconds", Takes::Number)],
        gives: Gives::Nothing,
        refuses: REFUSES,
        says: "Sends a cutscene to a moment in seconds, without telling what lies between.",
        example: "let arrival = make();\n\narrival.cutscene = #{ plays: true, lasts: 12.0 };\nseek_cutscene(arrival, 4.5);",
        does: |world, call| {
            let seconds = call.number(1)?;
            let seconds = if seconds.is_finite() {
                seconds.clamp(0.0, LONGEST_CUTSCENE)
            } else {
                0.0
            };

            changed(world, call, |cutscene| cutscene.seconds = seconds)
        },
    },
    Verb {
        name: "cutscene_at",
        takes: &[CUTSCENE],
        gives: Gives::Number,
        refuses: REFUSES,
        says: "Where a cutscene is, in seconds.",
        example: "let arrival = make();\n\narrival.cutscene = #{};\nprint(cutscene_at(arrival));",
        does: |world, call| {
            let cutscene = with_a_cutscene(world, call)?;

            Ok(Said::Number(
                world
                    .get::<Cutscene>(cutscene)
                    .map_or(0.0, |cutscene| cutscene.seconds),
            ))
        },
    },
    Verb {
        name: "cutscene_plays",
        takes: &[CUTSCENE],
        gives: Gives::Flag,
        refuses: REFUSES,
        says: "Whether a cutscene is playing.",
        example: "let arrival = make();\n\narrival.cutscene = #{};\nprint(cutscene_plays(arrival));",
        does: |world, call| {
            let cutscene = with_a_cutscene(world, call)?;

            Ok(Said::Flag(
                world
                    .get::<Cutscene>(cutscene)
                    .is_some_and(|cutscene| cutscene.plays),
            ))
        },
    },
];

fn with_a_cutscene(world: &World, call: &Call<'_>) -> Result<Entity, Refusal> {
    let entity = call.entity(0)?;

    if world.get_entity(entity).is_err() {
        return Err(Refusal::Gone);
    }

    if world.get::<Cutscene>(entity).is_none() {
        return Err(Refusal::Without {
            part: Cutscene::NAME,
        });
    }

    Ok(entity)
}

fn changed(
    world: &mut World,
    call: &Call<'_>,
    change: impl FnOnce(&mut Cutscene),
) -> Result<Said, Refusal> {
    let entity = with_a_cutscene(world, call)?;

    if let Some(mut cutscene) = world.get_mut::<Cutscene>(entity) {
        change(&mut cutscene);
    }

    Ok(Said::Nothing)
}
