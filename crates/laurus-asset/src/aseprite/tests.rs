use std::iter;

use fdeflate::compress_to_vec;

use super::{Amiss, Bound, Film, Goes, MOST_FRAMES, blend::Blend, laid_in};
use crate::{
    error::{Error, Result, Unsupported},
    picture::{Misread, Picture, decoded, misread_of, size_of_a_picture},
};

const ALL_FLAGS: u32 = 1;
const GROUPS_MIXED: u32 = 3;
const SHOWN: u16 = 1;
const BACKGROUND: u16 = 9;
const REFERENCE: u16 = 65;
const DRAWN: u16 = 0;
const GROUP: u16 = 1;
const TILED: u16 = 2;
const NORMAL: u16 = 0;
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const CLEAR: [u8; 4] = [0; 4];
const ACROSS: u32 = 1 << 31;
const DOWN: u32 = 1 << 30;
const OVER: u32 = 1 << 29;

type Chunk = (u16, Vec<u8>);

pub struct Drawing {
    size: [u16; 2],
    bits: u16,
    flags: u32,
    clear: u8,
    pixel: [u8; 2],
    frames: Vec<(u16, Vec<Chunk>)>,
}

#[derive(Clone, Copy)]
struct Cel {
    layer: u16,
    at: [i16; 2],
    opacity: u8,
    lifted: i16,
}

fn words(words: &[u16]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn longs(longs: &[u32]) -> Vec<u8> {
    longs.iter().flat_map(|long| long.to_le_bytes()).collect()
}

fn text(text: &str) -> Vec<u8> {
    [&words(&[text.len() as u16])[..], text.as_bytes()].concat()
}

fn layer_of(flags: u16, kind: u16, deep: u16, blend: u16, opacity: u8) -> Chunk {
    let mut bytes = words(&[flags, kind, deep, 0, 0, blend]);

    bytes.extend([opacity, 0, 0, 0]);
    bytes.extend(text("a layer"));

    (0x2004, bytes)
}

fn plain_layer() -> Chunk {
    layer_of(SHOWN, DRAWN, 0, NORMAL, 255)
}

fn layer_of_tiles(tileset: u32) -> Chunk {
    let (kind, mut bytes) = layer_of(SHOWN, TILED, 0, NORMAL, 255);

    bytes.extend(tileset.to_le_bytes());

    (kind, bytes)
}

const fn on(layer: u16) -> Cel {
    Cel {
        layer,
        at: [0; 2],
        opacity: 255,
        lifted: 0,
    }
}

impl Cel {
    fn begun(self, kind: u16) -> Vec<u8> {
        let mut bytes = words(&[self.layer]);

        bytes.extend(self.at.iter().flat_map(|at| at.to_le_bytes()));
        bytes.push(self.opacity);
        bytes.extend(kind.to_le_bytes());
        bytes.extend(self.lifted.to_le_bytes());
        bytes.extend([0; 5]);
        bytes
    }

    fn raw(self, size: [u16; 2], pixels: &[u8]) -> Chunk {
        (0x2005, [&self.begun(0)[..], &words(&size), pixels].concat())
    }

    fn linked(self, to: u16) -> Chunk {
        (0x2005, [self.begun(1), words(&[to])].concat())
    }

    fn deflated(self, size: [u16; 2], pixels: &[u8]) -> Chunk {
        (
            0x2005,
            [self.begun(2), words(&size), compress_to_vec(pixels)].concat(),
        )
    }

    fn tiles(self, size: [u16; 2], tiles: &[u32]) -> Chunk {
        (
            0x2005,
            [
                self.begun(3),
                words(&size),
                words(&[32]),
                longs(&[0x1fff_ffff, ACROSS, DOWN, OVER]),
                vec![0; 10],
                compress_to_vec(&longs(tiles)),
            ]
            .concat(),
        )
    }
}

fn tileset(flags: u32, tiles: u32, size: [u16; 2], pixels: &[u8]) -> Chunk {
    let packed = compress_to_vec(pixels);

    (
        0x2023,
        [
            longs(&[0, flags, tiles]),
            words(&size),
            vec![0; 16],
            text("tiles"),
            longs(&[packed.len() as u32]),
            packed,
        ]
        .concat(),
    )
}

fn palette(colours: &[[u8; 4]]) -> Chunk {
    let count = colours.len() as u32;
    let mut bytes = longs(&[count, 0, count - 1, 0, 0]);

    for colour in colours {
        bytes.extend(words(&[1]));
        bytes.extend(colour);
        bytes.extend(text("a colour"));
    }

    (0x2019, bytes)
}

fn old_palette(kind: u16, skipped: u8, colours: &[[u8; 3]]) -> Chunk {
    let mut bytes = words(&[1]);

    bytes.extend([skipped, colours.len() as u8]);
    bytes.extend(colours.as_flattened());

    (kind, bytes)
}

fn tags(tags: &[(&str, [u16; 2], u8, u16)]) -> Chunk {
    let mut bytes = words(&[tags.len() as u16]);

    bytes.extend([0; 8]);

    for (name, along, goes, times) in tags {
        bytes.extend(words(along));
        bytes.push(*goes);
        bytes.extend(words(&[*times]));
        bytes.extend([0; 10]);
        bytes.extend(text(name));
    }

    (0x2018, bytes)
}

type Key = (u32, [i32; 2], [u32; 2], Option<[i32; 2]>);

fn slice(name: &str, flags: u32, keys: &[Key]) -> Chunk {
    let mut bytes = longs(&[keys.len() as u32, flags, 0]);

    bytes.extend(text(name));

    for (frame, origin, size, pivot) in keys {
        bytes.extend(longs(&[*frame]));
        bytes.extend(origin.iter().flat_map(|at| at.to_le_bytes()));
        bytes.extend(longs(size));

        if flags & 1 != 0 {
            bytes.extend(longs(&[1, 1, 2, 2]));
        }

        if let Some(pivot) = pivot {
            bytes.extend(pivot.iter().flat_map(|at| at.to_le_bytes()));
        }
    }

    (0x2022, bytes)
}

pub fn with_a_slice(
    name: &str,
    size: [u16; 2],
    (origin, wide_and_high): ([i32; 2], [u32; 2]),
    pivot: [i32; 2],
) -> Vec<u8> {
    let texels = usize::from(size[0]) * usize::from(size[1]);

    drawing(
        size,
        vec![vec![
            plain_layer(),
            on(0).raw(size, &RED.repeat(texels)),
            slice(name, 2, &[(0, origin, wide_and_high, Some(pivot))]),
        ]],
    )
    .bytes()
}

fn drawing(size: [u16; 2], frames: Vec<Vec<Chunk>>) -> Drawing {
    Drawing {
        size,
        bits: 32,
        flags: ALL_FLAGS,
        clear: 0,
        pixel: [1, 1],
        frames: frames.into_iter().map(|chunks| (100, chunks)).collect(),
    }
}

impl Drawing {
    fn bytes(&self) -> Vec<u8> {
        let mut frames = Vec::new();

        for (milliseconds, chunks) in &self.frames {
            let chunks_told: Vec<u8> = chunks
                .iter()
                .flat_map(|(kind, bytes)| {
                    [
                        longs(&[bytes.len() as u32 + 6]),
                        words(&[*kind]),
                        bytes.clone(),
                    ]
                    .concat()
                })
                .collect();

            frames.extend(longs(&[chunks_told.len() as u32 + 16]));
            frames.extend(words(&[0xf1fa, chunks.len() as u16, *milliseconds, 0]));
            frames.extend(longs(&[chunks.len() as u32]));
            frames.extend(chunks_told);
        }

        let mut bytes = longs(&[frames.len() as u32 + 128]);

        bytes.extend(words(&[
            0xa5e0,
            self.frames.len() as u16,
            self.size[0],
            self.size[1],
            self.bits,
        ]));
        bytes.extend(longs(&[self.flags]));
        bytes.extend(words(&[70]));
        bytes.extend([0; 8]);
        bytes.extend([self.clear, 0, 0, 0]);
        bytes.extend(words(&[0]));
        bytes.extend(self.pixel);
        bytes.resize(128, 0);
        bytes.extend(frames);
        bytes
    }

    fn first(&self) -> Vec<[u8; 4]> {
        decoded(&self.bytes()).expect("a picture").pixels
    }

    fn refused(&self) -> Error {
        Film::read(&self.bytes()).expect_err("refused")
    }
}

fn amiss<T>(read: Result<T>) -> Amiss {
    match read {
        Err(Error::AmissInAseprite { why }) => why,
        Err(other) => panic!("{other}"),
        Ok(_) => panic!("read"),
    }
}

fn two_over_one_another(blend: u16, under: [u8; 4], over: [u8; 4], opacity: [u8; 2]) -> [u8; 4] {
    drawing(
        [1, 1],
        vec![vec![
            plain_layer(),
            layer_of(SHOWN, DRAWN, 0, blend, opacity[0]),
            on(0).raw([1, 1], &under),
            Cel {
                opacity: opacity[1],
                ..on(1)
            }
            .raw([1, 1], &over),
        ]],
    )
    .first()[0]
}

pub fn of_every_kind() -> Vec<Vec<u8>> {
    let pixels: Vec<u8> = (0..64).collect();
    let mixed = Drawing {
        flags: GROUPS_MIXED,
        ..drawing(
            [4, 4],
            vec![
                vec![
                    layer_of(SHOWN, GROUP, 0, 1, 200),
                    layer_of(SHOWN, DRAWN, 1, 9, 100),
                    layer_of(SHOWN, DRAWN, 0, 12, 255),
                    on(1).deflated([4, 4], &pixels),
                    on(2).raw([2, 2], &pixels[..16]),
                    tags(&[("walk", [0, 1], 2, 3), ("stand", [1, 1], 0, 0)]),
                    slice("feet", 2, &[(0, [1, 0], [2, 4], Some([1, 3]))]),
                    slice("hand", 3, &[(1, [0, 0], [2, 2], Some([0, 0]))]),
                    slice("box", 0, &[(0, [0, 0], [4, 4], None)]),
                ],
                vec![on(1).linked(0)],
                vec![on(2).linked(0)],
            ],
        )
    };
    let indexed = Drawing {
        bits: 8,
        ..drawing(
            [4, 4],
            vec![vec![
                old_palette(4, 1, &[[1, 2, 3], [4, 5, 6]]),
                palette(&[CLEAR, RED, GREEN]),
                plain_layer(),
                on(0).deflated([4, 4], &[1; 16]),
            ]],
        )
    };
    let grey = Drawing {
        bits: 16,
        ..drawing(
            [4, 4],
            vec![vec![plain_layer(), on(0).deflated([4, 4], &pixels[..32])]],
        )
    };
    let tiled = drawing(
        [4, 4],
        vec![vec![
            tileset(6, 2, [2, 2], &pixels[..32]),
            layer_of_tiles(0),
            on(0).tiles([2, 2], &[0, 1, 1 | ACROSS, 1 | OVER | DOWN]),
        ]],
    );

    [mixed, indexed, grey, tiled]
        .iter()
        .map(Drawing::bytes)
        .collect()
}

#[test]
fn a_picture_in_colours_is_read_with_its_alpha() {
    let pixels = [[1, 2, 3, 255], [4, 5, 6, 128]];

    for cel in [
        on(0).raw([2, 1], pixels.as_flattened()),
        on(0).deflated([2, 1], pixels.as_flattened()),
    ] {
        assert_eq!(
            drawing([2, 1], vec![vec![plain_layer(), cel]]).first(),
            pixels
        );
    }
}

#[test]
fn a_picture_in_greys_is_as_bright_in_every_colour() {
    let grey = Drawing {
        bits: 16,
        ..drawing(
            [2, 1],
            vec![vec![plain_layer(), on(0).raw([2, 1], &[90, 255, 10, 40])]],
        )
    };

    assert_eq!(grey.first(), [[90, 90, 90, 255], [10, 10, 10, 40]]);
}

#[test]
fn an_index_is_its_colour_and_the_clear_one_is_seen_only_in_a_background() {
    let indexed = |flags| {
        Drawing {
            bits: 8,
            clear: 1,
            ..drawing(
                [4, 1],
                vec![vec![
                    palette(&[RED, GREEN, [9, 8, 7, 60]]),
                    layer_of(flags, DRAWN, 0, NORMAL, 255),
                    on(0).raw([4, 1], &[0, 1, 2, 200]),
                ]],
            )
        }
        .first()
    };

    assert_eq!(indexed(SHOWN), [RED, CLEAR, [9, 8, 7, 60], CLEAR]);
    assert_eq!(indexed(BACKGROUND), [RED, GREEN, [9, 8, 7, 60], CLEAR]);
}

#[test]
fn an_old_palette_is_read_where_there_is_no_new_one() {
    let indexed = |palettes: Vec<Chunk>| {
        let chunks = palettes
            .into_iter()
            .chain([plain_layer(), on(0).raw([2, 1], &[1, 2])])
            .collect();

        Drawing {
            bits: 8,
            ..drawing([2, 1], vec![chunks])
        }
        .first()
    };
    let whole = old_palette(4, 1, &[[10, 20, 30], [40, 50, 60]]);
    let in_six_bits = old_palette(0x11, 1, &[[63, 0, 32], [1, 2, 3]]);

    assert_eq!(
        indexed(vec![whole.clone()]),
        [[10, 20, 30, 255], [40, 50, 60, 255]]
    );
    assert_eq!(
        indexed(vec![in_six_bits]),
        [[255, 0, 130, 255], [4, 8, 12, 255]]
    );
    assert_eq!(
        indexed(vec![palette(&[CLEAR, RED, BLUE]), whole]),
        [RED, BLUE]
    );
}

#[test]
fn a_cel_past_the_edges_is_cut_by_them() {
    let shown = |at| {
        drawing(
            [2, 2],
            vec![vec![
                plain_layer(),
                Cel { at, ..on(0) }.raw([2, 2], [RED, GREEN, BLUE, RED].as_flattened()),
            ]],
        )
        .first()
    };

    assert_eq!(shown([-1, -1]), [RED, CLEAR, CLEAR, CLEAR]);
    assert_eq!(shown([1, 0]), [CLEAR, RED, CLEAR, BLUE]);
    assert_eq!(shown([i16::MIN, i16::MAX]), [CLEAR; 4]);
}

#[test]
fn a_linked_cel_shows_the_pixels_of_another_frame_where_it_lies_itself() {
    let film = drawing(
        [2, 1],
        vec![
            vec![plain_layer(), on(0).raw([1, 1], &RED)],
            vec![
                Cel {
                    at: [1, 0],
                    ..on(0)
                }
                .linked(0),
            ],
        ],
    )
    .bytes();
    let laid = laid_in(&film, [1, 2]).expect("laid");

    assert_eq!(laid.pixels, [RED, CLEAR, CLEAR, RED]);
}

#[test]
fn a_link_to_what_is_not_there_is_refused() {
    let film = |to| drawing([1, 1], vec![vec![plain_layer()], vec![on(0).linked(to)]]).bytes();

    for to in [0, 1, 900] {
        assert_eq!(
            amiss(Film::read(&film(to))),
            Amiss::LinksToNothing {
                frame: 1,
                layer: 0,
                to: usize::from(to)
            }
        );
    }
}

#[test]
fn tiles_are_laid_turned_as_their_bits_say() {
    let numbered = |numbers: [u8; 4]| numbers.map(|number| [number, 0, 0, 255]);
    let tile = [[0; 4]; 4]
        .into_iter()
        .chain(numbered([1, 2, 3, 4]))
        .collect::<Vec<_>>();
    let shown = |tile_laid| {
        drawing(
            [2, 2],
            vec![vec![
                tileset(6, 2, [2, 2], tile.as_flattened()),
                layer_of_tiles(0),
                on(0).tiles([1, 1], &[tile_laid]),
            ]],
        )
        .first()
    };

    assert_eq!(shown(0), [CLEAR; 4]);
    assert_eq!(shown(7), [CLEAR; 4]);
    assert_eq!(shown(1), numbered([1, 2, 3, 4]));
    assert_eq!(shown(1 | ACROSS), numbered([2, 1, 4, 3]));
    assert_eq!(shown(1 | DOWN), numbered([3, 4, 1, 2]));
    assert_eq!(shown(1 | OVER), numbered([1, 3, 2, 4]));
}

#[test]
fn tiles_kept_in_another_file_are_refused() {
    let elsewhere = [
        longs(&[0, 1, 2]),
        words(&[2, 2]),
        vec![0; 16],
        text("tiles"),
        longs(&[1, 1]),
    ]
    .concat();
    let refused = drawing(
        [2, 2],
        vec![vec![
            (0x2023, elsewhere),
            layer_of_tiles(0),
            on(0).tiles([1, 1], &[1]),
        ]],
    )
    .refused();

    assert!(matches!(
        refused,
        Error::Unsupported(Unsupported::AsepriteTilesElsewhere { tileset: 0 })
    ));
}

#[test]
fn a_layer_is_laid_over_another_by_both_opacities() {
    let [under, over] = [[200, 200, 200, 255], [100, 100, 100, 255]];

    let shown = |opacity| two_over_one_another(NORMAL, under, over, opacity);

    assert_eq!(shown([255, 255]), over);
    assert_eq!(shown([128, 255]), [150, 150, 150, 255]);
    assert_eq!(shown([255, 128]), [150, 150, 150, 255]);
    assert_eq!(shown([0, 255]), under);
}

#[test]
fn a_file_that_says_its_layers_have_no_opacity_is_believed() {
    let shown = Drawing {
        flags: 0,
        ..drawing(
            [1, 1],
            vec![vec![
                layer_of(SHOWN, DRAWN, 0, NORMAL, 3),
                on(0).raw([1, 1], &RED),
            ]],
        )
    }
    .first();

    assert_eq!(shown, [RED]);
}

#[test]
fn every_blend_is_what_was_worked_out_by_hand() {
    let grey = |part| [part, part, part, 255];

    for (mode, under, over, shown) in [
        (1, 200, 100, 78),
        (2, 200, 100, 222),
        (3, 200, 100, 188),
        (4, 200, 100, 100),
        (5, 200, 100, 200),
        (6, 200, 100, 255),
        (6, 50, 100, 82),
        (7, 200, 100, 115),
        (7, 50, 100, 0),
        (8, 200, 100, 157),
        (9, 200, 100, 191),
        (10, 100, 200, 100),
        (11, 200, 100, 144),
        (16, 200, 100, 255),
        (17, 200, 100, 100),
        (17, 100, 200, 0),
        (18, 100, 200, 128),
    ] {
        assert_eq!(
            two_over_one_another(mode, grey(under), grey(over), [255, 255]),
            grey(shown),
            "{mode}: {over} over {under}"
        );
    }

    for mode in 12..=14 {
        assert_eq!(
            two_over_one_another(mode, RED, grey(128), [255, 255]),
            grey(76),
            "{mode}"
        );
    }

    assert_eq!(
        two_over_one_another(15, grey(200), RED, [255, 255]),
        grey(76)
    );
}

#[test]
fn a_blend_over_nothing_lays_the_colour_as_it_is() {
    for mode in 0..=18 {
        assert_eq!(
            two_over_one_another(mode, CLEAR, [10, 20, 30, 255], [255, 255]),
            [10, 20, 30, 255],
            "{mode}"
        );
    }
}

#[test]
fn a_blend_nobody_knows_is_refused_where_it_is_seen_and_not_where_it_is_hidden() {
    let with = |flags| {
        drawing(
            [1, 1],
            vec![vec![
                layer_of(flags, DRAWN, 0, 40, 255),
                on(0).raw([1, 1], &RED),
            ]],
        )
    };

    assert!(matches!(
        with(SHOWN).refused(),
        Error::Unsupported(Unsupported::AsepriteBlend { mode: 40 })
    ));
    assert_eq!(with(0).first(), [CLEAR]);
    assert!(Blend::of(18).is_some());
    assert!(Blend::of(19).is_none());
}

#[test]
fn a_layer_that_is_hidden_or_for_reference_or_in_a_hidden_group_is_not_drawn() {
    let shown = |layers: Vec<Chunk>| {
        let on_the_last = on(layers.len() as u16 - 1).raw([1, 1], &RED);

        drawing(
            [1, 1],
            vec![layers.into_iter().chain([on_the_last]).collect()],
        )
        .first()[0]
    };
    let group = |flags, deep| layer_of(flags, GROUP, deep, NORMAL, 255);
    let within = |deep| layer_of(SHOWN, DRAWN, deep, NORMAL, 255);

    assert_eq!(shown(vec![within(0)]), RED);
    assert_eq!(shown(vec![layer_of(0, DRAWN, 0, NORMAL, 255)]), CLEAR);
    assert_eq!(
        shown(vec![layer_of(REFERENCE, DRAWN, 0, NORMAL, 255)]),
        CLEAR
    );
    assert_eq!(shown(vec![group(0, 0), within(1)]), CLEAR);
    assert_eq!(shown(vec![group(0, 0), group(SHOWN, 1), within(2)]), CLEAR);
    assert_eq!(shown(vec![group(0, 0), within(0)]), RED);
}

#[test]
fn a_group_is_mixed_as_one_only_where_the_file_says_so() {
    let grouped = |flags| {
        Drawing {
            flags,
            ..drawing(
                [1, 1],
                vec![vec![
                    plain_layer(),
                    layer_of(SHOWN, GROUP, 0, NORMAL, 128),
                    layer_of(SHOWN, DRAWN, 1, NORMAL, 255),
                    on(0).raw([1, 1], &[200, 200, 200, 255]),
                    on(2).raw([1, 1], &[100, 100, 100, 255]),
                ]],
            )
        }
        .first()[0]
    };

    assert_eq!(grouped(GROUPS_MIXED), [150, 150, 150, 255]);
    assert_eq!(grouped(ALL_FLAGS), [100, 100, 100, 255]);
}

#[test]
fn a_cel_lifted_past_a_layer_is_drawn_over_it() {
    let shown = |lifted| {
        drawing(
            [1, 1],
            vec![vec![
                plain_layer(),
                plain_layer(),
                Cel { lifted, ..on(0) }.raw([1, 1], &RED),
                on(1).raw([1, 1], &GREEN),
            ]],
        )
        .first()[0]
    };

    assert_eq!(shown(0), GREEN);
    assert_eq!(shown(1), RED);
    assert_eq!(shown(2), RED);
}

fn of_three_frames(chunk: Chunk) -> Drawing {
    drawing([10, 20], vec![vec![plain_layer(), chunk], vec![], vec![]])
}

#[test]
fn a_pivot_of_a_slice_holds_from_its_key_until_the_next_up_from_the_bottom() {
    let keys = [
        (2, [0, 0], [10, 20], Some([5, 20])),
        (1, [2, 4], [6, 6], Some([3, 6])),
    ];

    let film = Film::read(&of_three_frames(slice("feet", 3, &keys)).bytes()).expect("a film");

    assert_eq!(film.slices.pivot("feet", 0), None);
    assert_eq!(film.slices.pivot("feet", 1), Some([0.5, 0.5]));
    assert_eq!(film.slices.pivot("feet", 2), Some([0.5, 0.0]));
    assert_eq!(film.slices.pivot("tail", 2), None);
}

#[test]
fn a_slice_with_no_pivot_or_hidden_from_a_frame_gives_none() {
    let plain = [(0, [0, 0], [10, 20], None)];
    let hidden = [
        (0, [0, 0], [10, 20], Some([0, 0])),
        (1, [0, 0], [0, 0], Some([0, 0])),
    ];

    let unmarked = Film::read(&of_three_frames(slice("box", 1, &plain)).bytes()).expect("a film");
    let gone = Film::read(&of_three_frames(slice("feet", 2, &hidden)).bytes()).expect("a film");

    assert_eq!(unmarked.slices.pivot("box", 0), None);
    assert_eq!(gone.slices.pivot("feet", 0), Some([0.0, 1.0]));
    assert_eq!(gone.slices.pivot("feet", 1), None);
}

#[test]
fn a_pivot_may_lie_outside_the_frame_but_not_without_end() {
    let keys = [(0, [0, 0], [10, 20], Some([i32::MAX, -20]))];

    let film = Film::read(&of_three_frames(slice("far", 2, &keys)).bytes()).expect("a film");

    assert_eq!(film.slices.pivot("far", 0), Some([16.0, 2.0]));
}

#[test]
fn a_slice_that_tells_of_more_keys_than_it_holds_or_than_are_read_is_refused() {
    let told = |count: u32| {
        let mut bytes = longs(&[count, 0, 0]);

        bytes.extend(text("feet"));

        of_three_frames((0x2022, bytes)).refused()
    };

    assert!(matches!(
        told(2),
        Error::AmissInAseprite {
            why: Amiss::CutShort
        }
    ));
    assert!(matches!(
        told(u32::MAX),
        Error::AmissInAseprite {
            why: Amiss::PastABound {
                what: Bound::SliceKeys,
                ..
            }
        }
    ));
}

#[test]
fn tags_are_told_with_their_way_and_their_times() {
    let film = Film::read(
        &drawing(
            [1, 1],
            vec![
                vec![
                    plain_layer(),
                    tags(&[
                        ("walk", [0, 2], 0, 0),
                        ("back", [1, 2], 1, 1),
                        ("sway", [0, 1], 2, 4),
                        ("nod", [2, 2], 3, 0),
                    ]),
                ],
                vec![],
                vec![],
            ],
        )
        .bytes(),
    )
    .expect("a film");

    let told: Vec<_> = film
        .tags
        .iter()
        .map(|tag| (tag.name.as_str(), [tag.from, tag.to], tag.goes, tag.times))
        .collect();

    assert_eq!(
        told,
        [
            ("walk", [0, 2], Goes::Forward, None),
            ("back", [1, 2], Goes::Backward, Some(1)),
            ("sway", [0, 1], Goes::ToAndFro, Some(4)),
            ("nod", [2, 2], Goes::FroAndTo, None),
        ]
    );
}

#[test]
fn a_tag_of_frames_that_are_not_there_is_refused() {
    for along in [[0, 1], [1, 0]] {
        let refused = drawing(
            [1, 1],
            vec![vec![plain_layer(), tags(&[("walk", along, 0, 0)])]],
        )
        .refused();

        assert!(matches!(
            refused,
            Error::AmissInAseprite {
                why: Amiss::TagsNoFrames { frames: 1, .. }
            }
        ));
    }
}

#[test]
fn a_frame_that_says_no_time_lasts_as_long_as_the_file_says() {
    let mut timed = drawing([1, 1], vec![vec![plain_layer()], vec![], vec![]]);

    timed.frames[0].0 = 40;
    timed.frames[1].0 = 0;
    timed.frames[2].0 = 900;

    assert_eq!(
        Film::read(&timed.bytes()).expect("a film").milliseconds,
        [40, 70, 900]
    );
}

#[test]
fn frames_are_laid_in_a_grid_along_its_rows() {
    let colours = [RED, GREEN, BLUE, [1, 1, 1, 255], [2, 2, 2, 255]];
    let frames = colours
        .iter()
        .enumerate()
        .map(|(at, colour)| {
            iter::repeat_n(plain_layer(), usize::from(at == 0))
                .chain([on(0).raw([1, 1], colour)])
                .collect()
        })
        .collect();
    let film = drawing([1, 1], frames).bytes();

    let read = Film::read(&film).expect("a film");
    let laid = laid_in(&film, read.grid).expect("laid");

    assert_eq!(read.grid, [2, 3]);
    assert_eq!(read.frames(), 5);
    assert_eq!([laid.width, laid.height], [2, 3]);
    assert_eq!(laid.pixels[..5], colours);
    assert_eq!(laid.pixels[5], CLEAR);
}

#[test]
fn as_a_picture_alone_a_film_is_its_first_frame() {
    let film = drawing(
        [1, 1],
        vec![
            vec![plain_layer(), on(0).raw([1, 1], &RED)],
            vec![on(0).raw([1, 1], &GREEN)],
        ],
    )
    .bytes();
    let Picture {
        width,
        height,
        pixels,
    } = decoded(&film).expect("a picture");

    assert_eq!([width, height], [1, 1]);
    assert_eq!(pixels, [RED]);
    assert_eq!(size_of_a_picture(&film).expect("a size"), [1, 1]);
}

#[test]
fn a_profile_other_than_srgb_is_told_of() {
    let with = |kind, flags| {
        let profile = [words(&[kind, flags]), vec![0; 12]].concat();

        misread_of(&drawing([1, 1], vec![vec![(0x2007, profile), plain_layer()]]).bytes())
    };

    assert_eq!(with(0, 0), None);
    assert_eq!(with(1, 0), None);
    assert_eq!(with(1, 1), Some(Misread::ProfileOfAseprite));
    assert_eq!(with(2, 0), Some(Misread::ProfileOfAseprite));
}

#[test]
fn what_is_drawn_with_pixels_that_are_not_square_is_refused() {
    let mut wide = drawing([1, 1], vec![vec![plain_layer()]]);

    wide.pixel = [2, 1];

    assert!(matches!(
        wide.refused(),
        Error::Unsupported(Unsupported::AsepritePixels { wide: 2, high: 1 })
    ));

    wide.pixel = [2, 2];

    assert!(Film::read(&wide.bytes()).is_ok());
}

#[test]
fn a_file_cut_short_anywhere_is_refused() {
    for whole in of_every_kind() {
        assert!(Film::read(&whole).is_ok());

        for length in 0..whole.len() {
            assert_eq!(amiss(Film::read(&whole[..length])), Amiss::CutShort);
        }
    }
}

#[test]
fn pixels_that_do_not_come_out_as_long_as_they_are_said_to_be_are_refused() {
    for held in [3, 5] {
        let damaged = drawing(
            [2, 2],
            vec![vec![
                plain_layer(),
                on(0).deflated([2, 2], &vec![9; held * 4]),
            ]],
        );

        assert_eq!(amiss(decoded(&damaged.bytes())), Amiss::DamagedPixels);
    }
}

#[test]
fn a_file_that_asks_for_too_much_is_refused_before_anything_is_made() {
    let frames = drawing([1, 1], vec![vec![]; MOST_FRAMES + 1]);
    let links = iter::repeat_n(vec![on(0).linked(0)], 200);
    let mixed = drawing(
        [1, 1],
        iter::once(vec![plain_layer(), on(0).deflated([4096, 4096], &[])])
            .chain(links)
            .collect(),
    );
    let laid = drawing([4096, 4096], vec![vec![plain_layer()]; 5]);
    let groups = (0..40)
        .map(|deep| layer_of(SHOWN, GROUP, deep, NORMAL, 255))
        .collect();

    for (file, bound) in [
        (frames, Bound::Frames),
        (mixed, Bound::PixelsMixed),
        (laid, Bound::PixelsLaid),
        (drawing([1, 1], vec![groups]), Bound::GroupsWithinOneAnother),
    ] {
        assert!(matches!(
            amiss(Film::read(&file.bytes())),
            Amiss::PastABound { what, .. } if what == bound
        ));
    }
}
