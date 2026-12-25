use super::{Cells, Laid, ReadAs, laid_out};
use crate::{
    error::Error,
    picture::{LONGEST_SIDE, Picture},
    texture::{Role, Since, Texture, apart::tests::in_one_piece, with_levels_read_apart},
};

fn numbered(width: u32, height: u32) -> Picture {
    Picture {
        width,
        height,
        pixels: (0..width * height)
            .map(|at| [(at % width) as u8, (at / width) as u8, 0, 255])
            .collect(),
    }
}

fn read_at(picture: &Picture, [x, y]: [u32; 2]) -> [u32; 2] {
    let [across, down, ..] = picture.pixels[(y * picture.width + x) as usize];

    [across, down].map(u32::from)
}

#[test]
fn every_cell_keeps_its_texels_and_is_surrounded_by_those_of_its_own_edge() {
    let drawn = [
        (Cells::Tiles([16; 2]), [64, 32], [16, 16]),
        (Cells::Tiles([16; 2]), [70, 40], [16, 16]),
        (Cells::Tiles([5; 2]), [20, 20], [5, 5]),
        (Cells::Tiles([32, 48]), [96, 100], [32, 48]),
        (Cells::Frames([4, 2]), [96, 64], [24, 32]),
        (Cells::Frames([3, 1]), [50, 20], [16, 20]),
    ];

    for (cells, [width, height], cell) in drawn {
        let source = numbered(width, height);
        let (picture, laid, levels) = laid_out(&source, cells).expect("cells");

        assert_eq!(laid.cell, cell, "{cells:?}");

        for down in 0..picture.height {
            for across in 0..picture.width {
                let at = [across, down];
                let read = read_at(&picture, at);
                let whose = [0, 1].map(|axis| at[axis] / laid.pitch[axis]);
                let first = [0, 1].map(|axis| {
                    cells.starts(axis, whose[axis], [laid.count[axis], laid.source[axis]])
                });

                let nearest = [0, 1].map(|axis| {
                    let within = (at[axis] % laid.pitch[axis])
                        .saturating_sub(laid.offset[axis])
                        .min(cell[axis] - 1);

                    first[axis] + within
                });

                assert_eq!(read, nearest, "{cells:?} at {at:?}");
            }
        }

        let coarsest = 1 << (levels - 1);

        for axis in 0..2 {
            let after = laid.pitch[axis] - laid.offset[axis] - laid.cell[axis];

            assert!(laid.offset[axis] >= coarsest, "{cells:?}: {laid:?}");
            assert!(after >= coarsest, "{cells:?}: {laid:?}");
            assert!(
                laid.pitch[axis].is_multiple_of(4 * coarsest),
                "{cells:?}: {laid:?}"
            );
        }
    }
}

#[test]
fn a_picture_that_is_one_cell_or_too_large_to_lay_out_is_left_whole() {
    let small = numbered(16, 16);
    let long = Picture {
        width: LONGEST_SIDE,
        height: 1,
        pixels: vec![[0; 4]; LONGEST_SIDE as usize],
    };

    for cells in [
        Cells::Whole,
        Cells::Tiles([16; 2]),
        Cells::Tiles([0; 2]),
        Cells::Tiles([8, 0]),
        Cells::Tiles([0, 8]),
        Cells::Tiles([17; 2]),
        Cells::Frames([1, 1]),
        Cells::Frames([17, 1]),
        Cells::Frames([0, 2]),
    ] {
        assert!(laid_out(&small, cells).is_none(), "{cells:?}");
    }

    assert!(laid_out(&long, Cells::Tiles([1; 2])).is_none());
}

#[test]
fn a_cell_is_read_from_its_first_texel_to_its_last_and_one_past_the_end_is_none() {
    let (picture, laid, _) = laid_out(&numbered(64, 32), Cells::Tiles([16; 2])).expect("cells");
    let size = [picture.width, picture.height].map(|side| side as f32);

    for cell in 0..8 {
        let [from, to] = laid.corners_of(cell).expect("a cell");

        let texels = [from, to].map(|corner| [corner[0] * size[0], corner[1] * size[1]]);

        let first = read_at(&picture, texels[0].map(|along| along as u32));
        let last = read_at(&picture, texels[1].map(|along| along as u32 - 1));

        assert_eq!(first, [cell % 4 * 16, cell / 4 * 16]);
        assert_eq!(last, [cell % 4 * 16 + 15, cell / 4 * 16 + 15]);
    }

    assert!(laid.corners_of(8).is_none());
}

#[test]
fn pictures_of_the_same_cells_are_read_alike_only_where_their_shares_are() {
    let laid = |side: u32, cells: Cells| -> Laid {
        laid_out(&numbered(side, side), cells).expect("cells").1
    };

    let whole = laid(128, Cells::Frames([4, 4]));
    let half = laid(64, Cells::Frames([4, 4]));
    let odd = laid(100, Cells::Frames([4, 4]));
    let others = laid(128, Cells::Frames([2, 2]));

    assert!(whole.is_read_at_the_same_shares_as(&whole));
    assert!(whole.is_read_at_the_same_shares_as(&half));
    assert!(!whole.is_read_at_the_same_shares_as(&odd));
    assert!(!whole.is_read_at_the_same_shares_as(&others));
}

fn png_of(picture: &Picture) -> Vec<u8> {
    let mut png = Vec::new();

    let mut encoder = png::Encoder::new(&mut png, picture.width, picture.height);

    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);

    let mut writer = encoder.write_header().expect("a header");

    writer
        .write_image_data(picture.pixels.as_flattened())
        .expect("a picture");
    writer.finish().expect("a picture");

    png
}

#[test]
fn a_texture_in_cells_is_read_back_as_it_was_stored_in_one_piece_or_by_its_levels() {
    let png = png_of(&numbered(64, 32));

    let in_cells = Texture::from_source(
        &png,
        ReadAs {
            role: Role::Colour,
            cells: Cells::Tiles([16; 2]),
            ..Role::Colour.into()
        },
    )
    .expect("a texture");
    let whole = Texture::from_source(&png, Role::Colour).expect("a texture");

    let laid = in_cells.laid.expect("cells");

    assert_eq!(laid.source, [64, 32]);
    assert_eq!(in_cells.levels.len(), 2);
    assert_eq!(
        Texture::unpacked(&in_cells.packed()).expect("what was stored"),
        in_cells
    );

    assert_eq!(whole.laid, None);

    for texture in [in_cells, whole] {
        let before = [&[0; 4], &in_one_piece(&texture)[..]].concat();
        let brought_up = with_levels_read_apart(before).expect("what was stored before");
        let coarser = Texture::from(texture.clone().since(Since::Level(1)));

        assert_eq!(brought_up[4..], texture.packed());
        assert_eq!(coarser.laid, texture.laid);
    }
}

#[test]
fn cells_that_do_not_fit_what_holds_them_are_refused() {
    let png = png_of(&numbered(64, 32));
    let read_as = ReadAs {
        role: Role::Colour,
        cells: Cells::Tiles([16; 2]),
        ..Role::Colour.into()
    };

    let whole = Texture::from_source(&png, read_as).expect("a texture");
    let fits = whole.laid.expect("cells");

    let broken = [
        Laid {
            cell: [0, 16],
            ..fits
        },
        Laid {
            count: [5, 2],
            ..fits
        },
        Laid {
            offset: [u32::MAX, 0],
            ..fits
        },
        Laid {
            cell: [16, 60],
            ..fits
        },
        Laid {
            source: [0, 32],
            ..fits
        },
        Laid {
            pitch: [u32::MAX; 2],
            ..fits
        },
    ];

    for laid in broken {
        let packed = Texture {
            laid: Some(laid),
            ..whole.clone()
        }
        .packed();

        assert!(
            matches!(Texture::unpacked(&packed), Err(Error::Unreadable { .. })),
            "{laid:?}"
        );
    }
}
