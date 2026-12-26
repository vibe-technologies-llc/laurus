use bevy_ecs::world::World;
use laurus_audio::{Group, Way, Ways};
use laurus_scene::Kind;

use super::{
    GROUPS, VOICES,
    groups::{SoundGroups, WhatComesOfIt},
};
use crate::music::MUSIC;

pub const QUIETEST_WELL_HEARD: f32 = -20.0;

laurus_scene::part! {
    "gives_way" => GivesWay says "One group of sounds made quieter for as long as another is well heard, on whatever entity it stands." {
        group: String = MUSIC.to_owned(), Kind::Group(&GROUPS), "Which sounds give way: effects, music, voices, ambience, cutscenes or a group of the project's own.";
        to: String = VOICES.to_owned(), Kind::Group(&GROUPS), "Which sounds they give way to, while one of those is well heard and not merely playing somewhere.";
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
    let groups = world.resource::<SoundGroups>().clone();
    let mut ways = groups.ways_with_none_given();

    for given in world.query::<&GivesWay>().iter(world) {
        let number = |name: &str| groups.number_or_told(name, WhatComesOfIt::GivesNoWay);

        let (Some(group), Some(to)) = (number(&given.group), number(&given.to)) else {
            continue;
        };

        let Some(to_mixed) = Group::numbered(to).filter(|_| group != to) else {
            continue;
        };
        let way = Way {
            decibels: given.by,
            over: given.over,
            comes_back_over: given.comes_back_over,
        };

        for group in groups.those_of(group).filter_map(Group::numbered) {
            ways.gives(group, to_mixed, way);
        }
    }

    ways
}
