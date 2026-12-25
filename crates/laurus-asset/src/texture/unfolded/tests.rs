use imgio::{
    Format,
    ktx2::{Supercompression, WriteOptions},
};
use laurus_color::ColoursIn;
use laurus_core::Coding;

use super::standing_out;
use crate::{
    cells::{Cells, ReadAs},
    ktx2::tests::around_blocks,
    texture::{Role, Texture, in_blocks},
};

const TILE: u32 = 16;
const TILES: u32 = 4;
pub const SIDE: u32 = TILE * TILES;
const BLOCKS_OF_FOUR: u32 = 98;
const BLOCKS_OF_TWO: u32 = 83;
const MOST_A_BLOCK_STRAYS: u8 = 6;

const COLOURS: [[u8; 4]; 4] = [
    [220, 20, 20, 255],
    [20, 220, 20, 255],
    [20, 20, 220, 255],
    [230, 230, 230, 255],
];
const TILTS: [[u8; 4]; 4] = [
    [208, 128, 228, 255],
    [128, 208, 228, 255],
    [48, 128, 228, 255],
    [128, 48, 228, 255],
];

fn tile_at(x: u32, y: u32) -> u32 {
    y / TILE * TILES + x / TILE
}

fn drawn_in(palette: [[u8; 4]; 4], tile: u32) -> [u8; 4] {
    palette[((tile % TILES + tile / TILES * 2) % 4) as usize]
}

fn levels_that_bleed(coding: Coding, palette: [[u8; 4]; 4]) -> Vec<Vec<u8>> {
    let finest: Vec<[u8; 4]> = (0..SIDE * SIDE)
        .map(|at| drawn_in(palette, tile_at(at % SIDE, at / SIDE)))
        .collect();

    (0..Coding::most_levels(SIDE, SIDE))
        .map(|level| {
            let side = SIDE >> level;

            let pixels: Vec<[u8; 4]> = if level == 0 {
                finest.clone()
            } else {
                vec![[255, 0, 255, 255]; (side * side) as usize]
            };

            in_blocks(coding, side, side, &pixels)
        })
        .collect()
}

pub fn as_dds(coding: Coding, levels: &[Vec<u8>]) -> Vec<u8> {
    let format = match coding {
        Coding::TwoChannelBlocks => BLOCKS_OF_TWO,
        _ => BLOCKS_OF_FOUR,
    };
    let mut bytes = b"DDS ".to_vec();

    bytes.resize(148, 0);

    for (at, number) in [
        (12, SIDE),
        (16, SIDE),
        (28, levels.len() as u32),
        (84, u32::from_le_bytes(*b"DX10")),
        (128, format),
        (132, 3),
        (140, 1),
    ] {
        bytes[at..at + 4].copy_from_slice(&number.to_le_bytes());
    }

    bytes.extend(levels.iter().flatten());
    bytes
}

fn as_ktx2(coding: Coding, levels: &[Vec<u8>]) -> Vec<u8> {
    let format = match coding {
        Coding::TwoChannelBlocks => Format::Bc5Unorm,
        _ => Format::Bc7Unorm,
    };

    around_blocks(
        format,
        (SIDE, SIDE),
        levels,
        &WriteOptions {
            supercompression: Supercompression::Zstd(3),
            key_values: &[],
        },
    )
}

fn level_as_pixels(texture: &Texture, level: u32, role: Role) -> (u32, Vec<[u8; 4]>) {
    let (width, height) = Coding::level_of(texture.width, texture.height, level);

    let alone = Texture {
        width,
        height,
        levels: vec![texture.levels[level as usize].clone()],
        ..texture.clone()
    };
    let pixels = alone
        .unfolded_for(role)
        .expect("what blocks hold")
        .picture
        .pixels;

    (width, pixels)
}

fn read_as(role: Role, cells: Cells) -> ReadAs {
    ReadAs {
        role,
        cells,
        ..role.into()
    }
}

fn strays(found: [u8; 4], wanted: [u8; 4]) -> u8 {
    found[..2]
        .iter()
        .zip(&wanted[..2])
        .map(|(found, wanted)| found.abs_diff(*wanted))
        .max()
        .unwrap_or(0)
}

#[test]
fn a_set_in_a_dds_or_a_ktx2_shows_no_neighbour_at_any_level_read_in_cells() {
    for (role, coding, palette) in [
        (Role::Colour, Coding::FourChannelBlocks, COLOURS),
        (Role::Normal, Coding::TwoChannelBlocks, TILTS),
        (Role::Normal, Coding::FourChannelBlocks, TILTS),
    ] {
        let levels = levels_that_bleed(coding, palette);

        for file in [as_dds(coding, &levels), as_ktx2(coding, &levels)] {
            let set = Texture::from_source(&file, read_as(role, Cells::Tiles([TILE; 2])))
                .expect("a set of tiles");
            let laid = set.laid.expect("cells with room around them");

            assert!(set.levels.len() > 1);

            for level in 0..set.levels.len() as u32 {
                let (width, pixels) = level_as_pixels(&set, level, role);

                for (at, found) in (0..).zip(&pixels) {
                    let texel: [u32; 2] = [at % width, at / width];
                    let [column, row] =
                        [0, 1].map(|axis| (texel[axis] << level) / laid.pitch[axis]);

                    let wanted = drawn_in(palette, row * TILES + column);

                    assert!(
                        strays(*found, wanted) <= MOST_A_BLOCK_STRAYS,
                        "{role:?} at {texel:?} of level {level}: {found:?}, not {wanted:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_set_in_a_dds_or_a_ktx2_read_nearest_keeps_its_finest_level_and_halves_the_rest_tile_by_tile() {
    for (role, coding, palette) in [
        (Role::Colour, Coding::FourChannelBlocks, COLOURS),
        (Role::Normal, Coding::TwoChannelBlocks, TILTS),
    ] {
        let levels = levels_that_bleed(coding, palette);

        for file in [as_dds(coding, &levels), as_ktx2(coding, &levels)] {
            let set = Texture::from_source(&file, read_as(role, Cells::Adjoining([1, 1])))
                .expect("a set of tiles");

            assert_eq!(set.laid, None);
            assert_eq!(set.levels[0], levels[0]);
            assert_eq!(set.levels.len(), levels.len());

            for level in 0..=(TILE / 4).ilog2() {
                let (width, pixels) = level_as_pixels(&set, level, role);

                for (at, found) in (0..).zip(&pixels) {
                    let texel: [u32; 2] = [at % width, at / width];
                    let wanted = drawn_in(palette, tile_at(texel[0] << level, texel[1] << level));

                    assert!(
                        strays(*found, wanted) <= MOST_A_BLOCK_STRAYS,
                        "{role:?} at {texel:?} of level {level}: {found:?}, not {wanted:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_picture_in_blocks_that_is_no_set_keeps_every_level_it_brought() {
    let levels = levels_that_bleed(Coding::FourChannelBlocks, COLOURS);

    for file in [
        as_dds(Coding::FourChannelBlocks, &levels),
        as_ktx2(Coding::FourChannelBlocks, &levels),
    ] {
        let whole = Texture::from_source(&file, Role::Colour).expect("a picture");

        assert_eq!(whole.levels, levels);
    }
}

#[test]
fn two_channels_of_a_normal_say_how_far_it_stands_out() {
    assert_eq!(standing_out([128, 128, 0, 255]), [128, 128, 255, 255]);
    assert_eq!(standing_out([255, 128, 0, 255]), [255, 128, 128, 255]);
}

#[test]
fn a_cover_says_what_a_picture_shows_of_itself_at_the_coarsest_level_that_is_fine_enough() {
    let halves = |side: u32| -> Vec<[u8; 4]> {
        (0..side * side)
            .map(|at| [40, 40, 40, if at % side < side / 2 { 255 } else { 0 }])
            .collect()
    };
    let texture = Texture {
        coding: Coding::FourCurvedChannelBlocks,
        width: SIDE,
        height: SIDE,
        levels: [SIDE, SIDE / 2]
            .map(|side| in_blocks(Coding::FourCurvedChannelBlocks, side, side, &halves(side)))
            .to_vec(),
        laid: None,
        colours: ColoursIn::Bt709,
    };
    let relief = Texture {
        coding: Coding::TwoChannelBlocks,
        ..texture.clone()
    };

    for (wanted, width) in [(8, SIDE / 2), (SIDE, SIDE), (SIDE * 8, SIDE)] {
        let cover = texture.cover(wanted).expect("a cover");

        assert_eq!(cover.width, width);
        assert_eq!(cover.alpha_at([0.1, 0.9]), 255);
        assert_eq!(cover.alpha_at([0.9, 0.1]), 0);
        assert_eq!(cover.alpha_at([-3.0, 0.5]), 255);
        assert_eq!(cover.alpha_at([7.0, f32::NAN]), 0);
    }

    assert!(relief.cover(8).is_none());
}
