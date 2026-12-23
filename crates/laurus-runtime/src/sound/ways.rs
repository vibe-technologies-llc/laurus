use bevy_ecs::world::World;
use laurus_audio::{Group, Way, Ways};
use laurus_scene::Kind;

use super::{GROUPS, VOICES};
use crate::music::MUSIC;

pub const QUIETEST_WELL_HEARD: f32 = -20.0;

laurus_scene::part! {
    "gives_way" => GivesWay says "One group of sounds made quieter for as long as another is well heard, on whatever entity it stands." {
        group: String = MUSIC.to_owned(), Kind::OneOf(&GROUPS), "Which sounds give way: effects, music, voices, ambience or cutscenes.";
        to: String = VOICES.to_owned(), Kind::OneOf(&GROUPS), "Which sounds they give way to, while one of those is well heard and not merely playing somewhere.";
        by: f32 = 12.0, Kind::number(0.0, 100.0, "dB"), "How many decibels quieter they become; of several ways one group gives at once only the deepest counts, never their sum.";
        over: f32 = 0.3, Kind::number(0.0, 60.0, "s"), "How many seconds they take to become that quiet.";
        comes_back_over: f32 = 1.0, Kind::number(0.0, 60.0, "s"), "How many seconds they take to be as loud as before, once nothing they give way to is well heard.";
    },
    shown: {
        "" [
            group,
            to as "Gives way to",
            by as "Quieter by" in 0.0 .. 40.0,
            over as "Sinks over" in 0.0 .. 5.0,
            comes_back_over as "Returns over" in 0.0 .. 5.0,
        ]
    }
}

pub(crate) fn group_of(name: &str) -> Option<Group> {
    GROUPS
        .iter()
        .position(|group| *group == name)
        .and_then(Group::numbered)
}

pub(crate) fn is_well_heard(loudness: f32, share_of_it: f32) -> bool {
    share_of_it > 0.0 && 20.0 * loudness.log10() >= QUIETEST_WELL_HEARD
}

pub(crate) fn ways_made(world: &mut World) -> Ways {
    let mut ways = Ways::default();

    for given in world.query::<&GivesWay>().iter(world) {
        if let (Some(group), Some(to)) = (group_of(&given.group), group_of(&given.to)) {
            ways.gives(
                group,
                to,
                Way {
                    decibels: given.by,
                    over: given.over,
                    comes_back_over: given.comes_back_over,
                },
            );
        }
    }

    ways
}
