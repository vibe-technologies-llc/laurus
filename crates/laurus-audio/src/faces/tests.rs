use std::sync::Arc;

use glam::{DVec3, Vec3};

use super::Faces;
use crate::{
    Bands, Bent, Clip, Desk, Ears, Heard, MOST_REFLECTIONS, Mirrored, Mixer, Piece, RATE, Sounding,
    desk_and_mixer,
};

const EARS: Ears = Ears {
    at: DVec3::ZERO,
    ahead: Vec3::NEG_Z,
    up: Vec3::Y,
};
const HORN: DVec3 = DVec3::new(0.0, 0.0, -10.0);
const TOWARD_THE_EARS: Vec3 = Vec3::Z;
const AWAY_FROM_THE_EARS: Vec3 = Vec3::NEG_Z;

fn horn(faces: Option<Faces>) -> Sounding {
    Sounding {
        at: HORN,
        decibels: 0.0,
        pitch: 1.0,
        across: 0.2,
        is_everywhere: false,
        comes_nearer: 0.0,
        passes: Bands::OPEN,
        bent: None,
        sent: 0.5,
        mirrored: [None; MOST_REFLECTIONS],
        parted: None,
        faces,
        spread: 0.0,
        falls: None,
    }
}

fn turned_by(degrees: f32) -> Vec3 {
    let (sine, cosine) = degrees.to_radians().sin_cos();

    Vec3::new(sine, 0.0, cosine)
}

fn heard(ahead: Vec3, narrows_to: f32, behind: f32) -> Heard {
    EARS.hear(&horn(Faces::of(ahead, narrows_to, behind)))
}

#[test]
fn a_sound_that_is_all_round_loses_nothing_or_faces_nowhere_is_no_facing_at_all() {
    let nowhere = [
        Faces::of(TOWARD_THE_EARS, 360.0, 18.0),
        Faces::of(TOWARD_THE_EARS, 90.0, 0.0),
        Faces::of(Vec3::ZERO, 90.0, 18.0),
        Faces::of(Vec3::NAN, 90.0, 18.0),
        Faces::of(TOWARD_THE_EARS, f32::NAN, 18.0),
        Faces::of(TOWARD_THE_EARS, -1.0, 18.0),
        Faces::of(TOWARD_THE_EARS, 90.0, f32::NAN),
        Faces::of(TOWARD_THE_EARS, 90.0, f32::INFINITY),
        Faces::of(TOWARD_THE_EARS, 90.0, -5.0),
    ];

    assert_eq!(nowhere, [None; 9]);
}

#[test]
fn within_its_cone_it_is_heard_whole_and_behind_it_quieter_and_duller() {
    let plain = EARS.hear(&horn(None));
    let ahead = heard(TOWARD_THE_EARS, 90.0, 18.0);
    let at_the_edge = heard(turned_by(44.0), 90.0, 18.0);
    let behind = heard(AWAY_FROM_THE_EARS, 90.0, 18.0);

    assert_eq!(ahead.gain, plain.gain);
    assert_eq!(ahead.highest, plain.highest);
    assert_eq!(at_the_edge.gain, plain.gain);
    assert!(behind.gain < 0.5 * plain.gain, "{behind:?}");
    assert!(behind.highest < 0.5 * plain.highest, "{behind:?}");
    assert!(behind.losses().by_facing > 6.0);
    assert!(ahead.losses().by_facing.abs() < 1e-4);
    assert!(
        (behind.losses().by_what_lies_between - plain.losses().by_what_lies_between).abs() < 1e-4
    );
}

#[test]
fn the_high_notes_lose_the_most_of_it_and_the_low_the_least() {
    let faces = Faces::of(TOWARD_THE_EARS, 90.0, 18.0).expect("a facing");

    let kept = faces.kept_toward(AWAY_FROM_THE_EARS, 1.0);

    assert!((kept.high - 10.0_f32.powf(-18.0 / 20.0)).abs() < 1e-5);
    assert!(kept.high < kept.mid && kept.mid < kept.low && kept.low < 1.0);
    assert!(kept.low > 0.7);
}

#[test]
fn from_the_edge_of_the_cone_to_behind_it_gets_smoothly_quieter_and_is_never_louder() {
    for narrows_to in [0.0, 90.0, 270.0, 359.0] {
        let mut was = heard(TOWARD_THE_EARS, narrows_to, 18.0);
        let plain = EARS.hear(&horn(None));

        for degrees in 1..=180 {
            let is = heard(turned_by(degrees as f32), narrows_to, 18.0);

            assert!(is.gain <= was.gain, "{narrows_to} {degrees}");
            assert!(is.gain <= plain.gain, "{narrows_to} {degrees}");
            assert!(is.highest <= plain.highest, "{narrows_to} {degrees}");

            if narrows_to < 200.0 {
                assert!(
                    was.gain - is.gain < 0.01 * plain.gain,
                    "{narrows_to} {degrees}"
                );
            }

            was = is;
        }
    }
}

#[test]
fn an_echo_is_weighed_by_the_way_the_sound_left_for_the_wall() {
    let in_front = DVec3::new(0.0, 0.0, -14.0);
    let behind = DVec3::new(0.0, 0.0, 14.0);
    let off_a_wall = |wall_at: f64| Mirrored {
        at: DVec3::new(HORN.x, HORN.y, 2.0 * wall_at - HORN.z),
        kept: Bands::OPEN,
    };
    let mut mirrored = [None; MOST_REFLECTIONS];

    mirrored[0] = Some(off_a_wall(in_front.z));
    mirrored[1] = Some(off_a_wall(behind.z));

    let toward_the_front_wall = EARS.hear(&Sounding {
        mirrored,
        ..horn(Faces::of(AWAY_FROM_THE_EARS, 90.0, 18.0))
    });
    let plain = EARS.hear(&Sounding {
        mirrored,
        ..horn(None)
    });

    let [ahead, back] = [0, 1].map(|wall| toward_the_front_wall.reflections[wall]);

    assert_eq!(ahead.gain, plain.reflections[0].gain);
    assert!(back.gain < 0.5 * plain.reflections[1].gain, "{back:?}");
    assert!(back.highest < plain.reflections[1].highest);
}

#[test]
fn a_room_hears_a_sound_by_all_that_leaves_it_and_not_by_what_comes_to_the_ears() {
    let plain = EARS.hear(&horn(None));
    let toward = heard(TOWARD_THE_EARS, 90.0, 18.0);
    let away = heard(AWAY_FROM_THE_EARS, 90.0, 18.0);

    assert_eq!(toward.sent, away.sent);
    assert!(
        away.sent < plain.sent && away.sent > 0.4 * plain.sent,
        "{}",
        away.sent
    );
}

#[test]
fn a_sound_bent_round_an_edge_is_weighed_by_the_way_it_left_for_the_edge() {
    let round_to = |edge: DVec3| {
        EARS.hear(&Sounding {
            passes: Bands::SHUT,
            bent: Some(Bent {
                round: edge,
                farther_by: 2.0,
                kept: Bands::splat(0.5),
            }),
            ..horn(Faces::of(Vec3::X, 90.0, 18.0))
        })
    };

    let ahead_of_it = round_to(DVec3::new(4.0, 0.0, -10.0));
    let behind_it = round_to(DVec3::new(-4.0, 0.0, -10.0));

    assert!(
        behind_it.gain < 0.6 * ahead_of_it.gain,
        "{behind_it:?} {ahead_of_it:?}"
    );
}

#[test]
fn inside_what_it_is_across_a_sound_is_as_whole_behind_as_ahead() {
    let around_the_ears = |ahead: Vec3| {
        EARS.hear(&Sounding {
            at: DVec3::ZERO,
            across: 4.0,
            ..horn(Faces::of(ahead, 90.0, 18.0))
        })
    };
    let close = |ahead: Vec3| {
        EARS.hear(&Sounding {
            at: DVec3::new(0.0, 0.0, -0.01),
            across: 4.0,
            ..horn(Faces::of(ahead, 90.0, 18.0))
        })
    };

    assert_eq!(
        around_the_ears(TOWARD_THE_EARS).gain,
        around_the_ears(AWAY_FROM_THE_EARS).gain
    );
    assert!(close(AWAY_FROM_THE_EARS).gain > 0.99 * close(TOWARD_THE_EARS).gain);
}

fn playing(heard: Heard) -> (Desk, Mixer, crate::VoiceId) {
    let frames = RATE as usize;
    let samples = (0..frames)
        .map(|frame| 0.5 * (std::f32::consts::TAU * 220.0 * frame as f32 / RATE as f32).sin())
        .collect();
    let tone = Arc::new(Clip::of(RATE, 1, samples).expect("a clip"));
    let (mut desk, mixer) = desk_and_mixer();

    let voice = desk
        .begin(&Piece::Clip(tone), 0.0, true, heard)
        .expect("a voice");

    (desk, mixer, voice)
}

#[test]
fn turning_a_sound_away_all_at_once_makes_no_click() {
    let ahead = heard(TOWARD_THE_EARS, 90.0, 40.0);
    let away = heard(AWAY_FROM_THE_EARS, 90.0, 40.0);
    let (mut desk, mut mixer, voice) = playing(ahead);
    let mut samples = vec![0.0; 2 * 4800];
    let mut after = vec![0.0; 2 * 4800];

    mixer.fill(&mut samples);
    desk.hear(voice, away);
    mixer.fill(&mut after);

    let steps = |of: &[f32]| {
        of.chunks(2)
            .map(|frame| frame[0])
            .collect::<Vec<_>>()
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0_f32, f32::max)
    };
    let before = steps(&samples[samples.len() / 2..]);

    assert!(steps(&after) <= 1.2 * before, "{} {before}", steps(&after));
}
