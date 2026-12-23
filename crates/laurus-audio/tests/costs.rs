use std::{f32::consts::TAU, sync::Arc, time::Instant};

use glam::{DVec3, Vec3};
use laurus_audio::{
    Bands, Clip, Ears, Group, HeardThrough, MOST_GROUPS, MOST_REFLECTIONS, MOST_VOICES, Mirrored,
    Piece, RATE, Seat, Sounding, Speakers, Way, Ways, desk_and_mixer,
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

fn walls_around(at: DVec3) -> [Option<Mirrored>; MOST_REFLECTIONS] {
    let behind = |wall: DVec3| Mirrored {
        at: at + 2.0 * (wall - at * wall.normalize().abs()),
        kept: Bands::splat(0.9),
    };

    [
        DVec3::X,
        DVec3::NEG_X,
        DVec3::Y,
        DVec3::NEG_Y,
        DVec3::Z,
        DVec3::NEG_Z,
    ]
    .map(|side| Some(behind(side * 30.0)))
}

fn standing_around(voice: usize, echoing: usize) -> Sounding {
    let bearing = voice as f64 * 0.7;
    let at = DVec3::new(bearing.sin(), (voice as f64 * 0.31).sin(), -bearing.cos())
        * (0.3 + voice as f64 * 0.4);

    Sounding {
        at,
        decibels: 0.0,
        pitch: 1.0 + voice as f32 * 0.01,
        across: 0.5,
        is_everywhere: voice % 16 == 5,
        comes_nearer: 0.0,
        passes: Bands::OPEN,
        bent: None,
        sent: 0.0,
        mirrored: if voice < echoing {
            walls_around(at)
        } else {
            [None; MOST_REFLECTIONS]
        },
    }
}

fn as_a_head_turns(speakers: &Speakers, through: HeardThrough, echoing: usize) -> f64 {
    let (mut desk, mut mixer) = desk_and_mixer();

    mixer.sits_before(speakers.clone());
    desk.hear_through(through);

    let voices: Vec<_> = (0..MOST_VOICES)
        .map(|voice| {
            let sounding = standing_around(voice, echoing);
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
            desk.hear(*id, ears.hear(&standing_around(voice, echoing)));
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
        for echoing in [0, 16, MOST_VOICES] {
            let shares: Vec<f64> = (0..5)
                .map(|_| as_a_head_turns(&speakers, through, echoing) * 100.0)
                .collect();

            println!(
                "{through:?} {}, {echoing} with echoes: {shares:.2?} % of a core",
                speakers.count()
            );
        }
    }
}

fn all_make_way_for_all() -> Ways {
    let mut ways = Ways::default();

    for (group, to) in (0..MOST_GROUPS * MOST_GROUPS).filter_map(|pair| {
        Group::numbered(pair / MOST_GROUPS).zip(Group::numbered(pair % MOST_GROUPS))
    }) {
        ways.gives(
            group,
            to,
            Way {
                decibels: 6.0,
                over: 1.0,
                comes_back_over: 1.0,
            },
        );
    }

    ways
}

fn as_groups_make_way(ways: &Ways, voices: usize) -> f64 {
    let (mut desk, mut mixer) = desk_and_mixer();

    desk.give_way(ways);

    let voices: Vec<_> = (0..voices)
        .map(|voice| {
            let heard = turned(0.0).hear(&standing_around(voice, 0));

            let voice_of = desk
                .begin(&hum(110.0 + 37.0 * voice as f32), 0.0, true, heard)
                .expect("a voice");

            (voice_of, Group::numbered(voice % MOST_GROUPS), heard)
        })
        .collect();

    let mut samples = vec![0.0; FRAMES_OF_A_PICTURE * 2];
    let mut spent = 0.0;

    for picture in 0..SECONDS * 60 {
        let speaks = picture / 60 % 2 == 0;

        for (voice, group, heard) in &voices {
            desk.hear(*voice, heard.of_group(*group, speaks));
        }

        let began = Instant::now();

        mixer.fill(&mut samples);
        spent += began.elapsed().as_secs_f64();
    }

    spent / SECONDS as f64
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_making_way_costs() {
    for voices in [0, 1, MOST_VOICES] {
        for (said, ways) in [
            ("none makes way", Ways::default()),
            ("all make way for all", all_make_way_for_all()),
        ] {
            let mut shares: Vec<f64> = (0..9)
                .map(|_| as_groups_make_way(&ways, voices) * 100.0)
                .collect();

            shares.sort_by(f64::total_cmp);

            println!(
                "{voices} voices, {said}: {:.4} % of a core at best, {:.4} % in the middle",
                shares[0], shares[4]
            );
        }
    }
}
