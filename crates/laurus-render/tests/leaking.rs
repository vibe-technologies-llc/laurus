use std::iter::repeat_n;

use glam::{DVec3, Vec3};
use laurus_platform::Size;
use laurus_render::{Effort, View};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, Square, held, matt},
};

const SHOWN: Size = Size {
    width: 192,
    height: 128,
};
const FIELD: f32 = 0.4;
const AHEAD: f32 = 12.0;
const WALL_BEHIND_THE_LANTERNS: f32 = 3.0;
const HALF_OF_THE_WALL: f32 = 20.0;
const REFLECTED_BY_THE_WALL: f32 = 0.2;
const NITS_OVER_THE_WALL: f32 = 0.5;
const LANTERNS_ACROSS: i32 = 5;
const BETWEEN_LANTERNS: f32 = 0.8;
const HALF_OF_A_BACK: f32 = 0.16;
const REFLECTED_BY_A_BACK: f32 = 0.7;
const HALF_OF_A_BULB: f32 = 0.03;
const BULB_BEFORE_ITS_BACK: f32 = 0.05;
const NITS_OF_A_BULB: f32 = 5000.0;
const FRAMES_PLAYED: usize = 48;
const FRAMES_OF_THE_TRUTH: usize = 512;
const PACES: [f64; 2] = [0.0, 0.01];
const TIMES_THE_MEDIAN_OF_A_LANTERN: f32 = 30.0;
const PIXELS_LEFT_AT_A_LANTERN: usize = 2;
const PIXELS_WITHIN_REACH: usize = 20;
const LIFTED_ABOVE_THE_TRUTH: f32 = 1.4;
const LIGHT_THE_WALL_MAY_STRAY_BY: f32 = 0.08;
const MOST_OF_THE_WALL_LIFTED: f32 = 0.02;

fn facing_the_eye(centre: Vec3, half: f32, reflects: f32, nits: f32) -> Square {
    Square {
        centre,
        right: Vec3::X * half,
        up: Vec3::Y * half,
        material: matt(reflects, nits),
    }
}

fn lanterns_before_a_dim_wall() -> Vec<Square> {
    let wall = facing_the_eye(
        Vec3::NEG_Z * (AHEAD + WALL_BEHIND_THE_LANTERNS),
        HALF_OF_THE_WALL,
        REFLECTED_BY_THE_WALL,
        0.0,
    );
    let unseen_above = Square {
        centre: Vec3::new(0.0, 5.0, -AHEAD),
        right: Vec3::X * 2.0,
        up: Vec3::Z * 0.5,
        material: matt(0.0, NITS_OVER_THE_WALL),
    };
    let lanterns = (0..LANTERNS_ACROSS)
        .flat_map(|across| [-0.5_f32, 0.5].map(|above| (across, above)))
        .flat_map(|(across, above)| {
            let at = Vec3::new(
                (across - LANTERNS_ACROSS / 2) as f32 * BETWEEN_LANTERNS,
                above * BETWEEN_LANTERNS,
                -AHEAD,
            );

            [
                facing_the_eye(at, HALF_OF_A_BACK, REFLECTED_BY_A_BACK, 0.0),
                facing_the_eye(
                    at + Vec3::Z * BULB_BEFORE_ITS_BACK,
                    HALF_OF_A_BULB,
                    0.0,
                    NITS_OF_A_BULB,
                ),
            ]
        });

    lanterns.chain([wall, unseen_above]).collect()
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

fn about(pixel: usize, pixels: usize) -> impl Iterator<Item = usize> {
    let width = SHOWN.width as usize;
    let height = SHOWN.height as usize;
    let (column, row) = (pixel % width, pixel / width);

    (row.saturating_sub(pixels)..=(row + pixels).min(height - 1)).flat_map(move |row| {
        (column.saturating_sub(pixels)..=(column + pixels).min(width - 1))
            .map(move |column| row * width + column)
    })
}

fn wall_beside_the_lanterns(truth: &[[f32; 4]]) -> Vec<usize> {
    let mut sorted: Vec<f32> = truth.iter().map(|pixel| pixel[1]).collect();

    sorted.sort_by(f32::total_cmp);

    let median = sorted[sorted.len() / 2];

    let lanterns: Vec<bool> = truth
        .iter()
        .map(|pixel| pixel[1] > TIMES_THE_MEDIAN_OF_A_LANTERN * median)
        .collect();

    (0..truth.len())
        .filter(|&pixel| {
            !about(pixel, PIXELS_LEFT_AT_A_LANTERN).any(|near| lanterns[near])
                && about(pixel, PIXELS_WITHIN_REACH).any(|near| lanterns[near])
        })
        .collect()
}

fn mean_about(truth: &[[f32; 4]], pixel: usize) -> f32 {
    let (sum, count) = about(pixel, PIXELS_LEFT_AT_A_LANTERN)
        .fold((0.0, 0.0), |(sum, count), near| {
            (sum + truth[near][1], count + 1.0)
        });

    sum / count
}

#[test]
fn what_far_lanterns_are_owed_draws_no_lattice_on_the_dim_wall_behind_still_and_walked() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&lanterns_before_a_dim_wall()).seen_at(SHOWN);

    let deep_enough = Effort {
        bounces: Effort::LIVE.bounces,
        brightest: f32::INFINITY,
        ..Effort::REFERENCE
    };

    for pace in PACES {
        let end = walked(pace, 1).last().expect("a last view");
        let truth = lit.filmed(&[], NIGHT, deep_enough, repeat_n(end, FRAMES_OF_THE_TRUTH));
        let found = lit.filmed(&[], NIGHT, Effort::LIVE, walked(pace, FRAMES_PLAYED));

        let wall = wall_beside_the_lanterns(&truth);
        let lifted = wall
            .iter()
            .filter(|&&pixel| found[pixel][1] > mean_about(&truth, pixel) * LIFTED_ABOVE_THE_TRUTH)
            .count();

        let share = lifted as f32 / wall.len() as f32;

        let light_of = |light: &[[f32; 4]]| wall.iter().map(|&pixel| light[pixel][1]).sum::<f32>();
        let kept = light_of(&found) / light_of(&truth);

        assert!(!wall.is_empty(), "no wall is seen beside a lantern");
        assert!(
            (kept - 1.0).abs() < LIGHT_THE_WALL_MAY_STRAY_BY,
            "the wall beside the lanterns has {kept} of its light, walking {pace} metres a frame"
        );
        assert!(
            share < MOST_OF_THE_WALL_LIFTED,
            "{lifted} of {} pixels of the wall beside the lanterns are brighter than the truth, \
             walking {pace} metres a frame",
            wall.len()
        );
    }

    lit.heard_nothing();
}
