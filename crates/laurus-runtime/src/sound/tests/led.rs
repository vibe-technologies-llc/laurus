use std::sync::Arc;

use laurus_audio::{Clip, Piece};
use laurus_scene::{Clock, Id, Known, Place};
use laurus_script::{Faults, Script, Scripts};

use super::{A_TWENTIETH, Held, Room, at};
use crate::sound::{GoesWhenHeard, Sound};

const SECONDS_OF_THE_HUM: f64 = 10.0;

fn hum() -> Arc<Clip> {
    let rate = 8000;
    let frames = (f64::from(rate) * SECONDS_OF_THE_HUM) as usize;
    let samples = (0..frames)
        .map(|frame| 0.5 * (frame as f32 * 0.7).sin())
        .collect();

    Arc::new(Clip::of(rate, 1, samples).expect("a clip"))
}

fn humming() -> Sound {
    Sound {
        file: "hum.wav".to_owned(),
        ..Sound::default()
    }
}

fn led_by(script: &str, sounds: &[(&'static str, Sound)]) -> Room {
    let entities = sounds
        .iter()
        .map(|(name, sound)| (*name, at([0.0, 0.0, -1.0]).with(sound)))
        .chain([("told", at([0.0; 3]))]);

    let mut room = Room::with(entities);

    for file in ["hum.wav", "knock.wav"] {
        room.sounds
            .pieces
            .insert(file.to_owned(), Held::Here(Piece::Clip(hum())));
    }

    let world = &mut room.game.world;

    world
        .resource_mut::<Scripts>()
        .read("leads.rhai", script)
        .expect("a script");
    world.spawn(Script {
        file: "leads.rhai".to_owned(),
        ..Script::default()
    });

    room
}

fn at_frame(frame: u32, does: &str) -> String {
    format!(
        "let frame = 0;\nfn each_frame(seconds) {{ frame += 1; let hum = find(\"hum\"); if frame == {frame} {{ {does} }} }}"
    )
}

fn told(room: &mut Room) -> [f64; 3] {
    let world = &room.game.world;
    let entity = world
        .resource::<Known>()
        .entity(&Id::new("told").expect("an id"))
        .expect("who is told");

    world.get::<Place>(entity).expect("a place").at
}

fn passes(room: &mut Room, frames: usize, with_a_desk: bool) -> f32 {
    (0..frames).fold(0.0, |_, _| room.passes(with_a_desk))
}

fn faults(room: &Room) -> Vec<String> {
    let faults = &room.game.world.resource::<Faults>().0;

    faults.iter().map(|fault| format!("{fault:?}")).collect()
}

fn ringing_now(room: &mut Room) -> usize {
    room.game
        .world
        .query::<&GoesWhenHeard>()
        .iter(&room.game.world)
        .count()
}

const TELLS: &str = "fn each_frame(seconds) { let hum = find(\"hum\"); let lasts = sound_lasts(hum); \
                     let told = find(\"told\"); told.place.at = vec(sound_at(hum), if lasts == () { -1.0 } else { lasts }, 0.0); }";

#[test]
fn a_script_asks_how_far_a_sound_is_and_how_long_with_or_without_a_device() {
    for with_a_desk in [true, false] {
        let mut room = led_by(TELLS, &[("hum", humming())]);

        passes(&mut room, 11, with_a_desk);

        let [stands, lasts, _] = told(&mut room);

        assert!((stands - 0.5).abs() < 0.06, "{stands}");
        assert!((lasts - SECONDS_OF_THE_HUM).abs() < 1e-6, "{lasts}");
        assert!(faults(&room).is_empty());
    }
}

#[test]
fn a_sound_is_sent_to_a_place_held_within_it() {
    for (asked, stands_after) in [("4.0", 4.05), ("-3.0", 0.05)] {
        let script = format!(
            "let frame = 0;\nfn each_frame(seconds) {{ frame += 1; let hum = find(\"hum\"); if frame == 4 {{ seek_sound(hum, {asked}); let told = find(\"told\"); told.place.at = vec(sound_at(hum), 0.0, 0.0); }} }}"
        );
        let mut room = led_by(&script, &[("hum", humming())]);

        passes(&mut room, 4, true);

        let [just_sent, ..] = told(&mut room);
        let stands = room
            .sounds
            .playing
            .values()
            .map(|playing| playing.seconds)
            .next()
            .expect("it plays");

        assert!(
            (just_sent - (stands_after - 0.05)).abs() < 1e-6,
            "{asked} {just_sent}"
        );
        assert!((stands - stands_after).abs() < 1e-3, "{asked} {stands}");
        assert!(passes(&mut room, 2, true) > 0.01, "{asked}");
        assert!(faults(&room).is_empty(), "{asked}");
    }
}

#[test]
fn a_sound_is_not_sent_to_what_is_no_number() {
    let mut room = led_by(
        &at_frame(3, "seek_sound(hum, 0.0 / 0.0);"),
        &[("hum", humming())],
    );

    passes(&mut room, 4, true);

    let stands = room
        .sounds
        .playing
        .values()
        .map(|playing| playing.seconds)
        .next()
        .expect("it plays");

    assert!((stands - 0.2).abs() < 1e-3, "{stands}");
    assert_eq!(faults(&room).len(), 1);
}

#[test]
fn a_sound_sent_past_its_end_is_over() {
    let mut room = led_by(
        &at_frame(3, "seek_sound(hum, 100.0);"),
        &[("hum", humming())],
    );

    passes(&mut room, 5, true);

    assert!(!room.sound("hum").plays);
}

#[test]
fn a_loop_sent_past_its_end_goes_round() {
    let looping = Sound {
        loops: true,
        ..humming()
    };
    let mut room = led_by(&at_frame(3, "seek_sound(hum, 24.0);"), &[("hum", looping)]);

    passes(&mut room, 3, false);

    let stands = room
        .sounds
        .playing
        .values()
        .map(|playing| playing.seconds)
        .next()
        .expect("it plays");

    assert!((stands - 4.05).abs() < 1e-3, "{stands}");
}

#[test]
fn a_sound_fades_by_degrees_and_stays_as_loud_as_it_was_faded_to() {
    let mut room = led_by(
        &at_frame(10, "fade_sound(hum, -20.0, 1.0);"),
        &[("hum", humming())],
    );

    let loud = passes(&mut room, 9, true);
    let half = passes(&mut room, 11, true);
    let quiet = passes(&mut room, 20, true);

    assert!((half / loud - 0.55).abs() < 0.08, "{half} of {loud}");
    assert!((quiet / loud - 0.1).abs() < 0.01, "{quiet} of {loud}");
    assert!(room.sound("hum").plays);
    assert_eq!(room.sound("hum").decibels, 0.0);
    assert_eq!(room.sound("hum").faded_by, -20.0);
}

#[test]
fn a_sound_faded_out_stops_when_it_is_silent_with_or_without_a_device() {
    for with_a_desk in [true, false] {
        let mut room = led_by(
            &at_frame(3, "fade_out_sound(hum, 0.5);"),
            &[("hum", humming())],
        );

        passes(&mut room, 11, with_a_desk);

        assert!(room.sound("hum").plays, "{with_a_desk}");

        passes(&mut room, 3, with_a_desk);

        let sound = room.sound("hum");

        assert!(!sound.plays, "{with_a_desk}");
        assert_eq!(
            (sound.faded_by, sound.fades_over, sound.stops_faded),
            (0.0, 0.0, false)
        );
    }
}

#[test]
fn a_fade_stands_while_the_world_does() {
    let mut room = led_by(
        &at_frame(3, "fade_out_sound(hum, 0.5);"),
        &[("hum", humming())],
    );

    passes(&mut room, 5, true);
    room.game.world.resource_mut::<Clock>().is_paused = true;
    passes(&mut room, 30, true);

    assert!(room.sound("hum").plays);
}

#[test]
fn a_sound_faded_to_nothing_may_be_faded_in_in_the_same_step() {
    let mut room = led_by(
        &at_frame(
            3,
            "hum.sound.plays = true; fade_sound(hum, -100.0, 0.0); fade_sound(hum, 0.0, 1.0);",
        ),
        &[(
            "hum",
            Sound {
                plays: false,
                ..humming()
            },
        )],
    );

    let early = passes(&mut room, 5, true);
    let late = passes(&mut room, 30, true);

    assert!(early < late * 0.4, "{early} then {late}");
    assert!(late > 0.1, "{late}");
}

#[test]
fn numbers_no_sound_takes_are_refused() {
    for does in [
        "fade_sound(hum, 100.0, 1.0);",
        "fade_sound(hum, 0.0 / 0.0, 1.0);",
        "fade_sound(hum, 0.0, -1.0);",
        "fade_sound(hum, 0.0, 1.0 / 0.0);",
        "fade_out_sound(hum, -1.0);",
        "play(\"hum.wav\", vec(0, 0, 0), 0, #{ apart: -1.0 });",
        "play(\"hum.wav\", vec(0, 0, 0), 0, #{ at_once: 0.0 / 0.0 });",
        "play(\"hum.wav\", vec(0, 0, 0), 0, #{ aloud: true });",
    ] {
        let mut room = led_by(&at_frame(2, does), &[("hum", humming())]);

        passes(&mut room, 3, true);

        let faults = faults(&room);

        assert_eq!(faults.len(), 1, "{does}");
        assert!(
            faults[0].contains("cannot be put") || faults[0].contains("has to be a number"),
            "{does} {faults:?}"
        );
        assert_eq!(room.sound("hum").faded_by, 0.0, "{does}");
    }
}

#[test]
fn only_so_many_of_one_file_are_heard_at_once_and_they_are_the_loudest() {
    let script = at_frame(
        2,
        "for near in 1..=6 { play(\"hum.wav\", vec(0, 0, -near), 0, #{ at_once: 2 }); }",
    );
    let mut room = led_by(&script, &[]);

    passes(&mut room, 3, true);

    assert_eq!(ringing_now(&mut room), 6);
    assert_eq!(room.desk.voices_taken(), 2);
}

#[test]
fn a_file_does_not_begin_again_sooner_than_it_may() {
    for with_a_desk in [true, false] {
        let script = "let frame = 0;\nfn each_frame(seconds) { frame += 1; \
                      if frame == 2 || frame == 4 || frame == 12 { for i in 0..10 { \
                      play(\"hum.wav\", vec(0, 0, -1), 0, #{ apart: 0.3 }); } } }";
        let mut room = led_by(script, &[]);

        passes(&mut room, 3, with_a_desk);

        assert_eq!(ringing_now(&mut room), 1, "{with_a_desk}");

        passes(&mut room, 3, with_a_desk);

        assert_eq!(ringing_now(&mut room), 1, "{with_a_desk}");

        passes(&mut room, 8, with_a_desk);

        assert_eq!(ringing_now(&mut room), 2, "{with_a_desk}");
    }
}

#[test]
fn what_is_counted_unheard_is_led_as_what_is_heard() {
    let script = "let frame = 0;\nfn each_frame(seconds) { frame += 1; let hum = find(\"hum\"); \
                  if frame == 2 { seek_sound(hum, 4.0); fade_out_sound(hum, 0.5); \
                  for i in 0..5 { play(\"knock.wav\", vec(0, 0, -1), 0, #{ apart: 1.0 }); } } \
                  let told = find(\"told\"); told.place.at = vec(sound_at(hum), 0.0, 0.0); }";
    let mut room = led_by(script, &[("hum", humming())]);

    let counts = |room: &mut Room, frames: usize| {
        for _ in 0..frames {
            room.game.advance(A_TWENTIETH);
            room.sounds.counts(&mut room.game.world, A_TWENTIETH);
        }
    };

    counts(&mut room, 3);

    let [stands, ..] = told(&mut room);

    assert!((stands - 4.05).abs() < 0.06, "{stands}");
    assert_eq!(ringing_now(&mut room), 1);

    counts(&mut room, 12);

    assert!(!room.sound("hum").plays);
}

#[test]
fn a_fade_found_in_a_scene_or_a_save_is_already_at_its_end() {
    let fading_out = Sound {
        faded_by: -100.0,
        fades_over: 5.0,
        stops_faded: true,
        ..humming()
    };
    let turned_down = Sound {
        faded_by: -20.0,
        fades_over: 5.0,
        ..humming()
    };

    let mut room = Room::with([("hum", at([0.0, 0.0, -1.0]).with(&fading_out))]);

    room.sounds
        .pieces
        .insert("hum.wav".to_owned(), Held::Here(Piece::Clip(hum())));
    passes(&mut room, 1, true);

    assert!(!room.sound("hum").plays);
    assert!(!room.sound("hum").stops_faded);

    let heard = [turned_down, humming()].map(|sound| {
        let mut room = Room::with([("hum", at([0.0, 0.0, -1.0]).with(&sound))]);

        room.sounds
            .pieces
            .insert("hum.wav".to_owned(), Held::Here(Piece::Clip(hum())));
        passes(&mut room, 4, true)
    });

    assert!((heard[0] / heard[1] - 0.1).abs() < 0.01, "{heard:?}");
}
