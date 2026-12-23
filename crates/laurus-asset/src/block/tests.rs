mod lit;
mod specified;

use std::collections::BTreeSet;

use specified::{READ_BY_ANOTHER_DECODER, anchors_of, mode_of, part_of, unpacked};

use super::{
    BYTES, PIXELS,
    chosen::chosen_for,
    four_channels, least_alpha,
    modes::{PARTITIONS, anchor_of, holds, pixels_of},
    two_channels,
};

const BLOCKS_OF_A_KIND: usize = 4000;

struct Dice(u64);

impl Dice {
    fn under(&mut self, most: u32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;

        (self.0 >> 32) as i32 % most as i32
    }

    fn pixel(&mut self) -> [i32; 4] {
        [0; 4].map(|_| self.under(256))
    }

    fn block_of(&mut self, hues: usize, opaque: bool, uneven_by: i32) -> [[u8; 4]; PIXELS] {
        let hues: Vec<_> = (0..hues)
            .map(|_| (self.pixel(), [0; 2].map(|_| self.under(4))))
            .collect();

        std::array::from_fn(|pixel| {
            let at = [pixel as i32 % 4, pixel as i32 / 4];
            let nearest = hues
                .iter()
                .min_by_key(|(_, hue)| (hue[0] - at[0]).pow(2) + (hue[1] - at[1]).pow(2));
            let colour = nearest.map_or([0; 4], |(colour, _)| *colour);
            let off = self.under(uneven_by as u32 * 2 + 1) - uneven_by;

            let [red, green, blue, alpha] = colour.map(|part| (part + off).clamp(0, 255) as u8);

            [red, green, blue, if opaque { 255 } else { alpha }]
        })
    }
}

fn error_between(a: &[[u8; 4]; PIXELS], b: &[[u8; 4]; PIXELS]) -> f32 {
    a.as_flattened()
        .iter()
        .zip(b.as_flattened())
        .map(|(a, b)| f32::from(a.abs_diff(*b)).powi(2))
        .sum()
}

fn of_hex<const N: usize>(written: &str) -> [u8; N] {
    std::array::from_fn(|byte| {
        u8::from_str_radix(&written[byte * 2..][..2], 16).expect("two digits")
    })
}

fn written(fields: &[(u32, u128)]) -> [u8; BYTES] {
    let mut at = 0;
    let mut bits = 0;

    for (count, value) in fields {
        bits |= value << at;
        at += count;
    }

    bits.to_le_bytes()
}

#[test]
fn no_pixel_of_a_block_is_clearer_than_its_least_alpha_says() {
    for (first, last) in [(255, 255), (0, 255), (90, 200), (17, 17)] {
        let mut pixels = [[10, 20, 30, first]; PIXELS];

        pixels[9][3] = last;

        let block = four_channels(&pixels);
        let clearest = unpacked(block).map(|pixel| pixel[3]).into_iter().min();

        assert!(Some(least_alpha(&block)) <= clearest);
        assert_eq!(least_alpha(&block) == 255, first == 255);
    }
}

#[test]
fn the_least_alpha_is_read_out_of_every_mode_and_wherever_a_channel_was_turned_to() {
    let without_alpha = written(&[(4, 1 << 3), (60, 0)]);
    let of_six_bits = written(&[(5, 1 << 4), (3, 0), (30, 0), (6, 63), (6, 32)]);
    let turned_to_green = written(&[
        (5, 1 << 4),
        (2, 2),
        (1, 0),
        (10, 0),
        (5, 31),
        (5, 16),
        (10, 0),
        (12, 0),
    ]);
    let of_eight_bits = written(&[(6, 1 << 5), (2, 0), (42, 0), (8, 200), (8, 77)]);
    let of_two_parts = written(&[
        (8, 1 << 7),
        (6, 0),
        (60, 0),
        (5, 31),
        (5, 31),
        (5, 16),
        (5, 31),
        (4, 0b1011),
    ]);

    assert_eq!(least_alpha(&without_alpha), 255);
    assert_eq!(least_alpha(&of_six_bits), 130);
    assert_eq!(least_alpha(&turned_to_green), 132);
    assert_eq!(least_alpha(&of_eight_bits), 77);
    assert_eq!(least_alpha(&of_two_parts), 130);
    assert_eq!(least_alpha(&[0; BYTES]), 0);
}

fn channel_of(block: &[u8]) -> [u8; PIXELS] {
    let (most, least) = (u32::from(block[0]), u32::from(block[1]));
    let mut bytes = [0; 8];

    bytes[..6].copy_from_slice(&block[2..8]);

    let bits = u64::from_le_bytes(bytes);
    let mut values = [0; PIXELS];

    assert!(most >= least);

    for (pixel, value) in values.iter_mut().enumerate() {
        *value = match (bits >> (pixel * 3) & 7) as u32 {
            0 => most as u8,
            1 => least as u8,
            index => (((8 - index) * most + (index - 1) * least) as f32 / 7.0).round() as u8,
        };
    }

    values
}

fn worst(a: &[[u8; 4]; PIXELS], b: &[[u8; 4]; PIXELS]) -> u8 {
    a.iter()
        .flatten()
        .zip(b.iter().flatten())
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0)
}

#[test]
fn one_colour_comes_back_as_it_was() {
    for colour in [
        [0, 0, 0, 255],
        [255, 255, 255, 255],
        [13, 200, 97, 255],
        [1, 2, 3, 4],
    ] {
        let block = [colour; PIXELS];

        assert!(
            worst(&unpacked(four_channels(&block)), &block) <= 1,
            "{colour:?}"
        );
    }
}

#[test]
fn a_ramp_between_two_colours_is_kept_closely_and_stays_opaque() {
    let mut block = [[0; 4]; PIXELS];

    for (pixel, into) in block.iter_mut().enumerate() {
        let across = pixel as u8;

        *into = [200 - across * 9, 30 + across * 6, 90 + across, 255];
    }

    let back = unpacked(four_channels(&block));

    assert!(worst(&back, &block) <= 3, "{back:?}");
    assert!(back.iter().all(|pixel| pixel[3] == 255));
}

#[test]
fn a_hard_edge_keeps_both_its_sides() {
    let mut block = [[250, 10, 10, 255]; PIXELS];

    for pixel in block.iter_mut().skip(5) {
        *pixel = [10, 10, 250, 0];
    }

    assert!(worst(&unpacked(four_channels(&block)), &block) <= 1);
}

#[test]
fn two_channels_are_kept_apart() {
    let mut block = [[0; 4]; PIXELS];

    for (pixel, into) in block.iter_mut().enumerate() {
        *into = [pixel as u8 * 14 + 20, 240 - (pixel as u8 % 3) * 70, 0, 0];
    }

    let bytes = two_channels(&block);
    let (first, second) = (channel_of(&bytes[..8]), channel_of(&bytes[8..]));

    for pixel in 0..PIXELS {
        assert!(first[pixel].abs_diff(block[pixel][0]) <= 15);
        assert!(second[pixel].abs_diff(block[pixel][1]) <= 10);
    }
}

#[test]
fn the_partitions_and_their_anchors_are_those_the_specification_draws() {
    for parts in 1..=3 {
        for partition in 0..if parts == 1 { 1 } else { PARTITIONS } {
            for part in 0..parts {
                let own = pixels_of(parts, partition, part);

                assert!(
                    (0..PIXELS).all(
                        |pixel| holds(own, pixel) == (part_of(parts, partition, pixel) == part)
                    )
                );
                assert_eq!(
                    anchor_of(parts, partition, part),
                    anchors_of(parts, partition)[part]
                );
            }
        }
    }
}

#[test]
fn a_block_of_any_mode_is_unpacked_here_as_another_decoder_unpacked_it() {
    for (mode, (block, pixels)) in READ_BY_ANOTHER_DECODER.into_iter().enumerate() {
        let block = of_hex(block);

        assert_eq!(mode_of(&block), mode);
        assert_eq!(
            unpacked(block).as_flattened(),
            of_hex::<{ PIXELS * 4 }>(pixels)
        );
    }
}

#[test]
fn every_mode_that_is_taken_is_unpacked_to_the_error_it_claims() {
    let mut dice = Dice(1);
    let mut taken = BTreeSet::new();

    for hues in 1..=4 {
        for opaque in [true, false] {
            for uneven_by in [0, 6, 40] {
                for _ in 0..BLOCKS_OF_A_KIND / 8 {
                    let pixels = dice.block_of(hues, opaque, uneven_by);
                    let chosen = chosen_for(&pixels);
                    let claimed = chosen.error;
                    let block = chosen.written();

                    let off = error_between(&unpacked(block), &pixels);

                    assert!(
                        (claimed - off).abs() <= off * 1e-5,
                        "{claimed} {off} {pixels:?}"
                    );

                    taken.insert(mode_of(&block));
                }
            }
        }
    }

    assert_eq!(taken, BTreeSet::from([0, 1, 2, 3, 4, 6, 7]));
}

#[test]
fn an_opaque_block_stays_opaque_whatever_mode_it_takes() {
    let mut dice = Dice(2);

    for turn in 0..BLOCKS_OF_A_KIND {
        let block = four_channels(&dice.block_of(1 + turn % 5, true, 1 + turn as i32 % 60));

        assert_eq!(least_alpha(&block), 255);
        assert!(unpacked(block).iter().all(|pixel| pixel[3] == 255));
    }
}

#[test]
fn hues_with_nothing_in_common_are_each_kept() {
    let mut dice = Dice(3);

    for (hues, most) in [(2, 1.2), (3, 1.6)] {
        let off: f32 = (0..BLOCKS_OF_A_KIND)
            .map(|_| {
                let pixels = dice.block_of(hues, true, 3);

                error_between(&unpacked(four_channels(&pixels)), &pixels)
            })
            .sum();
        let off_by = (off / (BLOCKS_OF_A_KIND * PIXELS * 3) as f32).sqrt();

        assert!(off_by <= most, "{hues} hues: {off_by}");
    }
}

#[test]
fn an_alpha_that_follows_no_colour_is_kept_beside_it() {
    let pixels = std::array::from_fn(|pixel| {
        let (across, down) = (pixel as u8 % 4, pixel as u8 / 4);

        [
            60 + across * 50,
            40 + across * 40,
            30 + across * 10,
            down * 85,
        ]
    });

    assert!(worst(&unpacked(four_channels(&pixels)), &pixels) <= 8);
}
