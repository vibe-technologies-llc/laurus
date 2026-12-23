use std::iter::repeat_n;

use glam::{DVec3, Vec3};
use laurus_platform::Size;
use laurus_render::{Effort, Exposure, Sky};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, Square, down_at_the_floor, floor, matt, walked},
};

const SHOWN: Size = Size {
    width: 96,
    height: 48,
};
const METRES_A_PIXEL: f32 = 0.1 / 48.0;
const HEIGHT_OF_THE_SLATS: f32 = 0.25;
const SLATS_TO_A_SIDE: i32 = 4;
const PIXELS_BETWEEN_SLATS: f32 = 3.0;
const PIXELS_FROM_SLAT_TO_SLAT: f32 = 14.0;
const PIXELS_A_FRAME: f64 = 0.37;
const FRAMES_WALKED: u32 = 48;
const FRAMES_OF_THE_TRUTH: usize = 512;
const MAY_STRAY: f32 = 0.3;

fn floor_beneath_slats() -> Vec<Square> {
    let slats = (-SLATS_TO_A_SIDE..=SLATS_TO_A_SIDE).map(|slat| Square {
        centre: Vec3::new(
            HEIGHT_OF_THE_SLATS + slat as f32 * PIXELS_FROM_SLAT_TO_SLAT * METRES_A_PIXEL,
            HEIGHT_OF_THE_SLATS,
            0.0,
        ),
        right: Vec3::X * (PIXELS_FROM_SLAT_TO_SLAT - PIXELS_BETWEEN_SLATS) / 2.0 * METRES_A_PIXEL,
        up: Vec3::NEG_Z * 2.0,
        material: matt(0.0, 0.0),
    });

    slats.chain([floor(0.5)]).collect()
}

fn strays(found: &[[f32; 4]], truth: &[[f32; 4]]) -> f32 {
    let apart: f32 = found
        .iter()
        .zip(truth)
        .map(|(found, truth)| (found[1] - truth[1]).abs())
        .sum();

    apart / truth.iter().map(|truth| truth[1]).sum::<f32>()
}

#[test]
fn slivers_of_sun_on_a_floor_are_as_sharp_walked_as_still() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&floor_beneath_slats()).seen_at(SHOWN);

    let day = Sky {
        toward_the_sun: Vec3::new(1.0, 1.0, 0.0),
        ..Sky::default()
    };
    let view = down_at_the_floor(Exposure::Held { stops: 14.0 });
    let deep_enough = Effort {
        bounces: Effort::LIVE.bounces,
        ..Effort::REFERENCE
    };

    for pixels in [0.0, PIXELS_A_FRAME] {
        let step = DVec3::X * (pixels * f64::from(METRES_A_PIXEL));
        let end = walked(view, step, FRAMES_WALKED)
            .last()
            .expect("a last view");
        let truth = lit.filmed(&[], day, deep_enough, repeat_n(end, FRAMES_OF_THE_TRUTH));
        let found = lit.filmed(&[], day, Effort::LIVE, walked(view, step, FRAMES_WALKED));

        let strays = strays(&found, &truth);

        assert!(
            strays < MAY_STRAY,
            "{strays} of the truth walking {pixels} pixels a frame"
        );
    }

    lit.heard_nothing();
}
