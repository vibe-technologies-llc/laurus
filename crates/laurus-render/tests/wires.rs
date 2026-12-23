use std::iter::repeat_n;

use glam::{DVec3, Quat, Vec3};
use laurus_platform::Size;
use laurus_render::{Effort, View};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, Square, held, matt},
};

const SHOWN: Size = Size {
    width: 128,
    height: 96,
};
const FIELD: f32 = 0.5;
const AHEAD: f32 = 4.0;
const HALF_OF_A_WIRE: f32 = 0.0075;
const HALF_OF_A_BULB: f32 = 0.05;
const NITS_OF_A_BULB: f32 = 20.0;
const FRAMES_WALKED: usize = 48;
const BENEATH_THE_WIRE: f32 = 0.12;
const LOOKS_AT_A_WIRE: usize = 8;
const COLUMNS_LEFT_OUT: usize = 8;
const SLOPE: f32 = 0.12;
const HEIGHT_OF_THE_WIRE: f32 = 0.1;
const PACES: [f64; 2] = [0.0, 0.01];
const LIGHT_IT_MAY_LACK: f32 = 0.25;
const MOST_OF_A_WIRE_DARK: f32 = 0.05;
const HALF_OF_A_BAND: f32 = 0.025;
const NITS_OF_A_BAND: f32 = 0.5;
const NITS_BETWEEN_BANDS: f32 = 200.0;
const PACES_PAST_BANDS: [f64; 2] = [0.01, 0.025];
const LOOKS_AT_BANDS: usize = 4;
const MOST_OF_A_BAND_DARK: f32 = 0.2;
const FRAMES_OF_THE_TRUTH: usize = 512;

fn wire_beside_bulbs() -> Vec<Square> {
    let sloped = Quat::from_rotation_z(SLOPE);
    let faces = [1.0, -1.0].map(|side| {
        let out = Vec3::new(0.0, side, 1.0).normalize();
        let along = sloped * Vec3::X;

        Square {
            centre: Vec3::new(0.0, HEIGHT_OF_THE_WIRE, -AHEAD) + sloped * out * HALF_OF_A_WIRE,
            right: along * 1.5,
            up: (sloped * out).cross(along) * HALF_OF_A_WIRE,
            material: matt(0.5, 0.0),
        }
    });
    let bulbs = [-0.6_f32, 0.0, 0.6].map(|across| Square {
        centre: Vec3::new(
            across,
            HEIGHT_OF_THE_WIRE + across * SLOPE - BENEATH_THE_WIRE,
            -AHEAD,
        ),
        right: Vec3::X * HALF_OF_A_BULB,
        up: Vec3::NEG_Z * HALF_OF_A_BULB,
        material: matt(0.0, NITS_OF_A_BULB),
    });
    let wall = Square {
        centre: Vec3::NEG_Z * (AHEAD + 0.15),
        right: Vec3::X * 4.0,
        up: Vec3::Y * 4.0,
        material: matt(0.02, 0.0),
    };

    faces.into_iter().chain(bulbs).chain([wall]).collect()
}

fn bands_beside_bulbs() -> Vec<Square> {
    let upright = |across: f32, half: f32, nits: f32| Square {
        centre: Vec3::new(across, 0.0, -AHEAD),
        right: Vec3::X * half,
        up: Vec3::Y * 0.8,
        material: matt(0.0, nits),
    };
    let wall = Square {
        centre: Vec3::NEG_Z * (AHEAD + 0.01),
        right: Vec3::X * 4.0,
        up: Vec3::Y * 4.0,
        material: matt(0.02, 0.0),
    };

    (-4..=4)
        .map(|one| one as f32 * 0.33)
        .flat_map(|middle| {
            let aside = HALF_OF_A_BULB + HALF_OF_A_BAND;

            [
                upright(middle, HALF_OF_A_BULB, NITS_BETWEEN_BANDS),
                upright(middle - aside, HALF_OF_A_BAND, NITS_OF_A_BAND),
                upright(middle + aside, HALF_OF_A_BAND, NITS_OF_A_BAND),
            ]
        })
        .chain([wall])
        .collect()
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

fn light_along_the_wire(light: &[[f32; 4]]) -> Vec<f32> {
    let [width, height] = [SHOWN.width as usize, SHOWN.height as usize];

    let metres_a_pixel = 2.0 * AHEAD * (FIELD / 2.0).tan() / height as f32;

    (COLUMNS_LEFT_OUT..width - COLUMNS_LEFT_OUT)
        .map(|column| {
            let across = (column as f32 + 0.5 - width as f32 / 2.0) * metres_a_pixel;
            let above = (HEIGHT_OF_THE_WIRE + across * SLOPE) / metres_a_pixel;
            let row = (height as f32 / 2.0 - above) as usize;

            (row - 1..=row + 1)
                .map(|row| light[row * width + column][1])
                .sum()
        })
        .collect()
}

#[test]
fn a_wire_a_pixel_wide_beside_a_bulb_is_as_bright_as_the_truth_still_and_walked() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&wire_beside_bulbs()).seen_at(SHOWN);

    let deep_enough = Effort {
        bounces: Effort::LIVE.bounces,
        brightest: Effort::LIVE.brightest,
        ..Effort::REFERENCE
    };

    for pace in PACES {
        let end = walked(pace, 1).last().expect("a last view");
        let truth = light_along_the_wire(&lit.filmed(
            &[],
            NIGHT,
            deep_enough,
            repeat_n(end, FRAMES_OF_THE_TRUTH),
        ));
        let looks: Vec<Vec<f32>> = (0..LOOKS_AT_A_WIRE)
            .map(|look| {
                light_along_the_wire(&lit.filmed(
                    &[],
                    NIGHT,
                    Effort::LIVE,
                    walked(pace, FRAMES_WALKED + look),
                ))
            })
            .collect();

        let columns = LOOKS_AT_A_WIRE * truth.len();
        let wanted = truth.iter().sum::<f32>() * LOOKS_AT_A_WIRE as f32;
        let bright = looks.iter().flatten().sum::<f32>() / wanted;
        let dark = looks
            .iter()
            .flat_map(|look| look.iter().zip(&truth))
            .filter(|(found, truth)| **found < **truth * 0.5)
            .count();

        assert!(
            (bright - 1.0).abs() < LIGHT_IT_MAY_LACK,
            "{bright} of the truth walking {pace} metres a frame"
        );
        assert!(
            (dark as f32) < MOST_OF_A_WIRE_DARK * columns as f32,
            "{dark} of {columns} columns are dark walking {pace} metres a frame"
        );
    }

    lit.heard_nothing();
}

#[test]
fn what_lies_beside_a_bulb_does_not_fall_dark_as_one_walks_by() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&bands_beside_bulbs()).seen_at(SHOWN);

    for pace in PACES_PAST_BANDS {
        let end = walked(pace, 1).last().expect("a last view");
        let truth = lit.filmed(
            &[],
            NIGHT,
            Effort::REFERENCE,
            repeat_n(end, FRAMES_OF_THE_TRUTH),
        );
        let bands: Vec<usize> = (0..truth.len())
            .filter(|&pixel| (truth[pixel][1] / NITS_OF_A_BAND - 1.0).abs() < 0.2)
            .collect();

        let dark = (0..LOOKS_AT_BANDS)
            .map(|look| {
                let found =
                    lit.filmed(&[], NIGHT, Effort::LIVE, walked(pace, FRAMES_WALKED + look));

                bands
                    .iter()
                    .filter(|&&pixel| found[pixel][1] < truth[pixel][1] * 0.5)
                    .count()
            })
            .sum::<usize>();
        let seen = LOOKS_AT_BANDS * bands.len();

        assert!(seen > 0, "no band is seen");
        assert!(
            (dark as f32) < MOST_OF_A_BAND_DARK * seen as f32,
            "{dark} of {seen} pixels of a band are dark walking {pace} metres a frame"
        );
    }

    lit.heard_nothing();
}
