use bevy_ecs::world::World;
use laurus_audio::{Group, LOUDEST_RINGING, MOST_GROUPS, Treated, Treatment, Treatments};
use laurus_scene::{ALL_GROUPS, Clock, Id, Kind};

use super::{
    GROUPS, VOICES,
    groups::{SoundGroups, WhatComesOfIt},
};
use crate::preferences::Volumes;

const TREATED: [&str; GROUPS.len() + 1] = {
    let mut treated = [ALL_GROUPS; GROUPS.len() + 1];
    let mut at = 0;

    while at < GROUPS.len() {
        treated[at] = GROUPS[at];
        at += 1;
    }

    treated
};
const LOWEST: f64 = 20.0;
const HIGHEST: f64 = 20_000.0;
const RINGS_NOT_AT: f64 = -100.0;

laurus_scene::part! {
    "treats" => Treats says "Changes what one group of sounds is like, or all that is heard, for as long as it is there: which of its pitches are kept, how hard it is driven and a tone that rings over it." {
        group: String = VOICES.to_owned(), Kind::Group(&TREATED), "Which sounds are treated, each where it comes from: effects, music, voices, ambience, cutscenes or a group of the project's own. All is what reaches the ears of all of them together.";
        share: f32 = 1.0, Kind::number(0.0, 1.0, ""), "How much is heard treated, beside the rest as it was: 0 leaves everything as it is, 1 leaves nothing.";
        over: f32 = 0.3, Kind::number(0.0, 60.0, "s"), "How many seconds it takes to come on whole or to go; any smaller change takes its share of them.";
        keeps_from: f32 = 20.0, Kind::number(LOWEST, HIGHEST, "Hz"), "The lowest pitch that is kept; what is lower is taken away, the more the lower.";
        keeps_to: f32 = 20_000.0, Kind::number(LOWEST, HIGHEST, "Hz"), "The highest pitch that is kept; what is higher is taken away, the more the higher.";
        driven: f32 = 0.0, Kind::number(0.0, 40.0, "dB"), "How hard it is driven against the most it can carry, which roughens it and makes what is quiet as loud as what is loud; 0 is not at all.";
        louder: f32 = 0.0, Kind::number(-60.0, 24.0, "dB"), "How many decibels louder it is once treated, or quieter below 0.";
        rings: f32 = -100.0, Kind::number(RINGS_NOT_AT, LOUDEST_RINGING as f64, "dB"), "How loud a tone rings over it whether anything sounds or not, against the loudest there is; -100 is not at all, and it is never louder than -30.";
        rings_at: f32 = 6000.0, Kind::number(LOWEST, HIGHEST, "Hz"), "The pitch of that tone.";
    },
    shown: {
        "" [
            group,
            share as "How much",
            over as "Comes over" in 0.0 .. 5.0,
        ]
        "What is kept" [
            keeps_from as "From",
            keeps_to as "Up to",
        ]
        "Loudness" [
            driven as "Driven by",
            louder as "Louder by" in -24.0 .. 24.0,
        ]
        "Ringing" folded [
            rings as "Loudness",
            rings_at as "Pitch",
        ]
    }
}

pub(super) fn treatments_made(world: &mut World, volume: f32) -> Treatments {
    let groups = world.resource::<SoundGroups>().clone();
    let mut is_treated_itself = [false; MOST_GROUPS];
    let mut parts = world.query::<(Option<&Id>, &Treats)>();
    let mut treatments = Treatments::with_ringing_at_rest(world.resource::<Clock>().is_paused);

    let mut parts: Vec<(Option<&Id>, &Treats)> = parts.iter(world).collect();
    let volumes = world.resource::<Volumes>();

    parts.sort_by_key(|(id, _)| *id);

    for (_, treats) in parts {
        let (treated, turned_as) = if treats.group == ALL_GROUPS {
            (Treated::All, ALL_GROUPS)
        } else {
            let number = groups.number_or_told(&treats.group, WhatComesOfIt::TreatsNothing);
            let Some((number, group)) =
                number.and_then(|number| Some((number, Group::numbered(number)?)))
            else {
                continue;
            };

            is_treated_itself[number] = true;
            (Treated::Group(group), groups.five_of(number))
        };
        let turned_to = volumes.share(turned_as);
        let turned_by = 20.0 * (turned_to * volume * volume).max(f32::MIN_POSITIVE).log10();

        treatments.treats(
            treated,
            Treatment {
                share: treats.share,
                over: treats.over,
                keeps_from: treats.keeps_from,
                keeps_to: treats.keeps_to,
                driven: treats.driven,
                louder: treats.louder,
                rings_at: treats.rings_at,
                rings: treats.rings.min(LOUDEST_RINGING) + turned_by,
            },
        );
    }

    for (own, of) in groups.own_and_of() {
        if !is_treated_itself[own]
            && let (Some(own), Some(of)) = (Group::numbered(own), Group::numbered(of))
        {
            treatments.takes_after(own, of);
        }
    }

    treatments
}
