use std::{f32::consts::TAU, sync::Arc};

use glam::{DVec3, Vec3};

use crate::{
    Clip, Desk, Ears, Heard, MOST_VOICES, Mixer, Piece, RATE, Seat, Sounding, Speakers,
    desk_and_mixer,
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
        behind_a_wall: 0.0,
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
        behind_a_wall: 0.0,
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
