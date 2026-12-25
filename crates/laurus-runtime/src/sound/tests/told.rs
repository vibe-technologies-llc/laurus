use glam::DVec3;
use laurus_audio::{Ears, MOST_VOICES, Sounding};
use laurus_physics::{Solid, Sounds as Stuff};
use laurus_scene::{Clock, Id, Written};
use laurus_script::{Script, Scripts};

use super::{
    A_TWENTIETH, EARS, FRAMES_OF_A_TWENTIETH, Room, SILENT, at, ringing, under_water::lies_in_a_sea,
};
use crate::{
    preferences::{Volumes, WHOLE},
    sound::{
        Sound,
        storm::{Storm, THUNDER},
        told::{Ended, HeardSound, MOST_SOUNDS_TOLD, Muted, WhyNot, decibels_of},
    },
};

fn looping() -> Sound {
    Sound {
        loops: true,
        ..ringing()
    }
}

fn told(entities: impl IntoIterator<Item = (&'static str, Written)>) -> Room {
    let mut room = Room::with(entities);

    room.sounds.is_told_of(true);
    room
}

fn row<'a>(room: &'a Room, of: &str) -> &'a HeardSound {
    let id = Id::new(of).expect("an id");

    room.sounds
        .told()
        .iter()
        .find(|row| row.id.as_ref() == Some(&id))
        .unwrap_or_else(|| panic!("{of} is not told of: {:?}", room.sounds.told()))
}

fn why_not(room: &Room, of: &str) -> Option<WhyNot> {
    row(room, of).why_not
}

fn passes(room: &mut Room, times: usize) {
    for _ in 0..times {
        room.passes(true);
    }
}

fn near(sound: Sound) -> Written {
    at([0.0, 0.0, -1.0]).with(&sound)
}

fn the_only_reason(sound: Sound) -> Option<WhyNot> {
    let mut room = told([("bell", near(sound))]);

    passes(&mut room, 2);
    why_not(&room, "bell")
}

#[test]
fn a_sound_that_is_heard_has_no_reason_against_it_and_says_where_it_is() {
    let mut room = told([("bell", at([0.0, 0.0, -4.0]).with(&looping()))]);

    passes(&mut room, 2);

    let row = row(&room, "bell");
    let stood = row.stood.expect("it has a place");

    assert_eq!(row.why_not, None);
    assert_eq!(row.file, "bell.wav");
    assert_eq!(stood.at, DVec3::new(0.0, 0.0, -4.0));
    assert!((stood.metres - 4.0).abs() < 1e-9);
}

#[test]
fn how_loud_a_sound_is_told_to_be_is_how_loud_the_mixer_is_handed_it() {
    let loudness_of = |metres: f64, group: f32| {
        let mut room = told([("bell", at([0.0, 0.0, -metres]).with(&looping()))]);

        room.game
            .world
            .resource_mut::<Volumes>()
            .set("effects", group);
        passes(&mut room, 3);

        let row = row(&room, "bell").clone();
        let mut samples = vec![0.0; FRAMES_OF_A_TWENTIETH * 2];

        room.mixer.fill(&mut samples);

        let strength = (samples.iter().map(|sample| sample * sample).sum::<f32>()
            / samples.len() as f32)
            .sqrt();

        (row, strength)
    };
    let (near, near_strength) = loudness_of(2.0, 1.0);
    let (far, far_strength) = loudness_of(8.0, 1.0);
    let (turned_down, _) = loudness_of(2.0, 0.5);

    let apart = near.decibels.expect("loud") - far.decibels.expect("loud");
    let mixed_apart = 20.0 * (near_strength / far_strength).log10();
    let as_heard = EARS.hear(&Sounding {
        at: DVec3::new(0.0, 0.0, -2.0),
        decibels: 0.0,
        pitch: 1.0,
        across: 0.2,
        is_everywhere: false,
        comes_nearer: 0.0,
        passes: laurus_audio::Bands::OPEN,
        bent: None,
        sent: 0.0,
        mirrored: [None; laurus_audio::MOST_REFLECTIONS],
        parted: None,
        faces: None,
        spread: 0.0,
        falls: None,
    });

    assert!((apart - mixed_apart).abs() < 0.3, "{apart} {mixed_apart}");
    assert!(
        (near.decibels.expect("loud") - decibels_of(as_heard.loudness()).expect("loud")).abs()
            < 0.05
    );
    assert!(
        (near.decibels.expect("loud") - turned_down.decibels.expect("loud") - 12.04).abs() < 0.1
    );

    let losses = near.losses.expect("losses");

    assert!((losses.by_distance - 6.02).abs() < 0.01, "{losses:?}");
    assert!(losses.by_what_lies_between.abs() < 0.01);
    assert!(losses.by_the_waters_face.abs() < 0.01);
}

#[test]
fn each_reason_a_sound_is_not_heard_is_told_as_what_it_is() {
    assert_eq!(
        the_only_reason(Sound {
            plays: false,
            ..ringing()
        }),
        Some(WhyNot::NotPlaying)
    );
    assert_eq!(
        the_only_reason(Sound {
            file: String::new(),
            ..ringing()
        }),
        Some(WhyNot::NamesNoFile)
    );
    assert_eq!(
        the_only_reason(Sound {
            decibels: -100.0,
            ..looping()
        }),
        Some(WhyNot::TooQuiet)
    );
    assert_eq!(
        the_only_reason(Sound {
            faded_by: -200.0,
            ..looping()
        }),
        Some(WhyNot::FadedOut)
    );
    assert_eq!(
        the_only_reason(Sound {
            faded_by: -200.0,
            stops_faded: true,
            ..looping()
        }),
        Some(WhyNot::Ended(Ended::FadedOut))
    );
    assert_eq!(
        the_only_reason(Sound {
            everywhere: true,
            everywhere_in: "water".to_owned(),
            ..looping()
        }),
        Some(WhyNot::OnlyUnderWater)
    );
}

#[test]
fn a_sound_that_has_come_to_its_end_is_told_so_from_then_on() {
    let mut room = told([("bell", near(ringing()))]);

    passes(&mut room, 25);

    assert_eq!(why_not(&room, "bell"), Some(WhyNot::Ended(Ended::RanOut)));
}

#[test]
fn a_file_that_is_missing_and_one_still_read_are_told_apart() {
    let mut room = told([(
        "bell",
        near(Sound {
            file: "gone.wav".to_owned(),
            ..Sound::default()
        }),
    )]);

    room.passes(true);

    assert_eq!(why_not(&room, "bell"), Some(WhyNot::BeingRead));

    room.sounds.wait_for_what_is_being_read();
    passes(&mut room, 2);

    assert_eq!(why_not(&room, "bell"), Some(WhyNot::Ended(Ended::Missing)));
}

#[test]
fn one_begun_too_soon_after_its_file_is_told_so() {
    let apart = Sound {
        apart: 10.0,
        ..looping()
    };
    let mut room = told([("first", near(apart.clone())), ("second", near(apart))]);

    passes(&mut room, 2);

    let reasons = [why_not(&room, "first"), why_not(&room, "second")];

    assert!(reasons.contains(&None), "{reasons:?}");
    assert!(
        reasons.contains(&Some(WhyNot::Ended(Ended::TooSoon { apart: 10.0 }))),
        "{reasons:?}"
    );
}

#[test]
fn those_past_the_bound_of_their_file_are_told_so() {
    let bounded = Sound {
        at_once: 1,
        ..looping()
    };
    let mut room = told([
        ("near", at([0.0, 0.0, -1.0]).with(&bounded)),
        ("far", at([0.0, 0.0, -9.0]).with(&bounded)),
    ]);

    passes(&mut room, 2);

    assert_eq!(why_not(&room, "near"), None);
    assert_eq!(why_not(&room, "far"), Some(WhyNot::AtOnce { most: 1 }));
}

fn a_crowd(many: usize) -> Room {
    let names: Vec<&'static str> = (0..many)
        .map(|index| &*format!("bell-{index:03}").leak())
        .collect();

    told(names.into_iter().enumerate().map(|(index, name)| {
        let metres = 1.0 + index as f64 * 0.2;

        (name, at([0.0, 0.0, -metres]).with(&looping()))
    }))
}

#[test]
fn past_the_voices_the_softest_are_told_to_be_left_out_and_all_are_told_in_order() {
    let mut room = a_crowd(MOST_VOICES + 3);

    passes(&mut room, 3);

    let rows = room.sounds.told();

    assert_eq!(rows.len(), MOST_VOICES + 3);
    assert_eq!(
        rows.iter()
            .filter(|row| row.why_not == Some(WhyNot::LouderTookTheVoices))
            .count(),
        3
    );
    assert_eq!(row(&room, "bell-000").why_not, None);
    assert_eq!(
        rows[0].id.as_ref().map(ToString::to_string),
        Some("bell-000".to_owned())
    );
    assert!(MOST_SOUNDS_TOLD < rows.len());
}

#[test]
fn a_group_or_all_volume_turned_down_is_told_as_which() {
    let reason_with = |named: &str, volume: f32| {
        let mut room = told([("bell", near(looping()))]);

        assert!(room.game.world.resource_mut::<Volumes>().set(named, 0.0));

        room.heard_at(true, volume);
        room.heard_at(true, volume);
        why_not(&room, "bell")
    };

    assert_eq!(
        reason_with("effects", 1.0),
        Some(WhyNot::Muted(Muted::ItsGroup))
    );
    assert_eq!(
        reason_with(WHOLE, 1.0),
        Some(WhyNot::Muted(Muted::Everything))
    );
    assert_eq!(
        reason_with("music", 0.0),
        Some(WhyNot::Muted(Muted::ThePlay))
    );
}

#[test]
fn a_world_paused_or_stopped_for_a_moment_is_told_so() {
    let mut room = told([("bell", near(looping()))]);

    passes(&mut room, 2);
    room.game.world.resource_mut::<Clock>().is_paused = true;
    room.passes(true);

    assert_eq!(why_not(&room, "bell"), Some(WhyNot::WorldPaused));

    room.game.world.resource_mut::<Clock>().is_paused = false;
    room.game
        .world
        .resource_mut::<Scripts>()
        .read("stops.rhai", "fn begins() { slow_down(0.0, 0.5, 0.0); }")
        .expect("a script");
    room.game.world.spawn(Script {
        file: "stops.rhai".to_owned(),
        ..Script::default()
    });
    passes(&mut room, 3);

    assert_eq!(why_not(&room, "bell"), Some(WhyNot::TimeStopped));
}

#[test]
fn a_storm_with_no_weather_to_make_it_is_told_to_make_nothing() {
    let mut room = told([(
        "sky",
        near(looping()).with(&Storm {
            of: THUNDER.to_owned(),
            ..Storm::default()
        }),
    )]);

    passes(&mut room, 2);

    assert_eq!(why_not(&room, "sky"), Some(WhyNot::NothingOfTheStorm));
}

#[test]
fn a_wall_in_between_is_met_and_named_with_its_stuff_and_takes_its_share() {
    let wall = at([0.0, 0.0, -5.0]).with(&Solid {
        size: [40.0, 40.0, 0.5],
        sounds_like: "wood".to_owned(),
        ..Solid::default()
    });
    let mut room = told([
        ("bell", at([0.0, 0.0, -10.0]).with(&looping())),
        ("wall", wall),
    ]);

    passes(&mut room, 3);

    let row = row(&room, "bell");
    let losses = row.losses.expect("losses");

    assert_eq!(row.between.len(), 1, "{row:?}");
    assert_eq!(row.between[0].stuff, Stuff::Wood);
    assert_eq!(row.between[0].thing, Some(Id::new("wall").expect("an id")));
    assert!((row.between[0].at.z - -5.25).abs() < 0.01, "{row:?}");
    assert!(losses.by_what_lies_between > 10.0, "{losses:?}");
    assert_eq!(row.round, None);
}

#[test]
fn a_sound_heard_through_an_opening_is_told_to_come_round_by_it() {
    let pane = |middle: f64, wide: f64| {
        at([middle, 0.0, -3.0]).with(&Solid {
            size: [wide, 20.0, 0.3],
            ..Solid::default()
        })
    };
    let mut room = told([
        ("bell", at([-4.0, 0.0, -6.0]).with(&looping())),
        ("left", pane(-6.0, 10.0)),
        ("right", pane(6.0, 10.0)),
    ]);

    passes(&mut room, 4);

    let row = row(&room, "bell");
    let round = row.round.unwrap_or_else(|| panic!("not round: {row:?}"));

    assert!(!row.between.is_empty());

    let of_the_edge = DVec3::new(-1.0, round.y, -3.0);

    assert!(round.distance(of_the_edge) < 1.0, "{round}");
}

#[test]
fn showing_what_is_heard_changes_nothing_that_is_heard() {
    let wall = at([0.0, 0.0, -5.0]).with(&Solid {
        size: [6.0, 6.0, 0.5],
        ..Solid::default()
    });
    let heard = |is_told: bool| {
        let bounded = Sound {
            at_once: 2,
            apart: 0.3,
            ..looping()
        };
        let mut room = Room::with([
            ("a", at([0.0, 0.0, -10.0]).with(&bounded)),
            ("b", at([2.0, 0.0, -3.0]).with(&ringing())),
            ("c", at([-3.0, 1.0, -7.0]).with(&looping())),
            ("wall", wall.clone()),
        ]);

        room.sounds.is_told_of(is_told);

        let mut all = Vec::new();

        for _ in 0..30 {
            let mut samples = vec![0.0; FRAMES_OF_A_TWENTIETH * 2];

            room.game.advance(A_TWENTIETH);
            room.sounds.hear(
                &mut room.game.world,
                Some(&mut room.desk),
                (&EARS, 1.0),
                &[],
                A_TWENTIETH,
            );
            room.mixer.fill(&mut samples);
            all.extend(samples);
        }

        let playing: Vec<bool> = ["a", "b", "c"]
            .into_iter()
            .map(|name| room.sound(name).plays)
            .collect();

        (all, playing, room.sounds.told().len())
    };
    let [(shown, played, told), (unshown, plays, untold)] = [true, false].map(heard);

    assert_eq!(shown, unshown);
    assert_eq!(played, plays);
    assert_eq!(told, 3);
    assert_eq!(untold, 0);
    assert!(shown.iter().any(|sample| sample.abs() > SILENT));
}

#[test]
fn what_is_told_is_dropped_once_it_is_no_longer_shown() {
    let mut room = told([("bell", near(looping()))]);

    room.passes(true);

    assert_eq!(room.sounds.told().len(), 1);

    room.sounds.is_told_of(false);
    room.passes(true);

    assert!(room.sounds.told().is_empty());
}

#[test]
fn with_no_sink_what_would_be_heard_is_told_as_it_would_be_with_one() {
    let told_with = |with_a_desk: bool| {
        let mut room = told([("bell", at([0.0, 0.0, -4.0]).with(&looping()))]);

        for _ in 0..3 {
            room.passes(with_a_desk);
        }

        row(&room, "bell").clone()
    };

    let [with, without] = [true, false].map(told_with);

    assert_eq!(with.why_not, None);
    assert_eq!(without.why_not, None);
    assert_eq!(with.decibels, without.decibels);
    assert_eq!(with.losses, without.losses);
}

#[test]
fn a_sound_in_the_water_heard_from_the_air_is_told_what_the_face_takes_of_it() {
    let mut room = lies_in_a_sea([("bell", at([0.0, -3.0, -10.0]).with(&looping()))]);
    let ears = Ears {
        at: DVec3::Y * 3.0,
        ..EARS
    };

    room.sounds.is_told_of(true);

    for _ in 0..3 {
        room.game.advance(A_TWENTIETH);
        room.sounds.hear(
            &mut room.game.world,
            Some(&mut room.desk),
            (&ears, 1.0),
            &[],
            A_TWENTIETH,
        );
    }

    let losses = row(&room, "bell").losses.expect("losses");

    assert!(losses.by_the_waters_face > 20.0, "{losses:?}");
}

#[test]
fn a_sound_that_has_to_wait_for_a_voice_is_told_so() {
    let mut room = a_crowd(MOST_VOICES * 2);

    passes(&mut room, 3);

    let at_the_other_end = Ears {
        at: DVec3::new(0.0, 0.0, -1.0 - (MOST_VOICES * 2) as f64 * 0.2),
        ..EARS
    };

    room.game.advance(A_TWENTIETH);
    room.sounds.hear(
        &mut room.game.world,
        Some(&mut room.desk),
        (&at_the_other_end, 1.0),
        &[],
        A_TWENTIETH,
    );

    assert!(
        room.sounds
            .told()
            .iter()
            .any(|row| row.why_not == Some(WhyNot::NoVoiceFree)),
        "{:?}",
        room.sounds.told()
    );
}
