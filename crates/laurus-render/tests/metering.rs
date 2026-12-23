use std::iter::repeat_n;

use glam::{DVec3, Vec3};
use laurus_render::{Cone, Effort, Exposure, Lamp, View};

use crate::{
    gpu_is_skipped,
    lighting::{Chamber, Lit, NIGHT, ROOM, held, matt, mean_nits, near, walked},
};

const PIXELS_OF_A_BLOCK: usize = 16;
const METERED: Exposure = Exposure::Metered { brighter: 0.0 };

fn a_room_that_glows(nits: f32) -> Lit {
    let walls = Chamber {
        half: 2.0,
        material: matt(0.6, nits),
    };

    Lit::of(&walls.squares()).seen_at(ROOM)
}

fn a_lamp_under_the_ceiling(height: f64, candela: f32) -> Lamp {
    Lamp {
        at: DVec3::new(0.0, height, 0.9),
        toward: Vec3::Y,
        candela: Vec3::splat(candela),
        radius: 0.005,
        cone: Some(Cone {
            inner: 0.45,
            outer: 0.5,
        }),
    }
}

fn at_the_dim_wall() -> View {
    View {
        vertical_field: 1.0,
        ..held(
            DVec3::new(0.0, -0.6, 1.8),
            Vec3::new(0.0, -0.1, -1.0),
            Vec3::Y,
            METERED,
        )
    }
}

fn mean_of_each_block(light: &[[f32; 4]]) -> Vec<f32> {
    let width = ROOM.width as usize;
    let across = width / PIXELS_OF_A_BLOCK;
    let mut blocks = vec![0.0; across * (ROOM.height as usize / PIXELS_OF_A_BLOCK)];

    for (index, pixel) in light.iter().enumerate() {
        let block = index / width / PIXELS_OF_A_BLOCK * across + index % width / PIXELS_OF_A_BLOCK;

        blocks[block] += pixel[1] / (PIXELS_OF_A_BLOCK * PIXELS_OF_A_BLOCK) as f32;
    }

    blocks
}

#[test]
fn a_picture_that_settles_is_no_brighter_after_many_frames_than_after_a_few() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = a_room_that_glows(0.0);

    let lamps = [a_lamp_under_the_ceiling(1.0, 20_000.0)];
    let [few, many] = [16, 1024].map(|frames| {
        let views = repeat_n(at_the_dim_wall(), frames);

        mean_nits(&lit.filmed(&lamps, NIGHT, Effort::REFERENCE, views))
    });

    assert!(near(few, many.y, 0.02), "{few} against {many}");

    lit.heard_nothing();
}

#[test]
fn what_is_found_before_a_meter_has_spoken_leaves_no_bright_patch_still_and_walked() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = a_room_that_glows(0.02);

    let lamps = [a_lamp_under_the_ceiling(1.9, 10.0)];
    let view = at_the_dim_wall();
    let bounced_as_played = Effort {
        bounces: Effort::LIVE.bounces,
        brightest: Effort::LIVE.brightest,
        ..Effort::REFERENCE
    };

    for step in [DVec3::ZERO, DVec3::X * 0.002] {
        let last = walked(view, step, 40).last().expect("a view");

        let truth =
            mean_of_each_block(&lit.filmed(&lamps, NIGHT, bounced_as_played, repeat_n(last, 1024)));
        let found =
            mean_of_each_block(&lit.filmed(&lamps, NIGHT, Effort::LIVE, walked(view, step, 40)));

        let brightest = found
            .iter()
            .zip(&truth)
            .map(|(found, truth)| found / truth)
            .fold(0.0, f32::max);

        assert!(brightest < 1.25, "{step}: {brightest} times the truth");
    }

    lit.heard_nothing();
}
