use laurus_core::Coding;

use super::{Bumps, FinishTimes, Over};
use crate::{
    picture::{Picture, as_png},
    texture::{
        Role, Texture, in_blocks,
        unfolded::tests::{SIDE, as_dds},
    },
};

const FLAT: [u8; 4] = [128, 128, 255, 255];
const LEANT: [u8; 4] = [160, 110, 238, 255];
const TILTS: [[u8; 4]; 4] = [
    [179, 128, 243, 255],
    [128, 179, 243, 255],
    [77, 128, 243, 255],
    [128, 77, 243, 255],
];
const ROUGHNESS: u8 = 51;
const METALNESS: u8 = 200;
const MOST_A_CODE_STRAYS: f32 = 2.5 / 255.0;

fn drawn(side: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Picture {
    Picture {
        width: side,
        height: side,
        pixels: (0..side * side)
            .map(|at| pixel(at % side, at / side))
            .collect(),
    }
}

fn bumpy(side: u32, wide: u32) -> Picture {
    drawn(side, |x, y| {
        TILTS[((x / wide) % 2 + (y / wide) % 2 * 2) as usize]
    })
}

fn png(picture: &Picture) -> Vec<u8> {
    as_png(picture).expect("a picture")
}

fn rough(side: u32) -> Vec<u8> {
    png(&drawn(side, |_, _| [0, ROUGHNESS, METALNESS, 255]))
}

fn every_block_of(side: u32, pixel: [u8; 4]) -> Vec<Vec<u8>> {
    (0..Coding::most_levels(side, side))
        .map(|level| {
            let side = (side >> level).max(1);

            in_blocks(
                Coding::FourChannelBlocks,
                side,
                side,
                &vec![pixel; (side * side) as usize],
            )
        })
        .collect()
}

fn standing_out(strength: f32) -> Bumps {
    Bumps::that_stand_out(strength, FinishTimes::Roughness(1.0)).expect("bumps")
}

fn over(finish: &[u8], role: Role, relief: &[u8], bumps: Bumps) -> Texture {
    Texture::from_source_over(finish, role, Some(Over { relief, bumps })).expect("a finish")
}

fn held_at(texture: &Texture, level: usize, channel: usize) -> f32 {
    let pixels = texture.pixels_of(level).expect("its pixels").pixels;
    let all: f32 = pixels.iter().map(|pixel| f32::from(pixel[channel])).sum();

    all / pixels.len() as f32 / 255.0
}

fn widened_by_what_is_left(roughness: f32, left: f32) -> f32 {
    (roughness.powi(4) + 2.0 * (1.0 - left) / left).powf(0.25)
}

fn left_of_the_tilts(strength: f32) -> f32 {
    let [across, _, out, _] = TILTS[0].map(|part| f32::from(part) / 127.5 - 1.0);

    let lean = across / across.hypot(out) * strength;

    (1.0 - lean * lean).sqrt()
}

#[test]
fn a_relief_that_leans_one_way_changes_nothing_of_a_finish_to_the_bit() {
    let finish = rough(SIDE);
    let in_blocks = as_dds(
        Coding::FourChannelBlocks,
        &every_block_of(SIDE, [0, ROUGHNESS, METALNESS, 255]),
    );

    for pixel in [FLAT, LEANT] {
        let relief = png(&drawn(SIDE, |_, _| pixel));

        for finish in [&finish, &in_blocks] {
            let alone = Texture::from_source(finish, Role::RoughnessAndMetalness).expect("alone");
            let over = over(
                finish,
                Role::RoughnessAndMetalness,
                &relief,
                standing_out(1.0),
            );

            assert_eq!(alone, over, "{pixel:?}");
        }
    }
}

#[test]
fn a_coarse_level_is_as_rough_as_what_its_relief_has_lost_and_the_finest_is_as_it_was() {
    let relief = png(&bumpy(SIDE, 1));
    let finish = rough(SIDE);
    let alone = Texture::from_source(&finish, Role::RoughnessAndMetalness).expect("alone");

    for strength in [1.0, 0.5] {
        let over = over(
            &finish,
            Role::RoughnessAndMetalness,
            &relief,
            standing_out(strength),
        );

        let wanted =
            widened_by_what_is_left(f32::from(ROUGHNESS) / 255.0, left_of_the_tilts(strength));

        assert!(wanted > 1.5 * f32::from(ROUGHNESS) / 255.0, "{wanted}");
        assert_eq!(over.levels[0], alone.levels[0]);

        for level in 1..over.levels.len() {
            let [roughness, metalness] = [0, 1].map(|channel| held_at(&over, level, channel));

            assert!(
                (roughness - wanted).abs() < MOST_A_CODE_STRAYS,
                "{level}: {roughness} for {wanted}"
            );
            assert!((metalness - f32::from(METALNESS) / 255.0).abs() < MOST_A_CODE_STRAYS);
        }
    }
}

#[test]
fn a_finish_widens_from_the_level_its_relief_is_lost_at_whatever_the_size_of_each() {
    const WIDE: u32 = 4;

    let role = Role::RoughnessAndMetalness;

    for (side_of_the_relief, side_of_the_finish) in [(64, 64), (128, 32), (64, 256), (96, 64)] {
        let relief = png(&bumpy(side_of_the_relief, WIDE));
        let finish = rough(side_of_the_finish);

        let over = over(&finish, role, &relief, standing_out(1.0));

        let bumps_across = side_of_the_relief / WIDE;

        for level in 1..over.levels.len() {
            let side = side_of_the_finish >> level;
            let roughness = held_at(&over, level, 0) - f32::from(ROUGHNESS) / 255.0;

            if side >= bumps_across && side.is_multiple_of(bumps_across) {
                assert!(roughness.abs() < MOST_A_CODE_STRAYS, "{side}: {roughness}");
            }

            if side * 2 <= bumps_across {
                assert!(roughness > 0.2, "{side}: {roughness}");
            }
        }
    }
}

#[test]
fn the_factor_a_finish_is_multiplied_by_widens_it_by_as_much_as_is_seen() {
    let relief = png(&bumpy(SIDE, 1));
    let finish = png(&drawn(SIDE, |_, _| [0, 102, 0, 255]));

    let halved = Bumps::that_stand_out(0.25, FinishTimes::Roughness(0.5)).expect("bumps");
    let capped = Bumps::that_stand_out(8.0, FinishTimes::Roughness(0.5)).expect("bumps");
    let at_the_most = over(&finish, Role::RoughnessAndMetalness, &relief, capped);
    let over = over(&finish, Role::RoughnessAndMetalness, &relief, halved);

    let seen = held_at(&over, 1, 0) * 0.5;
    let wanted = widened_by_what_is_left(0.2, left_of_the_tilts(0.25));

    assert!(
        (seen - wanted).abs() < MOST_A_CODE_STRAYS,
        "{seen} for {wanted}"
    );
    assert!((held_at(&at_the_most, 1, 0) - 1.0).abs() < MOST_A_CODE_STRAYS);
}

#[test]
fn gloss_in_blocks_goes_where_its_relief_is_lost_and_every_other_block_is_as_it_was() {
    const GLOSS: [u8; 4] = [90, 80, 70, 204];

    let relief = png(&drawn(SIDE, |x, y| {
        if x < SIDE / 2 {
            FLAT
        } else {
            TILTS[(x % 2 + y % 2 * 2) as usize]
        }
    }));
    let given = as_dds(Coding::FourChannelBlocks, &every_block_of(SIDE, GLOSS));

    let bumps = Bumps::that_stand_out(1.0, FinishTimes::Gloss(1.0)).expect("bumps");
    let alone = Texture::from_source(&given, Role::Colour).expect("alone");
    let over = over(&given, Role::Colour, &relief, bumps);

    let (blocks, before) = (over.levels[1].as_chunks::<16>().0, &alone.levels[1]);
    let across = (SIDE / 2 / 4) as usize;

    assert_eq!(over.levels[0], alone.levels[0]);
    assert_eq!(over.coding, alone.coding);

    for (at, (block, before)) in blocks.iter().zip(before.as_chunks::<16>().0).enumerate() {
        assert_eq!(block == before, at % across < across / 2, "{at}");
    }

    let texel = over.pixels_of(1).expect("its pixels").pixels[SIDE as usize / 2 - 1];
    let wanted = 1.0 - widened_by_what_is_left(0.2, left_of_the_tilts(1.0));

    assert!((f32::from(texel[3]) / 255.0 - wanted).abs() < MOST_A_CODE_STRAYS);
    assert!(
        texel
            .iter()
            .zip(GLOSS)
            .take(3)
            .all(|(kept, given)| kept.abs_diff(given) <= 3)
    );
}

#[test]
fn what_does_not_stand_out_or_is_not_rough_at_all_has_no_bumps() {
    let bumps = |strength, factor| Bumps::that_stand_out(strength, FinishTimes::Roughness(factor));

    for (strength, factor) in [(0.0, 1.0), (1.0, 0.0), (f32::NAN, 1.0), (1.0, f32::NAN)] {
        assert_eq!(bumps(strength, factor), None);
    }

    assert_eq!(bumps(-1.0, 1.0), bumps(1.0, 1.0));
    assert_eq!(bumps(f32::INFINITY, 1.0), bumps(1e9, 7.0));
    assert_ne!(
        bumps(1.0, 1.0),
        Bumps::that_stand_out(1.0, FinishTimes::Gloss(1.0))
    );
}
