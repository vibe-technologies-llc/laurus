use std::iter;

use glam::{DVec3, Vec3};
use laurus_core::{Besides, Coding};
use laurus_platform::Size;
use laurus_render::{
    Cut, Effort, Finish, Fog, Lamp, Loader, Material, Texels, TextureId, Textured, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{Dressing, Lit, NIGHT, NO_STOPS, Square, dressed, held, loaded, matt},
};

const SHOWN: Size = Size {
    width: 128,
    height: 96,
};
const FRAMES_WALKED: usize = 48;
const FRAMES_OF_THE_TRUTH: usize = 512;
const FRAMES_STARED_AT: usize = 600;
const METRES_WALKED_A_FRAME: f64 = 0.01;
const HALF_OF_A_STROKE: f32 = 0.045;
const STROKES_TO_A_SIDE: i32 = 12;
const FAR_APART_BEHIND_A_PANE: [(f64, f32); 2] = [(0.0, 0.02), (METRES_WALKED_A_FRAME, 0.03)];
const FAR_APART_ON_A_PANE: [(f64, f32); 2] = [(0.0, 0.1), (METRES_WALKED_A_FRAME, 0.12)];
const FAR_APART_IN_A_WEAVE: [(f64, f32); 2] = [(0.0, 0.15), (METRES_WALKED_A_FRAME, 0.45)];
const LIGHT_A_WEAVE_MAY_LACK: f32 = 0.05;
const FIELD: f32 = 0.5;
const COLUMNS_LEFT_OUT: usize = 8;
const THREADS: usize = 64;
const LEAST_COLOUR_KEPT: f32 = 0.5;
const WIDE: Size = Size {
    width: 384,
    height: 288,
};
const LAMPS_ALONG_A_HALL: u32 = 8;
const PIXELS_OF_A_BLOTCH: usize = 12;
const MOST_OF_A_BLOTCH: f32 = 0.003;

fn bare(material: Material) -> Material {
    Material {
        finish: Finish::MetalAndRoughness {
            metalness: 0.0,
            roughness: 0.0,
            texture: None,
        },
        transmission: 1.0,
        ..material
    }
}

fn upright(centre: Vec3, half: [f32; 2], material: Material) -> Square {
    Square {
        centre,
        right: Vec3::X * half[0],
        up: Vec3::Y * half[1],
        material,
    }
}

fn wall(ahead: f32, reflects: f32) -> Square {
    upright(Vec3::NEG_Z * ahead, [4.0, 4.0], matt(reflects, 0.0))
}

fn pane() -> Square {
    upright(Vec3::NEG_Z * 3.0, [4.0, 4.0], bare(matt(1.0, 0.0)))
}

fn writing(ahead: f32, material: &Material) -> impl Iterator<Item = Square> {
    (-STROKES_TO_A_SIDE..=STROKES_TO_A_SIDE).map(move |stroke| {
        upright(
            Vec3::new(stroke as f32 * HALF_OF_A_STROKE * 4.0, 0.0, -ahead),
            [HALF_OF_A_STROKE, 2.0],
            *material,
        )
    })
}

fn walked(pace: f64, frames: usize) -> impl Iterator<Item = View> {
    (0..frames).map(move |frame| View {
        vertical_field: FIELD,
        ..held(
            DVec3::X * (pace * (frame as f64 - frames as f64)),
            Vec3::NEG_Z,
            Vec3::Y,
            NO_STOPS,
        )
    })
}

fn columns(light: &[[f32; 4]]) -> Vec<f32> {
    let width = SHOWN.width as usize;
    let middle = SHOWN.height as usize / 4..SHOWN.height as usize * 3 / 4;
    let rows = middle.len() as f32;

    (COLUMNS_LEFT_OUT..width - COLUMNS_LEFT_OUT)
        .map(|column| {
            middle
                .clone()
                .map(|row| light[row * width + column][..3].iter().sum::<f32>())
                .sum::<f32>()
                / rows
        })
        .collect()
}

fn as_shares_of_their_mean(columns: &[f32]) -> Vec<f32> {
    let mean = columns.iter().sum::<f32>() / columns.len() as f32;

    columns.iter().map(|column| column / mean).collect()
}

fn drawn_apart(one: &[f32], other: &[f32]) -> f32 {
    let [one, other] = [one, other].map(as_shares_of_their_mean);

    one.iter()
        .zip(&other)
        .map(|(one, other)| (one - other).abs())
        .sum::<f32>()
        / one.len() as f32
}

fn seen(squares: &[Square], lamps: &[Lamp], pace: f64) -> Vec<f32> {
    let mut lit = Lit::of(squares).seen_at(SHOWN);

    let light = lit.filmed(lamps, NIGHT, Effort::LIVE, walked(pace, FRAMES_WALKED));

    lit.heard_nothing();

    columns(&light)
}

fn lamp(at: DVec3) -> Lamp {
    Lamp {
        at,
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(400.0),
        radius: 0.05,
        cone: None,
        pattern: None,
    }
}

#[test]
fn writing_behind_a_pane_is_as_sharp_as_without_the_pane_still_and_walked() {
    if gpu_is_skipped() {
        return;
    }

    let lamps = [lamp(DVec3::new(0.0, 3.0, -3.2))];
    let board = || {
        writing(3.98, &matt(0.8, 0.0))
            .chain([wall(4.0, 0.1)])
            .collect::<Vec<_>>()
    };

    for (pace, most) in FAR_APART_BEHIND_A_PANE {
        let alone = seen(&board(), &lamps, pace);
        let behind = seen(
            &board().into_iter().chain([pane()]).collect::<Vec<_>>(),
            &lamps,
            pace,
        );

        let apart = drawn_apart(&behind, &alone);

        assert!(apart < most, "{apart} walking {pace} metres a frame");
    }
}

#[test]
fn writing_on_a_pane_is_as_sharp_as_the_same_writing_on_nothing_still_and_walked() {
    if gpu_is_skipped() {
        return;
    }

    let mut paint = matt(0.8, 0.0);

    paint.colour.factor[3] = 0.6;
    paint.cut = Cut::ByChance;

    let lamps = [lamp(DVec3::new(0.0, 3.0, -1.5))];
    let painted = || {
        writing(2.99, &paint)
            .chain([wall(6.0, 0.1), pane()])
            .collect::<Vec<_>>()
    };

    for (pace, most) in FAR_APART_ON_A_PANE {
        let mut lit = Lit::of(&painted()).seen_at(SHOWN);
        let end = walked(pace, FRAMES_WALKED).last().expect("a last view");

        let truth = columns(&lit.shot(&lamps, NIGHT, end, FRAMES_OF_THE_TRUTH as u32));
        let found = seen(&painted(), &lamps, pace);

        let apart = drawn_apart(&found, &truth);

        assert!(apart < most, "{apart} walking {pace} metres a frame");
    }
}

#[test]
fn a_painted_pane_stared_at_is_as_bright_as_the_truth() {
    if gpu_is_skipped() {
        return;
    }

    let mut paint = matt(0.8, 0.0);

    paint.colour.factor[3] = 0.6;
    paint.cut = Cut::ByChance;

    let lamps = [lamp(DVec3::new(0.0, 3.0, -1.5))];
    let squares: Vec<Square> = writing(2.99, &paint)
        .chain([wall(6.0, 0.4), pane()])
        .collect();
    let end = walked(0.0, 1).last().expect("a view");

    let mut lit = Lit::of(&squares).seen_at(SHOWN);

    let truth = columns(&lit.shot(&lamps, NIGHT, end, FRAMES_OF_THE_TRUTH as u32));
    let found = columns(&lit.filmed(&lamps, NIGHT, Effort::LIVE, walked(0.0, FRAMES_STARED_AT)));

    let [bright, wanted] = [&found, &truth].map(|light| light.iter().sum::<f32>());
    let apart = drawn_apart(&found, &truth);

    assert!(
        (bright / wanted - 1.0).abs() < 0.04,
        "{bright} against {wanted}"
    );
    assert!(apart < 0.04, "{apart}");

    lit.heard_nothing();
}

fn weave(loader: &mut Loader) -> TextureId {
    let levels: Vec<Vec<u8>> = (0..=THREADS.ilog2())
        .map(|level| {
            let across = THREADS >> level;

            (0..across * across)
                .flat_map(|texel| {
                    let is_risen = across > 1 && texel % across < across / 2;
                    let leans = if across == 1 {
                        128
                    } else if is_risen {
                        200
                    } else {
                        56
                    };

                    [leans, 128, 230, 255]
                })
                .collect()
        })
        .collect();

    loader
        .texture(&Texels {
            coding: Coding::FourBytes,
            size: Size {
                width: THREADS as u32,
                height: THREADS as u32,
            },
            levels: &levels,
        })
        .expect("a texture")
}

fn glow(aside: f32, nits: Vec3) -> Square {
    let mut material = matt(0.0, 0.0);

    material.nits.factor = nits;

    Square {
        centre: Vec3::new(aside, 0.0, -2.5),
        right: Vec3::Z,
        up: Vec3::Y,
        material,
    }
}

fn woven(glows: &[Square]) -> Lit {
    Lit::with(|loader| {
        let texture = weave(loader);
        let mut material = matt(0.6, 0.0);

        material.relief = Textured {
            factor: 1.0,
            texture: Some(texture),
        };

        let cloth = upright(Vec3::NEG_Z * 4.0, [4.0, 4.0], material);
        let dressing = Dressing {
            laid: |across| across.map(|part| part * 60.0),
            besides: Besides::NOTHING,
        };

        let hung = dressed(loader, &cloth, &dressing).expect("a cloth");

        iter::once((hung, cloth.centre))
            .chain(glows.iter().map(|glow| (loaded(loader, glow), glow.centre)))
            .collect()
    })
    .seen_at(SHOWN)
}

#[test]
fn a_weave_lit_from_aside_keeps_its_threads_still_and_walked() {
    if gpu_is_skipped() {
        return;
    }

    let lit_by = [glow(5.0, Vec3::splat(20.0))];

    for (pace, most) in FAR_APART_IN_A_WEAVE {
        let end = walked(pace, FRAMES_WALKED).last().expect("a last view");
        let truth = columns(&woven(&lit_by).shot(&[], NIGHT, end, FRAMES_OF_THE_TRUTH as u32));

        let mut lit = woven(&lit_by);

        let found = columns(&lit.filmed(&[], NIGHT, Effort::LIVE, walked(pace, FRAMES_WALKED)));
        let apart = drawn_apart(&found, &truth);

        assert!(apart < most, "{apart} walking {pace} metres a frame");

        lit.heard_nothing();
    }
}

#[test]
fn a_weave_lit_from_both_sides_is_as_bright_as_the_truth_still_and_walked() {
    if gpu_is_skipped() {
        return;
    }

    let lit_by = [5.0, -5.0].map(|aside| glow(aside, Vec3::splat(20.0)));

    for pace in [0.0, METRES_WALKED_A_FRAME] {
        let end = walked(pace, 1).last().expect("a last view");
        let mut lit = woven(&lit_by);

        let truth = lit.shot(&[], NIGHT, end, FRAMES_OF_THE_TRUTH as u32);
        let found = lit.filmed(&[], NIGHT, Effort::LIVE, walked(pace, FRAMES_WALKED));

        let [bright, wanted] =
            [&found, &truth].map(|light| light.iter().map(|pixel| pixel[1]).sum::<f32>());

        assert!(
            (bright / wanted - 1.0).abs() < LIGHT_A_WEAVE_MAY_LACK,
            "{bright} against {wanted} walking {pace} metres a frame"
        );

        lit.heard_nothing();
    }
}

fn shares_of_red(light: &[[f32; 4]]) -> Vec<f32> {
    let [red, blue] = [0, 2].map(|part| {
        let of_one: Vec<_> = light
            .iter()
            .map(|pixel| [pixel[part], 0.0, 0.0, 1.0])
            .collect();

        columns(&of_one)
    });

    red.iter()
        .zip(&blue)
        .map(|(red, blue)| red / (red + blue))
        .collect()
}

#[test]
fn threads_between_a_red_glow_and_a_blue_one_keep_a_colour_on_either_side() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = woven(&[
        glow(5.0, Vec3::new(20.0, 2.0, 2.0)),
        glow(-5.0, Vec3::new(2.0, 2.0, 20.0)),
    ]);
    let end = walked(0.0, 1).last().expect("a view");

    let truth = shares_of_red(&lit.shot(&[], NIGHT, end, FRAMES_OF_THE_TRUTH as u32));
    let found = shares_of_red(&lit.filmed(&[], NIGHT, Effort::LIVE, walked(0.0, FRAMES_WALKED)));

    let spread = |shares: &[f32]| {
        let mean = shares.iter().sum::<f32>() / shares.len() as f32;

        shares.iter().map(|share| (share - mean).abs()).sum::<f32>()
    };
    let kept = spread(&found) / spread(&truth);

    assert!(kept > LEAST_COLOUR_KEPT, "{kept} of the colour");

    lit.heard_nothing();
}

fn blocks(light: &[[f32; 4]], size: Size) -> Vec<f32> {
    let [across, down] = [size.width as usize, size.height as usize];

    (0..down)
        .step_by(PIXELS_OF_A_BLOTCH)
        .flat_map(|top| {
            (0..across)
                .step_by(PIXELS_OF_A_BLOTCH)
                .map(move |left| (left, top))
        })
        .map(|(left, top)| {
            (0..PIXELS_OF_A_BLOTCH * PIXELS_OF_A_BLOTCH)
                .map(|at| {
                    let row = top + at / PIXELS_OF_A_BLOTCH;

                    light[row * across + left + at % PIXELS_OF_A_BLOTCH][..3]
                        .iter()
                        .sum::<f32>()
                })
                .sum()
        })
        .collect()
}

fn apart_from_those_beside(blocks: &[f32], across: usize) -> f32 {
    let mean = blocks.iter().sum::<f32>() / blocks.len() as f32;
    let inner: Vec<f32> = (across..blocks.len() - across)
        .filter(|at| (1..across - 1).contains(&(at % across)))
        .map(|at| {
            let beside = [at - across, at - 1, at + 1, at + across];

            (blocks[at] - beside.map(|at| blocks[at]).iter().sum::<f32>() / 4.0).abs()
        })
        .collect();

    inner.iter().sum::<f32>() / inner.len() as f32 / mean
}

#[test]
fn fog_lit_by_lamps_out_of_sight_hangs_without_blotches() {
    if gpu_is_skipped() {
        return;
    }

    let ceiling = Square {
        centre: Vec3::new(0.0, 1.5, 0.0),
        right: Vec3::X * 20.0,
        up: Vec3::Z * 20.0,
        material: matt(0.0, 0.0),
    };
    let mut lit = Lit::of(&[wall(8.0, 0.0), ceiling]).seen_at(WIDE);

    lit.fog = Some(Fog {
        lost_a_metre: 0.05,
        reflects: Vec3::ONE,
        forward: 0.6,
        level: 0.0,
        thins_over: f32::INFINITY,
    });

    let lamps: Vec<Lamp> = (0..LAMPS_ALONG_A_HALL)
        .map(|place| {
            let height = if place % 2 == 0 { 2.0 } else { 3.0 };

            lamp(DVec3::new(1.2, height - 1.0, f64::from(place)))
        })
        .collect();

    let found = blocks(
        &lit.filmed(&lamps, NIGHT, Effort::LIVE, walked(0.0, FRAMES_WALKED)),
        WIDE,
    );

    let apart = apart_from_those_beside(&found, WIDE.width as usize / PIXELS_OF_A_BLOTCH);

    assert!(apart < MOST_OF_A_BLOTCH, "{apart}");

    lit.heard_nothing();
}
