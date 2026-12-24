use std::{iter::repeat_n, time::Duration};

use glam::{DVec3, Vec3};
use laurus_color::ImageDescription;
use laurus_render::{Cone, Effort, Exposure, Lamp, Scene, Shot, View};

use crate::{
    gpu_is_skipped,
    lighting::{Chamber, Lit, NIGHT, ROOM, held, matt, mean_nits, near, walked},
};

const PIXELS_OF_A_BLOCK: usize = 16;
const FRAMES_THAT_SETTLE: usize = 2048;
const METERED: Exposure = Exposure::Metered { brighter: 0.0 };
const WITH_NOTHING_HELD: Effort = Effort {
    bounces: Effort::LIVE.bounces,
    brightest: f32::INFINITY,
    ..Effort::REFERENCE
};

type Looked = ([Lamp; 1], View);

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
        pattern: None,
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

        let kept = found.iter().sum::<f32>() / truth.iter().sum::<f32>();

        assert!(brightest < 1.35, "{step}: {brightest} times the truth");
        assert!((kept - 1.0).abs() < 0.05, "{step}: {kept} of the light");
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

fn played(lit: &mut Lit, shots: &[Looked]) -> Vec<[f32; 4]> {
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

fn at_the_ceiling() -> View {
    View {
        toward: Vec3::new(0.0, 1.0, -0.3).normalize(),
        ..at_the_dim_wall()
    }
}

fn a_spot() -> [Lamp; 1] {
    [a_lamp_under_the_ceiling(1.7, 100.0)]
}

fn a_faint_spot() -> [Lamp; 1] {
    [a_lamp_under_the_ceiling(1.7, 4.0)]
}

fn a_lamp_that_shines_all_round() -> [Lamp; 1] {
    [Lamp {
        at: DVec3::new(0.0, 0.0, 1.5),
        cone: None,
        ..a_lamp_under_the_ceiling(1.0, 30.0)
    }]
}

fn settled(lit: &mut Lit, lamps: &[Lamp], view: View) -> f32 {
    let views = repeat_n(view, FRAMES_THAT_SETTLE);

    mean_nits(&lit.filmed(lamps, NIGHT, WITH_NOTHING_HELD, views)).y
}

fn does_not_swing(lit: &mut Lit, [before, after]: [Looked; 2], [had, comes]: [f32; 2]) {
    for frames in [1, 4, 10, 30, 60, 240] {
        let shots: Vec<_> = repeat_n(before, 100)
            .chain(repeat_n(after, frames))
            .collect();
        let found = mean_nits(&played(lit, &shots)).y;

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

fn does_not_swing_either_way(one: [Lamp; 1], other: [Lamp; 1]) {
    let mut lit = a_room_that_glows(0.0);

    let wall = at_the_dim_wall();
    let [by_one, by_other] = [one, other].map(|lamps| settled(&mut lit, &lamps, wall));

    does_not_swing(&mut lit, [(one, wall), (other, wall)], [by_one, by_other]);
    does_not_swing(&mut lit, [(other, wall), (one, wall)], [by_other, by_one]);

    lit.heard_nothing();
}

fn does_not_swing_as_one_turns(from: View, to: View) {
    let mut lit = a_room_that_glows(0.0);

    let spot = a_spot();
    let comes = settled(&mut lit, &spot, to);

    does_not_swing(&mut lit, [(spot, from), (spot, to)], [comes; 2]);

    lit.heard_nothing();
}

#[test]
fn a_room_does_not_swing_as_its_lamp_is_turned_up_and_down() {
    if gpu_is_skipped() {
        return;
    }

    does_not_swing_either_way(a_faint_spot(), a_spot());
}

#[test]
fn a_room_does_not_swing_as_one_lamp_takes_the_place_of_another() {
    if gpu_is_skipped() {
        return;
    }

    does_not_swing_either_way(a_spot(), a_lamp_that_shines_all_round());
}

#[test]
fn a_room_does_not_swing_as_one_turns_to_what_its_lamp_leaves_dim() {
    if gpu_is_skipped() {
        return;
    }

    does_not_swing_as_one_turns(at_the_ceiling(), at_the_dim_wall());
}

#[test]
fn a_room_does_not_swing_as_one_turns_to_what_its_lamp_lights() {
    if gpu_is_skipped() {
        return;
    }

    does_not_swing_as_one_turns(at_the_dim_wall(), at_the_ceiling());
}
