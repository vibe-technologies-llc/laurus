use glam::Vec3;
use laurus_render::{Exposure, Grading, Inside, Lens, Material, Shutter, Sky, Textured, View};

use crate::{
    glass::{block, glass, glowing},
    gpu_is_skipped,
    lighting::{NIGHT, Square, floor},
    probed::{Differs, compared},
};

const GREEN: Inside = Inside::Filled {
    left: Vec3::new(0.8, 0.4, 0.1),
    after_metres: 2.0,
};
const AS_TRACED: Differs = Differs {
    together: 0.1,
    a_block: 0.2,
    a_block_by_the_mean: 0.02,
};

fn looking(position: Vec3, at: Vec3, stops: f32) -> View {
    View {
        position: position.as_dvec3(),
        toward: (at - position).normalize(),
        up: Vec3::Y,
        vertical_field: 0.8,
        exposure: Exposure::Held { stops },
        white: None,
        flat: None,
        grade: Grading::NONE,
        lens: Lens::NONE,
        shutter: Shutter::NONE,
    }
}

fn under(sheet: Material) -> Vec<Square> {
    let above = Square {
        centre: Vec3::Y * 1.5,
        material: sheet,
        ..floor(0.5)
    };

    vec![floor(0.5), above]
}

#[test]
fn what_is_behind_glass_and_in_it_is_seen_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    for (index, inside) in [(1.0, GREEN), (1.5, GREEN), (1.5, Inside::Nothing)] {
        let squares: Vec<Square> = glowing(3.0)
            .chain(block(0.75, Vec3::NEG_Z * 4.0, glass(index, inside)))
            .collect();

        let seen = compared(
            &squares,
            (&[], NIGHT),
            looking(Vec3::ZERO, Vec3::NEG_Z, 0.0),
        );

        seen.is_within(&AS_TRACED);
    }
}

#[test]
fn a_bed_under_water_and_under_coloured_glass_is_as_bright_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let noon = Sky {
        toward_the_sun: Vec3::new(0.4, 1.0, 0.2).normalize(),
        ..Sky::default()
    };
    let coloured = Material {
        colour: Textured {
            factor: [0.9, 0.5, 0.2, 1.0],
            texture: None,
        },
        ..glass(1.5, Inside::Nothing)
    };

    for sheet in [glass(1.33, GREEN), coloured] {
        let seen = compared(
            &under(sheet),
            (&[], noon),
            looking(Vec3::new(0.0, 4.0, 4.0), Vec3::ZERO, 14.0),
        );

        seen.is_within(&AS_TRACED);
    }
}
