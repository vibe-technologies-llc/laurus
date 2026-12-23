use std::{iter::repeat_n, time::Duration};

use glam::{DVec3, Vec3};
use laurus_color::ImageDescription;
use laurus_render::{Cone, Effort, Exposure, Lamp, Scene, Shot, View};

use crate::{
    gpu_is_skipped,
    lighting::{Chamber, Lit, NIGHT, ROOM, held, matt, mean_nits, near, walked},
};

const PIXELS_OF_A_BLOCK: usize = 16;
const METERED: Exposure = Exposure::Metered { brighter: 0.0 };
const WITH_NOTHING_HELD: Effort = Effort {
    bounces: Effort::LIVE.bounces,
    brightest: f32::INFINITY,
    ..Effort::REFERENCE
};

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

    for step in [DVec3::ZERO, DVec3::X * 0.002] {
        let last = walked(view, step, 40).last().expect("a view");

        let truth =
            mean_of_each_block(&lit.filmed(&lamps, NIGHT, WITH_NOTHING_HELD, repeat_n(last, 1024)));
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

#[test]
fn a_closed_room_lit_by_one_small_bright_spot_keeps_its_light_as_it_is_played_still_and_walked() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = a_room_that_glows(0.0);

    let lamps = [a_lamp_under_the_ceiling(1.7, 100.0)];
    let last = walked(at_the_dim_wall(), DVec3::ZERO, 1)
        .last()
        .expect("a view");

    let truth = mean_nits(&lit.filmed(&lamps, NIGHT, WITH_NOTHING_HELD, repeat_n(last, 4096)));

    for step in [DVec3::ZERO, DVec3::X * 0.002] {
        for frames in [48, 200] {
            let views = walked(at_the_dim_wall(), step, frames);
            let found = mean_nits(&lit.filmed(&lamps, NIGHT, Effort::LIVE, views));

            assert!(
                near(found, truth.y, 0.08),
                "{found} against {truth} after {frames} frames of {step}"
            );
        }
    }

    lit.heard_nothing();
}

fn played(lit: &mut Lit, shots: &[([Lamp; 1], View)]) -> Vec<[f32; 4]> {
    let shots = shots.iter().map(|(lamps, view)| Shot {
        scene: Scene {
            placings: &lit.placings,
            lamps,
            sky: NIGHT,
            ..Scene::default()
        },
        view: *view,
        effort: Effort::LIVE,
        size: ROOM,
        since_the_last: Duration::from_millis(16),
        reveals: None,
    });

    lit.studio
        .filmed(&lit.world, shots, &ImageDescription::UNDESCRIBED)
        .expect("the frames")
        .light
}

#[test]
fn a_room_does_not_swing_as_its_lamp_is_turned_up_and_down_and_as_one_turns_to_what_it_lights() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = a_room_that_glows(0.0);

    let wall = at_the_dim_wall();
    let ceiling = View {
        toward: Vec3::new(0.0, 1.0, -0.3).normalize(),
        ..wall
    };
    let spot = [a_lamp_under_the_ceiling(1.7, 100.0)];
    let faint_spot = [a_lamp_under_the_ceiling(1.7, 4.0)];
    let day = [Lamp {
        at: DVec3::new(0.0, 0.0, 1.5),
        cone: None,
        ..a_lamp_under_the_ceiling(1.0, 30.0)
    }];

    for (before, after) in [
        ((faint_spot, wall), (spot, wall)),
        ((spot, wall), (faint_spot, wall)),
        ((spot, wall), (day, wall)),
        ((day, wall), (spot, wall)),
        ((spot, ceiling), (spot, wall)),
        ((spot, wall), (spot, ceiling)),
    ] {
        let [had, comes] = [before.0, after.0].map(|lamps| {
            let views = repeat_n(after.1, 2048);

            mean_nits(&lit.filmed(&lamps, NIGHT, WITH_NOTHING_HELD, views)).y
        });

        for frames in [1, 4, 10, 30, 60, 240] {
            let shots: Vec<_> = repeat_n(before, 100)
                .chain(repeat_n(after, frames))
                .collect();
            let found = mean_nits(&played(&mut lit, &shots)).y;

            assert!(
                (had.min(comes) * 0.3..had.max(comes) * 1.25).contains(&found),
                "{found} {frames} frames after {had} became {comes}"
            );
            assert!(
                frames < 240 || (found / comes - 1.0).abs() < 0.15,
                "{found} settled {frames} frames after {had} became {comes}"
            );
        }
    }

    lit.heard_nothing();
}
