use std::collections::BTreeSet;

use half::f16;

use super::{BLOCKS_OF_A_KIND, Dice, PIXELS};
use crate::block::light::{BRIGHTEST, TIMES_AS_FINE_AS_A_HALF, chosen_for, of_light};

const NUMBERS_OF_EVERY_MODE: [u8; 14] = [0, 1, 2, 3, 6, 7, 10, 11, 14, 15, 18, 22, 26, 30];

type Texels = [[f32; 3]; PIXELS];

fn number_of(block: [u8; 16]) -> u8 {
    match block[0] & 31 {
        short if short & 2 == 0 => short & 3,
        long => long,
    }
}

fn halves_in(block: [u8; 16]) -> [[u16; 3]; PIXELS] {
    let mut halves = [[0; 3]; PIXELS];

    bcdec_rs::bc6h_half(&block, halves.as_flattened_mut(), 4 * 3, false);

    halves
}

fn lit(block: [u8; 16]) -> Texels {
    halves_in(block).map(|texel| texel.map(|part| f16::from_bits(part).to_f32()))
}

fn stops_of(texels: &Texels) -> Vec<f32> {
    texels
        .as_flattened()
        .iter()
        .map(|part| part.log2())
        .collect()
}

fn block_of(dice: &mut Dice, hues: usize, uneven_by: i32, stops_across: f32) -> Texels {
    let middle = dice.under(16) as f32 - 8.0;

    dice.block_of(hues, true, uneven_by)
        .map(|[red, green, blue, _]| {
            [red, green, blue].map(|part| {
                let stops = (f32::from(part) / 255.0 - 0.5) * stops_across;

                (middle + stops).exp2()
            })
        })
}

fn steps_between(block: [u8; 16], texels: &Texels) -> f32 {
    let squares: f32 = halves_in(block)
        .as_flattened()
        .iter()
        .zip(texels.as_flattened())
        .map(|(half, light)| {
            let apart = f32::from(*half) - f32::from(f16::from_f32(*light).to_bits());

            (apart * TIMES_AS_FINE_AS_A_HALF).powi(2)
        })
        .sum();

    (squares / (PIXELS * 3) as f32).sqrt()
}

#[test]
fn every_mode_of_light_is_unpacked_to_the_error_it_claims() {
    let mut dice = Dice(5);
    let mut taken = BTreeSet::new();

    for hues in 1..=3 {
        for uneven_by in [0, 2, 10, 60] {
            for stops_across in [0.02, 0.5, 4.0, 14.0] {
                for _ in 0..BLOCKS_OF_A_KIND / 16 {
                    let texels = block_of(&mut dice, hues, uneven_by, stops_across);
                    let chosen = chosen_for(&texels);

                    let claimed = (chosen.error / (PIXELS * 3) as f32).sqrt();
                    let block = chosen.written();
                    let found = steps_between(block, &texels);

                    assert!(
                        (claimed - found).abs() <= TIMES_AS_FINE_AS_A_HALF,
                        "{claimed} {found} {texels:?}"
                    );

                    taken.insert(number_of(block));
                }
            }
        }
    }

    assert_eq!(taken, BTreeSet::from(NUMBERS_OF_EVERY_MODE));
}

#[test]
fn an_even_light_is_kept_to_a_part_in_three_hundred_however_bright_or_dark() {
    for light in [
        [1.0, 0.5, 0.25],
        [3e-3, 2e-3, 9e-3],
        [511.7, 2.0, 60.0],
        [60_000.0, 30_000.0, 4.0],
    ] {
        for found in lit(of_light(&[light; PIXELS])) {
            for (found, light) in found.into_iter().zip(light) {
                assert!((found / light - 1.0).abs() < 1.0 / 300.0, "{found} {light}");
            }
        }
    }
}

#[test]
fn darkness_stays_dark_beside_light_and_what_is_too_bright_is_as_bright_as_can_be() {
    let half_lit = std::array::from_fn(|pixel| [if pixel % 4 < 2 { 0.0 } else { 1e9 }; 3]);

    assert_eq!(lit(of_light(&[[0.0; 3]; PIXELS])), [[0.0; 3]; PIXELS]);

    for (found, light) in lit(of_light(&half_lit)).into_iter().zip(half_lit) {
        assert_eq!(found, light.map(|part| part.min(BRIGHTEST)));
    }
}

#[test]
fn a_slow_change_of_light_has_no_step_between_blocks_that_an_eye_could_tell() {
    const STOPS_A_BLOCK: f32 = 0.02;
    const LEAST_TOLD: f32 = 0.014;

    let shade = |across: usize| {
        [1.0, 1.4, 2.2].map(|part| part * (across as f32 / 4.0 * STOPS_A_BLOCK).exp2())
    };
    let across: Vec<Vec<f32>> = (0..64)
        .map(|block| {
            let texels = std::array::from_fn(|pixel| shade(block * 4 + pixel % 4));

            stops_of(&lit(of_light(&texels)))
        })
        .collect();

    for two in across.windows(2) {
        for channel in 0..3 {
            let step = two[1][channel] - two[0][3 * 3 + channel];

            assert!(
                (step - STOPS_A_BLOCK / 4.0).abs() < LEAST_TOLD / 2.0,
                "{step}"
            );
        }
    }
}
