use std::iter::repeat_n;

use glam::{DVec3, Vec3};
use laurus_platform::Size;
use laurus_render::{Effort, Exposure, Finish, Material, View};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, Square, held, matt, walked},
};

const PICTURE: Size = Size {
    width: 192,
    height: 192,
};
const STRIPS: usize = 100;
const HALF_A_STRIP: f32 = 0.04;
const LEANS_BY: f32 = 0.07;
const FRAMES: u32 = 90;
const METRES_A_FRAME: f64 = 0.023;

fn wet() -> Material {
    Material {
        finish: Finish::SpecularAndGloss {
            specular: Vec3::splat(0.04),
            gloss: 0.8,
            texture: None,
        },
        ..matt(0.0, 0.0)
    }
}

fn strip(number: usize) -> Square {
    let leans = if number.is_multiple_of(2) {
        LEANS_BY
    } else {
        -LEANS_BY
    };

    Square {
        centre: Vec3::new(0.0, 0.0, -(number as f32) * 2.0 * HALF_A_STRIP),
        right: Vec3::X * 6.0,
        up: Vec3::new(0.0, leans, -1.0) * HALF_A_STRIP,
        material: wet(),
    }
}

fn down_the_rows(light: &[[f32; 4]]) -> Vec<f32> {
    light
        .chunks(PICTURE.width as usize)
        .map(|row| row.iter().map(|[_, green, _, _]| green).sum::<f32>())
        .collect()
}

fn strays(found: &[f32], wanted: &[f32]) -> f32 {
    let apart: f32 = found
        .iter()
        .zip(wanted)
        .map(|(found, wanted)| (found - wanted).abs())
        .sum();

    apart / wanted.iter().sum::<f32>()
}

#[test]
fn what_wet_stones_mirror_is_neither_lost_nor_smeared_as_they_are_walked_over() {
    if gpu_is_skipped() {
        return;
    }

    let mut squares: Vec<_> = (0..STRIPS).map(strip).collect();

    squares.push(Square {
        centre: Vec3::new(0.0, 2.5, -14.0),
        right: Vec3::X * 3.0,
        up: Vec3::Y * 0.5,
        material: matt(0.0, 40.0),
    });

    let mut lit = Lit::of(&squares).seen_at(PICTURE);
    let ends = View {
        vertical_field: 0.5,
        ..held(
            DVec3::new(0.0, 1.5, 1.0),
            Vec3::new(0.0, -0.35, -1.0).normalize(),
            Vec3::Y,
            Exposure::Held { stops: 0.0 },
        )
    };
    let begins = View {
        position: ends.position + DVec3::Z * METRES_A_FRAME * f64::from(FRAMES - 1),
        ..ends
    };

    let truth = lit.filmed(&[], NIGHT, Effort::REFERENCE, repeat_n(ends, 200));
    let live = lit.filmed(
        &[],
        NIGHT,
        Effort::LIVE,
        walked(begins, DVec3::NEG_Z * METRES_A_FRAME, FRAMES),
    );

    let [found, wanted] = [&live, &truth].map(|light| down_the_rows(light));

    let light = found.iter().sum::<f32>() / wanted.iter().sum::<f32>();
    let strayed = strays(&found, &wanted);

    assert!(light > 0.86 && light < 1.05, "{light} of the light");
    assert!(strayed < 0.43, "{strayed} of the light is not where it is");

    lit.heard_nothing();
}
