mod across;
mod led;

use std::{f32::consts::TAU, sync::Arc};

use glam::{DVec3, Vec3};

use super::Block;
use crate::{
    Bands, Clip, Desk, Ears, Heard, HeardThrough, MOST_REFLECTIONS, MOST_VOICES, Mirrored, Mixer,
    Piece, RATE, Seat, Sounding, Speakers, desk_and_mixer,
};

const EARS: Ears = Ears {
    at: DVec3::ZERO,
    ahead: Vec3::NEG_Z,
    up: Vec3::Y,
};

fn tone(rate: u32, hertz: f32, seconds: f32) -> Arc<Clip> {
    let frames = (rate as f32 * seconds) as usize;
    let samples = (0..frames)
        .map(|frame| 0.5 * (TAU * hertz * (frame as f64 / f64::from(rate)) as f32).sin())
        .collect();

    Arc::new(Clip::of(rate, 1, samples).expect("a clip"))
}

fn at(toward: DVec3, pitch: f32) -> Heard {
    EARS.hear(&Sounding {
        at: toward,
        decibels: 0.0,
        pitch,
        across: 0.1,
        is_everywhere: false,
        comes_nearer: 0.0,
        passes: Bands::OPEN,
        bent: None,
        sent: 0.0,
        mirrored: [None; MOST_REFLECTIONS],
        parted: None,
        faces: None,
        spread: 0.0,
        falls: None,
    })
}

fn everywhere() -> Heard {
    EARS.hear(&Sounding {
        at: DVec3::ZERO,
        decibels: 0.0,
        pitch: 1.0,
        across: 0.1,
        is_everywhere: true,
        comes_nearer: 0.0,
        passes: Bands::OPEN,
        bent: None,
        sent: 0.0,
        mirrored: [None; MOST_REFLECTIONS],
        parted: None,
        faces: None,
        spread: 0.0,
        falls: None,
    })
}

fn heard(mixer: &mut Mixer, frames: usize, speakers: usize) -> Vec<Vec<f32>> {
    let mut samples = vec![0.0; frames * speakers];

    mixer.fill(&mut samples);
    (0..speakers)
        .map(|speaker| {
            samples
                .iter()
                .skip(speaker)
                .step_by(speakers)
                .copied()
                .collect()
        })
        .collect()
}

fn strength(samples: &[f32]) -> f32 {
    (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt()
}

fn hertz(samples: &[f32]) -> f32 {
    let rises = samples
        .windows(2)
        .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
        .count();

    rises as f32 * RATE as f32 / samples.len() as f32
}

fn playing(clip: &Arc<Clip>, loops: bool, how: Heard) -> (Desk, Mixer, crate::VoiceId) {
    let (mut desk, mixer) = desk_and_mixer();
    let voice = desk
        .begin(&Piece::Clip(clip.clone()), 0.0, loops, how)
        .expect("a voice");

    (desk, mixer, voice)
}

#[test]
fn a_tone_keeps_its_height_whatever_rate_it_was_taken_at() {
    for rate in [22_050, 44_100, 48_000, 96_000] {
        let (_, mut mixer, _) = playing(&tone(rate, 440.0, 1.0), true, at(DVec3::NEG_Z, 1.0));

        heard(&mut mixer, 4800, 2);

        let two = heard(&mut mixer, 48_000, 2);

        assert!((hertz(&two[0]) - 440.0).abs() <= 1.0, "{rate}");
        assert!(
            (strength(&two[0]) - 0.25).abs() < 0.004,
            "{rate} {}",
            strength(&two[0])
        );
    }
}

#[test]
fn a_higher_pitch_is_higher_and_nothing_folds_back_from_above() {
    let (_, mut mixer, _) = playing(&tone(48_000, 440.0, 1.0), true, at(DVec3::NEG_Z, 2.0));

    heard(&mut mixer, 4800, 2);

    assert!((hertz(&heard(&mut mixer, 48_000, 2)[0]) - 880.0).abs() <= 2.0);

    let (_, mut mixer, _) = playing(&tone(48_000, 18_000.0, 1.0), true, at(DVec3::NEG_Z, 2.0));

    heard(&mut mixer, 4800, 2);

    assert!(strength(&heard(&mut mixer, 48_000, 2)[0]) < 0.01);
}

#[test]
fn what_is_to_the_right_is_heard_on_the_right_and_moves_without_a_click() {
    let (mut desk, mut mixer, voice) = playing(&tone(48_000, 100.0, 1.0), true, at(DVec3::X, 1.0));

    heard(&mut mixer, 9600, 2);

    let right = heard(&mut mixer, 9600, 2);

    assert!(strength(&right[1]) > 0.3 && strength(&right[0]) < 0.001);

    desk.hear(voice, at(DVec3::NEG_X, 1.0));

    let moving = heard(&mut mixer, 9600, 2);
    let steepest = moving
        .iter()
        .flat_map(|samples| samples.windows(2))
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max);

    assert!(steepest < 0.02, "{steepest}");

    let left = heard(&mut mixer, 9600, 2);

    assert!(strength(&left[0]) > 0.3 && strength(&left[1]) < 0.001);
}

#[test]
fn a_sound_that_ends_gives_its_voice_back_and_the_clip_is_let_go_at_the_desk() {
    let clip = tone(48_000, 440.0, 0.1);
    let (mut desk, mut mixer, voice) = playing(&clip, false, everywhere());

    heard(&mut mixer, 2400, 2);
    desk.tidy();

    assert!(desk.is_heard(voice));

    heard(&mut mixer, 4800, 2);

    assert_eq!(Arc::strong_count(&clip), 2);

    desk.tidy();

    assert!(!desk.is_heard(voice));
    assert_eq!(Arc::strong_count(&clip), 1);
    assert!(strength(&heard(&mut mixer, 4800, 2)[0]) < 1e-6);
}

#[test]
fn a_voice_told_to_leave_fades_and_goes() {
    let (mut desk, mut mixer, voice) = playing(&tone(48_000, 100.0, 1.0), true, everywhere());

    heard(&mut mixer, 9600, 2);

    assert!(desk.leave(voice));

    let leaving = heard(&mut mixer, 9600, 2);
    let steepest = leaving[0]
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max);

    assert!(steepest < 0.02, "{steepest}");

    desk.tidy();

    assert!(!desk.is_heard(voice));
}

#[test]
fn there_are_only_so_many_voices_and_all_of_them_at_once_do_not_clip() {
    let piece = Piece::Clip(tone(48_000, 100.0, 1.0));
    let (mut desk, mut mixer) = desk_and_mixer();

    let begun = (0..MOST_VOICES + 5)
        .filter_map(|_| desk.begin(&piece, 0.0, true, everywhere()))
        .count();

    assert_eq!(begun, MOST_VOICES);

    let all = heard(&mut mixer, 48_000, 2);
    let loudest = all[0]
        .iter()
        .fold(0.0_f32, |most, sample| most.max(sample.abs()));

    assert!((0.5..1.0).contains(&loudest), "{loudest}");
}

#[test]
fn more_speakers_are_each_given_their_own() {
    let seats = [
        Seat::FrontLeft,
        Seat::FrontRight,
        Seat::Centre,
        Seat::Low,
        Seat::RearLeft,
        Seat::RearRight,
    ];
    let (_, mut mixer, _) = playing(&tone(48_000, 440.0, 1.0), true, at(DVec3::NEG_Z, 1.0));

    mixer.sits_before(Speakers::seated(&seats));
    heard(&mut mixer, 9600, 6);

    let six: Vec<f32> = heard(&mut mixer, 9600, 6)
        .iter()
        .map(|samples| strength(samples))
        .collect();

    assert!(six[2] > 0.3, "{six:?}");
    assert!(six[0] < 0.01 && six[3] < 0.01 && six[4] < 0.01, "{six:?}");
}

fn steepest(heard: &[Vec<f32>]) -> f32 {
    heard
        .iter()
        .flat_map(|samples| samples.windows(2))
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max)
}

fn behind_to_the_right() -> Heard {
    at(DVec3::new(1.0, 0.0, 0.3), 1.0)
}

#[test]
fn headphones_bring_a_sound_at_the_side_to_both_ears_and_speakers_to_one() {
    let (mut desk, mut mixer, _) = playing(&tone(48_000, 100.0, 1.0), true, at(DVec3::X, 1.0));

    mixer.is_worn(true);
    heard(&mut mixer, 9600, 2);

    let worn = heard(&mut mixer, 9600, 2);

    assert!(strength(&worn[0]) > 0.2 && strength(&worn[1]) > 0.2);

    desk.hear_through(HeardThrough::Speakers);

    let changing = heard(&mut mixer, 9600, 2);
    let panned = heard(&mut mixer, 9600, 2);

    assert!(steepest(&changing) < 0.01, "{}", steepest(&changing));
    assert!(strength(&panned[0]) < 0.001 && strength(&panned[1]) > 0.3);

    desk.hear_through(HeardThrough::Headphones);
    mixer.is_worn(false);

    let changing = heard(&mut mixer, 9600, 2);
    let chosen = heard(&mut mixer, 9600, 2);

    assert!(steepest(&changing) < 0.01, "{}", steepest(&changing));
    assert!(strength(&chosen[0]) > 0.2 && strength(&chosen[1]) > 0.2);
}

#[test]
fn speakers_are_panned_to_the_same_samples_whatever_the_sink_says_it_is() {
    let of = |is_worn: bool, through: HeardThrough, how: Heard| {
        let (mut desk, mut mixer, _) = playing(&tone(44_100, 440.0, 1.0), true, how);

        mixer.is_worn(is_worn);
        desk.hear_through(through);
        heard(&mut mixer, 9600, 2)
    };
    let panned = of(false, HeardThrough::WhatTheSinkSays, behind_to_the_right());

    assert_eq!(
        of(true, HeardThrough::Speakers, behind_to_the_right()),
        panned
    );
    assert_ne!(
        of(true, HeardThrough::WhatTheSinkSays, behind_to_the_right()),
        panned
    );
    assert_eq!(
        of(true, HeardThrough::Headphones, everywhere()),
        of(false, HeardThrough::Speakers, everywhere())
    );
}

#[test]
fn a_headset_that_spreads_many_channels_itself_is_given_them_unless_one_says_otherwise() {
    let seats = [
        Seat::FrontLeft,
        Seat::FrontRight,
        Seat::Centre,
        Seat::Low,
        Seat::RearLeft,
        Seat::RearRight,
    ];
    let (mut desk, mut mixer, _) = playing(
        &tone(48_000, 440.0, 1.0),
        true,
        at(DVec3::new(0.7, 0.0, 0.7), 1.0),
    );

    mixer.sits_before(Speakers::seated(&seats));
    mixer.is_worn(true);

    let mut strengths = || -> Vec<f32> {
        heard(&mut mixer, 9600, 6);
        heard(&mut mixer, 9600, 6)
            .iter()
            .map(|samples| strength(samples))
            .collect()
    };

    let spread = strengths();

    assert!(spread[5] > 0.3 && spread[0] < 0.001, "{spread:?}");

    desk.hear_through(HeardThrough::Headphones);

    let worn = strengths();

    assert!(worn[0] > 0.1 && worn[1] > 0.2, "{worn:?}");
    assert!(
        worn[2..].iter().all(|strength| *strength < 0.001),
        "{worn:?}"
    );
}

#[test]
fn a_sound_that_ends_is_heard_out_by_the_far_ear_before_its_voice_is_given_back() {
    let clip = tone(48_000, 440.0, 0.1);
    let (mut desk, mut mixer, voice) = playing(&clip, false, at(DVec3::X, 1.0));

    mixer.is_worn(true);

    let ended = heard(&mut mixer, 5100, 2);
    let last_heard = |samples: &[f32]| {
        samples
            .iter()
            .rposition(|sample| sample.abs() > 1e-4)
            .expect("a sound")
    };

    assert!(last_heard(&ended[0]) > last_heard(&ended[1]) + 20);

    desk.tidy();

    assert!(!desk.is_heard(voice));
    assert_eq!(Arc::strong_count(&clip), 1);
}

#[test]
fn silence_after_a_sound_is_mixed_as_fast_as_the_sound_is() {
    let mut samples = vec![0.0_f32; 4800];

    samples[0] = 1.0;
    samples.resize(48_000, 0.0);

    let clip = Arc::new(Clip::of(48_000, 1, samples).expect("a clip"));
    let (_desk, mut mixer, _) = playing(&clip, true, at(DVec3::X, 1.0));

    mixer.is_worn(true);
    heard(&mut mixer, 24_000, 2);

    let silent = heard(&mut mixer, 4800, 2);

    assert!(
        silent
            .iter()
            .flatten()
            .all(|sample| !sample.is_subnormal() && sample.abs() < 1e-12)
    );
}

#[test]
fn a_sound_sent_to_a_room_rings_on_after_it_ends_and_one_sent_nowhere_does_not() {
    let clap = tone(48_000, 800.0, 0.05);
    let sent = |share: f32| {
        EARS.hear(&Sounding {
            at: DVec3::NEG_Z * 3.0,
            decibels: 0.0,
            pitch: 1.0,
            across: 0.1,
            is_everywhere: false,
            comes_nearer: 0.0,
            passes: Bands::OPEN,
            bent: None,
            sent: share,
            mirrored: [None; MOST_REFLECTIONS],
            parted: None,
            faces: None,
            spread: 0.0,
            falls: None,
        })
    };

    let after = |share: f32| {
        let (mut desk, mut mixer, _) = playing(&clap, false, sent(share));

        desk.rings_for(Bands::splat(1.5));
        heard(&mut mixer, 4800, 2);

        strength(&heard(&mut mixer, 9600, 2)[0])
    };

    let in_a_room = after(0.3);
    let nowhere = after(0.0);

    assert!(in_a_room > 1e-3, "{in_a_room}");
    assert!(nowhere < 1e-9, "{nowhere}");
}

#[test]
fn a_sound_nobody_hears_straight_is_heard_by_its_echo_and_its_echo_outlasts_it() {
    let clip = tone(48_000, 440.0, 0.1);
    let mut mirrored = [None; MOST_REFLECTIONS];

    mirrored[0] = Some(Mirrored {
        at: DVec3::X * 40.0,
        kept: Bands::splat(0.9),
    });

    let behind_a_wall = EARS.hear(&Sounding {
        at: DVec3::NEG_Z * 2.0,
        decibels: 30.0,
        pitch: 1.0,
        across: 0.1,
        is_everywhere: false,
        comes_nearer: 0.0,
        passes: Bands::SHUT,
        bent: None,
        sent: 0.0,
        mirrored,
        parted: None,
        faces: None,
        spread: 0.0,
        falls: None,
    });
    let (mut desk, mut mixer, voice) = playing(&clip, false, behind_a_wall);

    let before_it_is_back = heard(&mut mixer, 4800, 2);
    let as_it_is_back = heard(&mut mixer, 4800, 2);

    assert!(strength(&before_it_is_back[1]) < 1e-6);
    assert!(strength(&as_it_is_back[1]) > 0.1);
    assert!(strength(&as_it_is_back[0]) < 0.01);

    desk.tidy();

    assert!(desk.is_heard(voice));

    heard(&mut mixer, 4800, 2);
    desk.tidy();

    assert!(!desk.is_heard(voice));
    assert!(strength(&heard(&mut mixer, 4800, 2)[1]) < 1e-9);
}

#[test]
fn where_a_voice_is_heard_is_told_as_it_is_mixed_and_not_once_it_is_gone() {
    let clip = tone(24_000, 220.0, 2.0);
    let (mut desk, mut mixer) = desk_and_mixer();

    let voice = desk
        .begin(&Piece::Clip(clip), 0.5, false, everywhere())
        .expect("a voice");
    let before = desk.heard_at(voice);

    heard(&mut mixer, 12_000, 2);

    let after_a_quarter = desk.heard_at(voice).expect("where it is heard");

    heard(&mut mixer, 96_000, 2);
    desk.tidy();

    assert_eq!(before, None);
    assert!(
        (after_a_quarter - 0.75).abs() < 2.0 * Block::FRAMES as f64 / f64::from(RATE),
        "{after_a_quarter}"
    );
    assert_eq!(desk.heard_at(voice), None);
}
