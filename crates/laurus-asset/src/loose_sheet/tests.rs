use super::{FrameArea, LooseSheet};
use crate::{
    error::Error,
    picture::{Picture, as_png},
    texture::{Role, Texture},
};

const INK: [u8; 4] = [255, 0, 0, 255];
const CLEAR: [u8; 4] = [0; 4];

fn inked([wide, high]: [u32; 2], areas: &[[u32; 4]]) -> Picture {
    let mut pixels = vec![CLEAR; (wide * high) as usize];

    for [left, top, across, down] in areas {
        for y in *top..top + down {
            for x in *left..left + across {
                pixels[(y * wide + x) as usize] = INK;
            }
        }
    }

    Picture {
        width: wide,
        height: high,
        pixels,
    }
}

fn found(size: [u32; 2], areas: &[[u32; 4]]) -> Vec<[u32; 4]> {
    LooseSheet::found(&inked(size, areas))
        .expect("a sheet")
        .frames
        .iter()
        .map(|area| [area.left, area.top, area.wide(), area.high()])
        .collect()
}

#[test]
fn texels_that_touch_at_their_corners_are_one_frame_and_those_apart_are_two() {
    let touching = found([20, 20], &[[0, 0, 3, 3], [3, 3, 3, 3]]);
    let apart = found([20, 20], &[[0, 0, 3, 3], [4, 0, 3, 3]]);

    assert_eq!(touching, [[0, 0, 6, 6]]);
    assert_eq!(apart, [[0, 0, 3, 3], [4, 0, 3, 3]]);
}

#[test]
fn boxes_that_overlap_are_one_frame_however_many_times_that_brings_others_in() {
    let ring = [[0, 0, 10, 1], [0, 0, 1, 10], [9, 3, 1, 8], [3, 10, 6, 1]];
    let within = [[5, 5, 2, 2]];

    let frames = found([40, 40], &[&ring[..], &within[..]].concat());

    assert_eq!(frames, [[0, 0, 10, 11]]);
}

#[test]
fn a_speck_near_its_body_stays_with_it_and_one_farther_off_does_not() {
    let near = found([60, 60], &[[0, 10, 20, 20], [24, 12, 2, 2]]);
    let far = found([60, 60], &[[0, 10, 20, 20], [25, 12, 2, 2]]);
    let alike = found([60, 60], &[[0, 0, 4, 4], [6, 0, 4, 4]]);

    assert_eq!(near, [[0, 10, 26, 20]]);
    assert_eq!(far.len(), 2);
    assert_eq!(alike.len(), 2);
}

#[test]
fn frames_count_as_they_are_read_in_rows_of_uneven_heights() {
    let frames = found(
        [100, 100],
        &[
            [60, 4, 10, 20],
            [30, 12, 10, 6],
            [0, 0, 10, 14],
            [50, 50, 10, 10],
            [5, 55, 10, 30],
        ],
    );

    let lefts: Vec<u32> = frames.iter().map(|[left, ..]| *left).collect();

    assert_eq!(lefts, [0, 30, 60, 5, 50]);
}

#[test]
fn a_picture_that_is_all_clear_or_all_drawn_is_one_frame_of_its_size() {
    let empty = found([7, 5], &[]);
    let full = found([7, 5], &[[0, 0, 7, 5]]);

    assert_eq!(empty, [[0, 0, 7, 5]]);
    assert_eq!(full, [[0, 0, 7, 5]]);
}

#[test]
fn more_frames_than_are_read_are_refused() {
    let dots: Vec<[u32; 4]> = (0..1025)
        .map(|at| [(at % 41) * 2, (at / 41) * 2, 1, 1])
        .collect();

    let refused = LooseSheet::found(&inked([100, 100], &dots));

    assert!(matches!(
        refused,
        Err(Error::LooseSheetOfTooManyFrames { most: 1024 })
    ));
}

#[test]
fn frames_that_grow_past_what_is_laid_are_refused_before_it_is() {
    let mut areas = vec![[0, 0, 5000, 1]];

    areas.extend((0..8).map(|at| [at * 2, 3, 1, 5000]));

    let refused = LooseSheet::found(&inked([5000, 5004], &areas));

    assert!(matches!(refused, Err(Error::LooseSheetTooLarge { .. })));
}

#[test]
fn frames_are_laid_evenly_in_the_middle_across_and_standing_on_the_bottom() {
    let picture = inked([30, 10], &[[1, 1, 6, 8], [12, 2, 2, 3]]);

    let sheet = LooseSheet::found(&picture).expect("a sheet");
    let laid = sheet.laid(&picture, CLEAR).expect("laid");
    let inked_at: Vec<(u32, u32)> = (0..laid.width * laid.height)
        .filter(|at| laid.pixels[*at as usize] == INK)
        .map(|at| (at % laid.width, at / laid.width))
        .collect();

    assert_eq!((sheet.cell, sheet.grid), ([6, 8], [2, 1]));
    assert_eq!([laid.width, laid.height], [12, 8]);
    assert_eq!(inked_at.len(), 6 * 8 + 2 * 3);
    assert!(inked_at.contains(&(8, 7)) && inked_at.contains(&(9, 5)));
    assert!(!inked_at.contains(&(7, 7)) && !inked_at.contains(&(8, 4)));
    assert_eq!(
        sheet.frames[0],
        FrameArea {
            left: 1,
            top: 1,
            right: 7,
            bottom: 9
        }
    );
}

#[test]
fn a_picture_of_another_size_than_the_colour_is_not_cut_by_it() {
    let sheet = LooseSheet::found(&inked([30, 10], &[[1, 1, 6, 8]])).expect("a sheet");

    let refused = sheet.laid(&inked([15, 5], &[]), CLEAR);

    assert!(matches!(
        refused,
        Err(Error::LooseSheetOfAnotherSize {
            of_the_colour: [30, 10],
            own: [15, 5]
        })
    ));
}

#[test]
fn normals_are_laid_by_the_boxes_of_the_colour_and_not_their_own() {
    let colour = as_png(&inked([30, 10], &[[1, 1, 6, 8], [12, 2, 2, 3]])).expect("a png");
    let normals = as_png(&inked([30, 10], &[[0, 0, 30, 10]])).expect("a png");
    let smaller = as_png(&inked([15, 5], &[[0, 0, 15, 5]])).expect("a png");

    let laid = Texture::from_a_loose_sheet(&normals, &colour, Role::Normal).expect("laid");
    let refused = Texture::from_a_loose_sheet(&smaller, &colour, Role::Normal);

    assert_eq!([laid.width, laid.height], [12, 8]);
    assert!(matches!(
        refused,
        Err(Error::LooseSheetOfAnotherSize {
            of_the_colour: [30, 10],
            own: [15, 5]
        })
    ));
}
