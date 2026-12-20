use std::{f32::consts::TAU, sync::Arc, time::Instant};

use glam::{DVec3, Vec3};
use laurus_audio::{
    Bands, Clip, Ears, HeardThrough, MOST_VOICES, Piece, RATE, Seat, Sounding, Speakers,
    desk_and_mixer,
};

const FRAMES_OF_A_PICTURE: usize = RATE as usize / 60;
const SECONDS: usize = 10;

const AROUND: [Seat; 6] = [
    Seat::FrontLeft,
    Seat::FrontRight,
    Seat::Centre,
    Seat::Low,
    Seat::RearLeft,
    Seat::RearRight,
];

fn hum(hertz: f32) -> Piece {
    let samples = (0..RATE)
        .map(|frame| 0.2 * (TAU * hertz * frame as f32 / RATE as f32).sin())
        .collect();

    Piece::Clip(Arc::new(Clip::of(RATE, 1, samples).expect("a clip")))
}

fn turned(seconds: f32) -> Ears {
    Ears {
        at: DVec3::ZERO,
        ahead: Vec3::new(seconds.sin(), 0.0, -seconds.cos()),
        up: Vec3::Y,
    }
}

fn standing_around(voice: usize) -> Sounding {
    let bearing = voice as f64 * 0.7;

    Sounding {
        at: DVec3::new(bearing.sin(), (voice as f64 * 0.31).sin(), -bearing.cos())
            * (0.3 + voice as f64 * 0.4),
        decibels: 0.0,
        pitch: 1.0 + voice as f32 * 0.01,
        across: 0.5,
        is_everywhere: voice % 16 == 5,
        comes_nearer: 0.0,
        passes: Bands::OPEN,
        bent: None,
        sent: 0.0,
    }
}

fn as_a_head_turns(speakers: &Speakers, through: HeardThrough) -> f64 {
    let (mut desk, mut mixer) = desk_and_mixer();

    mixer.sits_before(speakers.clone());
    desk.hear_through(through);

    let voices: Vec<_> = (0..MOST_VOICES)
        .map(|voice| {
            let sounding = standing_around(voice);
            let piece = hum(110.0 + 37.0 * voice as f32);

            desk.begin(&piece, 0.0, true, turned(0.0).hear(&sounding))
                .expect("a voice")
        })
        .collect();

    let mut samples = vec![0.0; FRAMES_OF_A_PICTURE * speakers.count()];
    let mut spent = 0.0;

    for picture in 0..SECONDS * 60 {
        let ears = turned(picture as f32 / 60.0);

        for (voice, id) in voices.iter().enumerate() {
            desk.hear(*id, ears.hear(&standing_around(voice)));
        }

        let began = Instant::now();

        mixer.fill(&mut samples);
        spent += began.elapsed().as_secs_f64();
    }

    spent / SECONDS as f64
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_all_voices_cost_as_a_head_turns() {
    for (speakers, through) in [
        (Speakers::default(), HeardThrough::Speakers),
        (Speakers::default(), HeardThrough::Headphones),
        (Speakers::seated(&AROUND), HeardThrough::Speakers),
    ] {
        let shares: Vec<f64> = (0..5)
            .map(|_| as_a_head_turns(&speakers, through) * 100.0)
            .collect();

        println!("{through:?} {}: {shares:.2?} % of a core", speakers.count());
    }
}
