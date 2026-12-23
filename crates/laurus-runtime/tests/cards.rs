use std::{fs, time::Duration};

use laurus_runtime::{Game, Lighting, Stage, captured};
use laurus_scene::Id;

use crate::{
    gpu_is_skipped,
    sprites::{capture_of, channels_over, sized_picture_into},
    staging::{Scratch, gpu, shown},
};

const CARDS: &str = r#"
laurus = "scene"
version = 1

[flat]
high = 4.0

[sky]
sun_height = 60.0
sun_bearing = 180.0

[entities.wall]
place.at = [0.0, 0.0, -0.5]
shape = { wide = 6.0, high = 5.0, colour = [0.02, 0.02, 0.02] }

[entities.arrow]
place = { at = [-1.3, 0.0, 0.0], roll = 10.0 }
shape = { form = "polygon", points = "-1 -1, 1 -1, 1 1, 0 0.2, -1 1", colour = [0.9, 0.2, 0.05] }
solid = { shape = "mesh", size = [1.0, 1.0, 0.1] }
BREAKS

[entities.ring]
place.at = [1.3, 0.0, 0.0]
sprite = {
    picture = "rings.png",
    columns = 2,
    frame = 1,
    high = 2.0,
    pivot_up = 0.25,
    flips_across = true
}
solid = { size = [2.0, 2.0, 0.1] }
BREAKS

[entities.looking]
name = "looking"
place = {}
view = {}
"#;

const BREAKS: &str = r#"
breaks = {
    struck_over = 10.0,
    pieces = 30,
    reaches = 0.01,
    holds_below = 0.8,
    goes_after = 0.1
}
script.file = "strikes.rhai"
"#;

const STRIKES: &str = r#"
fn begins() {
    let off = if me.place.roll > 0.0 { vec(-0.76, 1.01, 0.0) } else { vec(-0.95, 0.9, 0.0) };

    strike(me, me.place.at + off, vec(0.0, -11.0, 0.0));
}
"#;

const PIECES: usize = 30;
const FRAME: u32 = 64;
const BLOCKS: [u32; 2] = [16, 12];
const METRES_A_BLOCK: f64 = 1.0 / 3.0;
const MOST_A_BLOCK_STRAYS: f64 = 6.0;
const BLOCKS_THAT_MAY_CHANGE: usize = 24;

fn of_the_ring(across: u32, down: u32) -> [u8; 4] {
    if across < FRAME {
        return [0, 0, 0, 0];
    }

    let half = f64::from(FRAME) / 2.0;
    let [right, down] = [across - FRAME, down].map(|along| f64::from(along) + 0.5 - half);

    let away = right.hypot(down) / half;

    if !(0.5..1.0).contains(&away) {
        return [0, 0, 0, 0];
    }

    match (right > 0.0, down > 0.0) {
        (true, true) => [220, 30, 30, 255],
        (true, false) => [30, 220, 30, 255],
        (false, true) => [30, 30, 220, 255],
        (false, false) => [220, 220, 30, 255],
    }
}

fn seen_in_blocks(pixels: &[u8]) -> Vec<[f64; 3]> {
    let [across, high] = BLOCKS;

    (0..across * high)
        .map(|block| {
            let [column, row] = [block % across, block / across];
            let left = (f64::from(column) - f64::from(across) / 2.0) * METRES_A_BLOCK;
            let low = (f64::from(row) - f64::from(high) / 2.0) * METRES_A_BLOCK;

            channels_over(
                pixels,
                [left, left + METRES_A_BLOCK],
                [low, low + METRES_A_BLOCK],
            )
        })
        .collect()
}

#[test]
fn what_is_flat_looks_in_pieces_that_still_stand_as_it_did_whole_under_either_lighting() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    sized_picture_into(&scratch.path("rings.png"), [FRAME * 2, FRAME], of_the_ring);
    fs::write(scratch.path("strikes.rhai"), STRIKES).expect("a script");

    let looks = |breaks: &str| {
        fs::write(scratch.path("scene.toml"), CARDS.replace("BREAKS", breaks)).expect("a scene");

        let mut stage = Stage::open(
            &gpu,
            &scratch.path("scene.toml"),
            &scratch.folders(),
            Game::default(),
        )
        .expect("a scene");

        stage.play_for(Duration::from_secs(2));

        let reaches = ["arrow", "ring"].map(|whole| -> Vec<f32> {
            (0..PIECES)
                .filter_map(|number| {
                    let piece = Id::new(&format!("{whole}-piece-{number}")).expect("an id");
                    let [least, most] = stage.reach_of(&piece)?.within;

                    Some(least.distance(most))
                })
                .collect()
        });
        let seen = [Lighting::Traced, Lighting::Rasterized].map(|lighting| {
            stage.lit_by(Some(lighting));

            captured(&gpu, &mut stage, &capture_of(&into)).expect("a capture");

            seen_in_blocks(&shown(&into).1)
        });

        (reaches, seen)
    };

    let (nothing, whole) = looks("");
    let (reaches, broken) = looks(BREAKS);

    assert!(nothing.iter().all(Vec::is_empty));

    for metres in reaches {
        assert!(
            metres.len() > PIECES / 2 && metres.len() < PIECES,
            "{metres:?}"
        );
        assert!(metres.iter().all(|metres| (0.05..1.5).contains(metres)));
    }

    for (whole, broken) in whole.iter().zip(&broken) {
        let strayed: Vec<(usize, f64)> = whole
            .iter()
            .zip(broken)
            .map(|(one, other)| {
                (0..3)
                    .map(|channel| (one[channel] - other[channel]).abs())
                    .fold(0.0, f64::max)
            })
            .enumerate()
            .filter(|(_, strayed)| *strayed > MOST_A_BLOCK_STRAYS)
            .collect();

        assert!(!strayed.is_empty(), "something came loose");
        assert!(strayed.len() < BLOCKS_THAT_MAY_CHANGE, "{strayed:?}");
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
