use laurus_scene::{Known, Place, Written};

use super::{A_TWENTIETH, EARS, FRAMES_OF_A_TWENTIETH, Room, ringing};
use crate::sound::Sound;

fn horn(bearing: f32, sound: Sound) -> Written {
    Written::default()
        .with(&Place {
            at: [0.0, 0.0, -4.0],
            bearing,
            ..Place::default()
        })
        .with(&sound)
}

fn narrow() -> Sound {
    Sound {
        loops: true,
        narrows_to: 90.0,
        ..ringing()
    }
}

fn mixed(room: &mut Room) -> Vec<f32> {
    let mut samples = vec![0.0; FRAMES_OF_A_TWENTIETH * 2];

    for _ in 0..3 {
        room.game.advance(A_TWENTIETH);
        room.sounds.hear(
            &mut room.game.world,
            Some(&mut room.desk),
            (&EARS, 1.0),
            &[],
            A_TWENTIETH,
        );
        room.mixer.fill(&mut samples);
    }

    samples
}

fn samples_of(written: Written) -> Vec<f32> {
    mixed(&mut Room::with([("horn", written)]))
}

fn strength(samples: &[f32]) -> f32 {
    (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt()
}

#[test]
fn a_sound_that_is_all_round_is_heard_to_the_sample_however_it_is_turned() {
    let as_ever = Sound {
        loops: true,
        ..ringing()
    };
    let said_to_be_all_round = Sound {
        narrows_to: 360.0,
        behind: 60.0,
        ..as_ever.clone()
    };

    let plain = samples_of(horn(0.0, as_ever));

    assert!(strength(&plain) > 0.01);
    assert_eq!(samples_of(horn(0.0, said_to_be_all_round.clone())), plain);
    assert_eq!(samples_of(horn(90.0, said_to_be_all_round)), plain);
}

#[test]
fn a_sound_faces_the_way_its_entity_looks() {
    let toward = strength(&samples_of(horn(180.0, narrow())));
    let away = strength(&samples_of(horn(0.0, narrow())));
    let plain = strength(&samples_of(horn(0.0, ringing())));

    assert!((toward / plain - 1.0).abs() < 1e-3, "{toward} {plain}");
    assert!(away < 0.6 * toward, "{away} {toward}");
}

#[test]
fn a_sound_turned_about_while_it_plays_is_quieter_from_then_on() {
    let mut room = Room::with([("horn", horn(180.0, narrow()))]);

    let toward = strength(&mixed(&mut room));
    let entity = room
        .game
        .world
        .resource::<Known>()
        .entity(&laurus_scene::Id::new("horn").expect("an id"))
        .expect("a horn");

    room.game
        .world
        .get_mut::<Place>(entity)
        .expect("a place")
        .bearing = 0.0;

    mixed(&mut room);

    let away = strength(&mixed(&mut room));

    assert!(away < 0.6 * toward, "{away} {toward}");
}

#[test]
fn what_facing_takes_from_a_sound_is_told_with_the_other_losses() {
    let mut room = Room::with([("horn", horn(0.0, narrow()))]);

    room.sounds.is_told_of(true);
    mixed(&mut room);

    let losses = room.sounds.told()[0].losses.expect("losses");

    assert!(losses.by_facing > 6.0, "{losses:?}");
}

#[test]
fn a_sound_heard_everywhere_faces_no_way() {
    let everywhere = Sound {
        everywhere: true,
        ..narrow()
    };

    assert_eq!(
        samples_of(horn(0.0, everywhere.clone())),
        samples_of(horn(180.0, everywhere))
    );
}
