use std::f32::consts::TAU;

use super::{Aimed, Echo};
use crate::{
    RATE,
    heard::{MOST_REFLECTIONS, Reflection},
    mixer::Block,
    speakers::Gains,
};

const RIGHT: usize = 1;
const LATE: f32 = 0.01;

fn from_the_right(after: f32, gain: f32) -> [Aimed; MOST_REFLECTIONS] {
    let mut aimed = [Aimed::default(); MOST_REFLECTIONS];
    let mut toward = Gains::default();

    toward[RIGHT] = 1.0;
    aimed[2] = Aimed {
        reflection: Reflection {
            after,
            gain,
            highest: 20_000.0,
            ..Reflection::default()
        },
        toward,
    };

    aimed
}

fn heard(
    echo: &mut Echo,
    frames: usize,
    sounds: impl Fn(usize) -> f32,
    aimed: impl Fn(usize) -> [Aimed; MOST_REFLECTIONS],
) -> Vec<[f32; 2]> {
    (0..frames.div_ceil(Block::FRAMES))
        .flat_map(|block| {
            let mut into = Block::SILENT;
            let made = std::array::from_fn(|frame| sounds(block * Block::FRAMES + frame));

            echo.hears(&made, &aimed(block), 2, &mut into);
            into.frames.map(|frame| [frame[0], frame[1]])
        })
        .collect()
}

fn tone(frame: usize) -> f32 {
    (TAU * 440.0 * frame as f32 / RATE as f32).sin()
}

fn steepest(heard: &[[f32; 2]]) -> f32 {
    heard
        .windows(2)
        .map(|pair| (pair[1][RIGHT] - pair[0][RIGHT]).abs())
        .fold(0.0, f32::max)
}

#[test]
fn a_wall_is_heard_after_its_delay_and_from_its_side() {
    let mut echo = Echo::new();
    let clap = RATE as usize / 10;

    let heard = heard(
        &mut echo,
        2 * clap,
        |frame| if frame == clap { 1.0 } else { 0.0 },
        |_| from_the_right(LATE, 0.5),
    );
    let after = (0..heard.len())
        .max_by(|one, other| {
            heard[*one][RIGHT]
                .abs()
                .total_cmp(&heard[*other][RIGHT].abs())
        })
        .expect("a sound")
        - clap;
    let of_the_clap: f32 = heard[clap..].iter().map(|[_, right]| right).sum();

    assert_eq!(after, (LATE * RATE as f32) as usize);
    assert!((of_the_clap - 0.5).abs() < 0.01, "{of_the_clap}");
    assert!(heard.iter().all(|[left, _]| *left == 0.0));
}

#[test]
fn a_wall_that_comes_nearer_glides_and_another_wall_is_faded_to_without_a_click() {
    let mut echo = Echo::new();
    let blocks = 1500;

    let gliding = heard(&mut echo, blocks * Block::FRAMES, tone, |block| {
        from_the_right(0.05 - 0.02 * block as f32 / blocks as f32, 0.5)
    });
    let another = heard(&mut echo, blocks * Block::FRAMES, tone, |_| {
        from_the_right(0.4, 0.5)
    });
    let of_the_tone = 0.5 * TAU * 440.0 / RATE as f32;

    assert!(steepest(&gliding) < 1.2 * of_the_tone);
    assert!(steepest(&another) < 1.2 * of_the_tone);
    assert!(echo.is_heard());
}

#[test]
fn an_echo_told_to_go_fades_and_costs_nothing_after_and_one_forgotten_brings_nothing_back() {
    let mut echo = Echo::new();
    let silent = [Aimed::default(); MOST_REFLECTIONS];

    heard(&mut echo, 9600, tone, |_| from_the_right(0.05, 0.5));

    assert!(echo.blocks_to_ring_out() > (0.05 * RATE as f32) as u16 / Block::FRAMES as u16);

    let going = heard(&mut echo, 9600, tone, |_| silent);

    assert!(steepest(&going) < 0.05, "{}", steepest(&going));
    assert!(!echo.is_heard());
    assert_eq!(echo.blocks_to_ring_out(), 0);

    echo.forgets();

    let of_another = heard(&mut echo, 4800, |_| 0.0, |_| from_the_right(0.05, 0.5));

    assert!(of_another.iter().all(|[_, right]| right.abs() < 1e-12));
}
