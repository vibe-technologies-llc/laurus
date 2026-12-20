use std::f32::consts::TAU;

use super::Reverb;
use crate::{
    RATE,
    heard::{Bands, Echoes, MOST_REFLECTIONS, Reflection},
    mixer::Block,
    speakers::Gains,
};

const SPEAKERS: [usize; 2] = [0, 1];
const BLOCKS_TO_SETTLE: usize = 400;

fn settled_in(echoes: &Echoes) -> Reverb {
    let mut reverb = Reverb::new();

    reverb.rings_as(echoes);

    for _ in 0..BLOCKS_TO_SETTLE {
        let mut into = Block::SILENT;

        reverb.mixed(
            &[0.0; Block::FRAMES],
            &SPEAKERS,
            &[Gains::default(); MOST_REFLECTIONS],
            &mut into,
        );
    }

    reverb
}

fn heard(
    reverb: &mut Reverb,
    sent: impl Fn(usize) -> f32,
    frames: usize,
    reflected_to: &[Gains; MOST_REFLECTIONS],
) -> Vec<[f32; 2]> {
    let mut heard = Vec::with_capacity(frames);

    for block in 0..frames / Block::FRAMES {
        let mut samples = [0.0; Block::FRAMES];
        let mut into = Block::SILENT;

        for (frame, sample) in samples.iter_mut().enumerate() {
            *sample = sent(block * Block::FRAMES + frame);
        }

        reverb.mixed(&samples, &SPEAKERS, reflected_to, &mut into);
        heard.extend(into.frames.iter().map(|frame| [frame[0], frame[1]]));
    }

    heard
}

fn rings(rings_for: Bands) -> Echoes {
    Echoes {
        rings_for,
        ..Echoes::default()
    }
}

fn rings_for_by_ear(rings_for: Bands, hertz: f32) -> f32 {
    let burst = (0.4 * RATE as f32) as usize;
    let mut reverb = settled_in(&rings(rings_for));

    let heard = heard(
        &mut reverb,
        |frame| {
            if frame < burst {
                (TAU * hertz * frame as f32 / RATE as f32).sin()
            } else {
                0.0
            }
        },
        burst + 8 * RATE as usize,
        &[Gains::default(); MOST_REFLECTIONS],
    );
    let mut left: Vec<f64> = heard[burst..]
        .iter()
        .rev()
        .scan(0.0, |sum, [left, right]| {
            *sum += f64::from(left * left + right * right);
            Some(*sum)
        })
        .collect();

    left.reverse();

    let whole = left[0];
    let when = |below: f64| {
        left.iter()
            .position(|left| 10.0 * (left / whole).log10() < -below)
            .expect("it fades") as f32
            / RATE as f32
    };

    3.0 * (when(25.0) - when(5.0))
}

#[test]
fn a_room_rings_for_as_long_as_it_is_told_in_each_band() {
    let rings_for = Bands {
        low: 2.0,
        mid: 1.0,
        high: 0.5,
    };

    let low = rings_for_by_ear(rings_for, 90.0);
    let mid = rings_for_by_ear(rings_for, 1000.0);
    let high = rings_for_by_ear(rings_for, 9000.0);

    assert!((low - 2.0).abs() < 0.4, "{low}");
    assert!((mid - 1.0).abs() < 0.2, "{mid}");
    assert!((high - 0.5).abs() < 0.12, "{high}");
}

#[test]
fn a_room_gives_back_about_as_much_as_it_is_sent_however_long_it_rings() {
    for seconds in [0.4, 1.5, 4.0] {
        let mut reverb = settled_in(&rings(Bands::splat(seconds)));

        let tail = heard(
            &mut reverb,
            |frame| if frame == 0 { 1.0 } else { 0.0 },
            12 * RATE as usize,
            &[Gains::default(); MOST_REFLECTIONS],
        );
        let energy: f32 = tail.iter().map(|[left, _]| left * left).sum();

        assert!((0.7..1.4).contains(&energy), "{seconds} s gave {energy}");
    }
}

#[test]
fn the_two_sides_of_a_room_are_heard_apart() {
    let mut reverb = settled_in(&rings(Bands::splat(1.5)));

    let tail = heard(
        &mut reverb,
        |frame| if frame == 0 { 1.0 } else { 0.0 },
        2 * RATE as usize,
        &[Gains::default(); MOST_REFLECTIONS],
    );

    let together: f32 = tail.iter().map(|[left, right]| left * right).sum();
    let left: f32 = tail.iter().map(|[left, _]| left * left).sum();
    let right: f32 = tail.iter().map(|[_, right]| right * right).sum();

    assert!(together.abs() < 0.2 * (left * right).sqrt());
}

#[test]
fn a_reflection_is_heard_after_its_delay_and_from_its_side() {
    let mut reflections = [Reflection::default(); MOST_REFLECTIONS];
    let mut reflected_to = [Gains::default(); MOST_REFLECTIONS];

    reflections[0] = Reflection {
        toward: glam::Vec3::X,
        after: 0.01,
        gain: 0.5,
    };
    reflected_to[0][1] = 1.0;

    let mut reverb = settled_in(&Echoes {
        rings_for: Bands::SHUT,
        reflections,
    });

    let heard = heard(
        &mut reverb,
        |frame| if frame == 0 { 1.0 } else { 0.0 },
        RATE as usize / 10,
        &reflected_to,
    );
    let (loudest, [left, right]) = heard
        .iter()
        .enumerate()
        .max_by(|(_, one), (_, other)| one[1].abs().total_cmp(&other[1].abs()))
        .expect("samples");

    assert_eq!(loudest, RATE as usize / 100);
    assert!((right - 0.5).abs() < 1e-4, "{right}");
    assert!(left.abs() < 1e-6);
}

#[test]
fn a_room_sent_nothing_is_silent_and_its_end_is_never_subnormal() {
    let mut quiet = settled_in(&rings(Bands::splat(2.0)));

    let nothing = heard(
        &mut quiet,
        |_| 0.0,
        RATE as usize,
        &[Gains::default(); MOST_REFLECTIONS],
    );

    let mut ringing = settled_in(&rings(Bands::splat(0.3)));

    let after = heard(
        &mut ringing,
        |frame| if frame == 0 { 1.0 } else { 0.0 },
        10 * RATE as usize,
        &[Gains::default(); MOST_REFLECTIONS],
    );

    assert!(nothing.iter().flatten().all(|sample| sample.abs() < 1e-12));
    assert!(
        after[9 * RATE as usize..]
            .iter()
            .flatten()
            .all(|sample| !sample.is_subnormal() && sample.abs() < 1e-9)
    );
}
