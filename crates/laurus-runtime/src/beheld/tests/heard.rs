use std::collections::BTreeSet;

use glam::{DVec3, Vec3};
use laurus_audio::Losses;
use laurus_interface::Speech;
use laurus_physics::Sounds as Stuff;

use super::id;
use crate::{
    beheld::sounds::{
        Ears, HeardInk, kept_apart, lines_of_heard, rows_of_the_corner, said_of_a_sound,
        said_of_sounds, why_in_words,
    },
    sound::told::{Between, Ended, HeardSound, MOST_SOUNDS_TOLD, Muted, Stood, WhyNot},
};

const EARS: Ears = Ears {
    at: DVec3::ZERO,
    ahead: Vec3::NEG_Z,
    up: Vec3::Y,
};

fn sound(at: Option<DVec3>) -> HeardSound {
    HeardSound {
        of: None,
        id: Some(id("bell")),
        file: "bell.wav".to_owned(),
        stood: at.map(|at| Stood {
            at,
            metres: at.length(),
        }),
        decibels: Some(-12.0),
        losses: Some(Losses {
            by_distance: 12.0,
            ..Losses::default()
        }),
        round: None,
        between: Vec::new(),
        why_not: None,
    }
}

fn wooden_wall(at: DVec3) -> Between {
    Between {
        at,
        thing: Some(id("wall")),
        stuff: Stuff::Wood,
    }
}

fn lines(row: &HeardSound) -> Vec<([DVec3; 2], HeardInk)> {
    lines_of_heard(std::slice::from_ref(row), EARS, &|_| 0.01)
}

fn touching(lines: &[([DVec3; 2], HeardInk)], at: DVec3) -> usize {
    lines.iter().filter(|(ends, _)| ends.contains(&at)).count()
}

#[test]
fn every_reason_has_words_of_its_own() {
    let speech = Speech::default();
    let reasons = [
        WhyNot::NotPlaying,
        WhyNot::Ended(Ended::RanOut),
        WhyNot::Ended(Ended::FadedOut),
        WhyNot::Ended(Ended::TooSoon { apart: 2.0 }),
        WhyNot::Ended(Ended::Missing),
        WhyNot::NamesNoFile,
        WhyNot::NothingOfTheStorm,
        WhyNot::BeingRead,
        WhyNot::VideoPaused,
        WhyNot::WorldPaused,
        WhyNot::TimeStopped,
        WhyNot::Muted(Muted::Everything),
        WhyNot::Muted(Muted::ItsGroup),
        WhyNot::Muted(Muted::ThePlay),
        WhyNot::OnlyUnderWater,
        WhyNot::FadedOut,
        WhyNot::TooQuiet,
        WhyNot::AtOnce { most: 3 },
        WhyNot::LouderTookTheVoices,
        WhyNot::NoVoiceFree,
        WhyNot::NotBroughtIn,
        WhyNot::WaitsToComeIn,
    ];

    let said: BTreeSet<String> = reasons
        .into_iter()
        .map(|why| why_in_words(&speech, why))
        .collect();

    assert_eq!(said.len(), reasons.len(), "{said:?}");
    assert!(
        said.iter()
            .all(|said| !said.contains("engine.") && !said.contains('{')),
        "{said:?}"
    );
}

#[test]
fn a_sound_is_said_with_its_file_what_it_loses_and_what_it_comes_through() {
    let speech = Speech::default();
    let row = HeardSound {
        between: vec![wooden_wall(DVec3::new(0.0, 0.0, -2.0))],
        ..sound(Some(DVec3::new(0.0, 0.0, -4.0)))
    };

    let said = said_of_a_sound(&speech, &row);

    for word in ["bell", "bell.wav", "4.0", "-12.0", "12.0", "wall", "wood"] {
        assert!(said.contains(word), "{word}: {said}");
    }

    assert!(!said.contains("engine.") && !said.contains('{'), "{said}");
}

#[test]
fn what_is_said_is_bounded_and_says_how_many_more_there_are() {
    let speech = Speech::default();
    let rows = vec![sound(None); MOST_SOUNDS_TOLD + 7];

    let said = said_of_sounds(&speech, &rows);
    let corner = rows_of_the_corner(&speech, &rows);

    assert_eq!(said.len(), MOST_SOUNDS_TOLD + 1);
    assert!(said.last().expect("a row").contains('7'), "{said:?}");
    assert_eq!(corner.len(), MOST_SOUNDS_TOLD + 1);
    assert_eq!(said_of_sounds(&speech, &[]).len(), 1);
}

#[test]
fn a_line_is_whole_where_nothing_is_between_and_broken_past_what_is_met() {
    let source = DVec3::new(0.0, 0.0, -10.0);
    let met = DVec3::new(0.0, -0.2, -5.0);

    let clear = lines(&sound(Some(source)));
    let shut = lines(&HeardSound {
        between: vec![wooden_wall(met)],
        ..sound(Some(source))
    });

    assert!(clear.iter().all(|(_, ink)| *ink == HeardInk::Heard));
    assert_eq!(touching(&clear, source), 1);
    assert!(
        shut.iter()
            .any(|(ends, ink)| *ends == [source, met] && *ink == HeardInk::Heard)
    );
    assert!(
        shut.iter()
            .filter(|(_, ink)| *ink == HeardInk::ShutOff)
            .count()
            > 2
    );
    assert!(shut.iter().any(|(_, ink)| *ink == HeardInk::Met));
}

#[test]
fn a_sound_heard_round_an_edge_has_its_line_go_by_way_of_it() {
    let source = DVec3::new(-4.0, 0.0, -6.0);
    let round = DVec3::new(-1.0, 0.0, -3.0);

    let lines = lines(&HeardSound {
        round: Some(round),
        ..sound(Some(source))
    });

    assert_eq!(touching(&lines, round), 2);
    assert!(lines.iter().any(|(ends, _)| *ends == [source, round]));
}

#[test]
fn what_is_not_heard_is_told_by_its_mark_as_well_as_its_colour() {
    let source = DVec3::new(0.0, 0.0, -10.0);
    let silent = HeardSound {
        decibels: None,
        why_not: Some(WhyNot::NotPlaying),
        ..sound(Some(source))
    };

    let of_the_silent = lines(&silent);
    let of_the_heard = lines(&sound(Some(source)));

    assert!(
        of_the_silent
            .iter()
            .all(|(_, ink)| *ink == HeardInk::Silent)
    );
    assert_eq!(of_the_silent.len(), 3);
    assert!(of_the_heard.len() > of_the_silent.len());
    assert!(lines(&sound(None)).is_empty());
}

#[test]
fn of_words_that_would_lie_over_each_other_the_louder_is_kept() {
    let boxes = [
        [0.0, 0.0, 10.0, 5.0],
        [8.0, 2.0, 20.0, 7.0],
        [12.0, 0.0, 30.0, 1.0],
    ];

    assert_eq!(kept_apart(&boxes), [true, false, true]);
}
