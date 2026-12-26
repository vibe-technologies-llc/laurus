use std::{sync::Arc, time::Duration};

use laurus_audio::{Clip, Piece};
use laurus_scene::Written;
use laurus_script::{Script, Scripts};

use super::{A_TWENTIETH, EARS, Room, Sound, at};
use crate::{
    preferences::Volumes,
    sound::{VOICES, ways::GivesWay},
};

const RATE: u32 = 48_000;
const AMBIENCE: &str = "ambience";
const EFFECTS: &str = "effects";
const TWELVE_DECIBELS_DOWN: f32 = 0.251_188_64;

pub(super) fn a_clip(seconds: f32, loud: f32) -> Piece {
    let samples = (0..(RATE as f32 * seconds) as usize)
        .map(|frame| loud * (frame as f32 * std::f32::consts::TAU / 48.0).sin())
        .collect();

    Piece::Clip(Arc::new(Clip::of(RATE, 1, samples).expect("a clip")))
}

fn humming() -> Written {
    at([0.0; 3]).with(&Sound {
        file: "hum.wav".to_owned(),
        loops: true,
        everywhere: true,
        group: AMBIENCE.to_owned(),
        ..Sound::default()
    })
}

fn silence_that_counts(group: &str, metres: f64) -> Written {
    at([0.0, 0.0, -metres]).with(&Sound {
        file: "hush.wav".to_owned(),
        plays: false,
        group: group.to_owned(),
        ..Sound::default()
    })
}

fn makes_way(to: &str, by: f32) -> Written {
    Written::default().with(&GivesWay {
        group: AMBIENCE.to_owned(),
        to: to.to_owned(),
        by,
        over: 0.2,
        comes_back_over: 0.5,
    })
}

fn a_room(entities: impl IntoIterator<Item = (&'static str, Written)>) -> Room {
    let mut room = Room::with(entities.into_iter().chain([("hum", humming())]));

    room.sounds.lends("hum.wav", &a_clip(1.0, 0.25));
    room.sounds.lends("hush.wav", &a_clip(2.0, 0.0));

    room
}

fn settles_at(room: &mut Room) -> f32 {
    for _ in 0..20 {
        room.passes(true);
    }

    room.passes(true)
}

fn share_left(entities: impl IntoIterator<Item = (&'static str, Written)>, voices: &[&str]) -> f32 {
    let mut room = a_room(entities);

    let whole = settles_at(&mut room);

    for voice in voices {
        room.sound(voice).plays = true;
    }

    settles_at(&mut room) / whole
}

fn is_near(found: f32, wanted: f32) -> bool {
    (found / wanted - 1.0).abs() < 0.01
}

fn is_whole(share: f32) -> bool {
    (share - 1.0).abs() < 1e-5
}

#[test]
fn a_group_sinks_by_what_is_said_while_a_voice_is_heard_and_comes_back_after_it() {
    let mut room = a_room([
        ("voice", silence_that_counts(VOICES, 1.0)),
        ("way", makes_way(VOICES, 12.0)),
    ]);

    let whole = settles_at(&mut room);

    room.sound("voice").plays = true;

    let sunk: Vec<f32> = (0..40).map(|_| room.passes(true) / whole).collect();

    assert!(!is_near(sunk[1], TWELVE_DECIBELS_DOWN) && sunk[1] < 0.9);
    assert!(is_near(sunk[7], TWELVE_DECIBELS_DOWN), "{sunk:?}");
    assert!(is_near(sunk[36], TWELVE_DECIBELS_DOWN), "{sunk:?}");

    let back: Vec<f32> = (0..16).map(|_| room.passes(true) / whole).collect();

    assert!(!room.sound("voice").plays);
    assert!(back.windows(2).all(|two| two[1] >= two[0] - 1e-3));
    assert!(back[3] < 0.95, "{back:?}");
    assert!(is_near(back[15], 1.0), "{back:?}");
}

#[test]
fn nothing_gives_way_unless_a_game_says_so_and_then_only_the_group_it_names() {
    let voice = || ("voice", silence_that_counts(VOICES, 1.0));
    let for_effects = GivesWay {
        group: EFFECTS.to_owned(),
        ..GivesWay::default()
    };

    let unsaid = share_left([voice()], &["voice"]);
    let said_of_another = share_left(
        [voice(), ("way", Written::default().with(&for_effects))],
        &["voice"],
    );

    assert!(is_whole(unsaid) && is_whole(said_of_another));
}

#[test]
fn a_voice_that_nobody_hears_makes_nothing_give_way() {
    let heard_from = |metres: f64| {
        share_left(
            [
                ("voice", silence_that_counts(VOICES, metres)),
                ("way", makes_way(VOICES, 12.0)),
            ],
            &["voice"],
        )
    };

    assert!(is_near(heard_from(8.0), TWELVE_DECIBELS_DOWN));
    assert!(is_whole(heard_from(12.0)));
}

#[test]
fn a_voice_turned_down_by_the_person_or_held_still_makes_nothing_give_way() {
    let mut room = a_room([
        ("voice", silence_that_counts(VOICES, 1.0)),
        ("way", makes_way(VOICES, 12.0)),
    ]);

    let whole = settles_at(&mut room);

    room.sound("voice").plays = true;
    room.game.world.resource_mut::<Volumes>().set(VOICES, 0.0);

    assert!(is_near(settles_at(&mut room), whole));

    room.game.world.insert_resource(Volumes::default());
    room.sound("voice").loops = true;
    room.sound("voice").plays = true;

    let quiet = settles_at(&mut room);

    room.game
        .world
        .resource_mut::<Scripts>()
        .read("stops.rhai", "fn begins() { slow_down(0.0, 9.0, 0.0); }")
        .expect("a script");
    room.game.world.spawn(Script {
        file: "stops.rhai".to_owned(),
        ..Script::default()
    });

    let held_still = settles_at(&mut room);

    assert!(is_near(quiet, whole * TWELVE_DECIBELS_DOWN));
    assert!(is_near(held_still, whole), "{held_still} {whole}");
}

#[test]
fn of_several_ways_at_once_the_deepest_counts_and_never_their_sum() {
    let left = share_left(
        [
            ("voice", silence_that_counts(VOICES, 1.0)),
            ("shot", silence_that_counts(EFFECTS, 1.0)),
            ("to-voices", makes_way(VOICES, 6.0)),
            ("to-voices-too", makes_way(VOICES, 9.0)),
            ("to-shots", makes_way(EFFECTS, 12.0)),
        ],
        &["voice", "shot"],
    );

    assert!(is_near(left, TWELVE_DECIBELS_DOWN), "{left}");
}

#[test]
fn what_a_person_turned_down_stays_turned_down_beneath_a_way() {
    let mut room = a_room([
        ("voice", silence_that_counts(VOICES, 1.0)),
        ("way", makes_way(VOICES, 12.0)),
    ]);

    let whole = settles_at(&mut room);

    room.sound("voice").plays = true;
    room.game.world.resource_mut::<Volumes>().set(AMBIENCE, 0.5);

    let of_the_group = room.game.world.resource::<Volumes>().share(AMBIENCE);
    let left = settles_at(&mut room) / whole;

    assert!(of_the_group < 0.6);
    assert!(is_near(left, of_the_group * TWELVE_DECIBELS_DOWN), "{left}");
}

#[test]
fn a_script_changes_how_far_a_group_gives_way_as_it_plays() {
    let mut room = a_room([
        ("voice", silence_that_counts(VOICES, 1.0)),
        ("way", makes_way(VOICES, 12.0)),
    ]);

    let whole = settles_at(&mut room);
    let way = room.entity("way");

    room.sound("voice").plays = true;
    settles_at(&mut room);

    room.game.world.get_mut::<GivesWay>(way).expect("a way").by = 0.0;

    assert!(is_near(settles_at(&mut room), whole));
}

fn sinking(frames_a_second: u32) -> Vec<f32> {
    let mut room = a_room([
        ("voice", silence_that_counts(VOICES, 1.0)),
        ("way", makes_way(VOICES, 12.0)),
    ]);
    let a_frame = Duration::from_secs(1) / frames_a_second;
    let frames = (RATE / frames_a_second) as usize;
    let mut heard = Vec::new();

    room.passes(true);
    room.sound("voice").plays = true;

    for _ in 0..frames_a_second * 3 {
        let mut samples = vec![0.0; frames * 2];

        room.game.advance(a_frame);
        room.sounds.hear(
            &mut room.game.world,
            Some(&mut room.desk),
            (&EARS, 1.0),
            &[],
            a_frame,
        );
        room.mixer.fill(&mut samples);
        heard.extend(samples.iter().step_by(2));
    }

    heard
}

#[test]
fn a_group_gives_way_without_a_step_between_two_samples_and_alike_at_any_frame_rate() {
    let [at_30, at_60, at_120] = [30, 60, 120].map(sinking);

    let steepest = 0.25 * std::f32::consts::TAU / 48.0;
    let loudest_of_a_tenth = |heard: &[f32]| -> Vec<f32> {
        heard
            .chunks(RATE as usize / 10)
            .map(|tenth| tenth.iter().fold(0.0, |most: f32, one| one.abs().max(most)))
            .collect()
    };

    for heard in [&at_30, &at_60, &at_120] {
        let after_it_began = &heard[RATE as usize / 100..];

        assert!(
            after_it_began
                .windows(2)
                .all(|two| (two[1] - two[0]).abs() < steepest * 1.05)
        );
    }

    for other in [&at_30, &at_120] {
        for (one, other) in loudest_of_a_tenth(&at_60)
            .iter()
            .zip(loudest_of_a_tenth(other))
        {
            assert!((one - other).abs() < 0.03, "{one} {other}");
        }
    }
}

#[test]
fn a_way_that_nothing_is_heard_to_take_leaves_every_sample_as_it_was() {
    let filled = |entities: Vec<(&'static str, Written)>| {
        let mut room = a_room(entities);
        let mut heard = Vec::new();

        for _ in 0..40 {
            let mut samples = vec![0.0; 4800];

            room.game.advance(A_TWENTIETH);
            room.sounds.hear(
                &mut room.game.world,
                Some(&mut room.desk),
                (&EARS, 1.0),
                &[],
                A_TWENTIETH,
            );
            room.mixer.fill(&mut samples);
            heard.extend(samples);
        }

        heard
    };

    assert_eq!(
        filled(vec![("way", makes_way(VOICES, 12.0))]),
        filled(Vec::new())
    );
}
