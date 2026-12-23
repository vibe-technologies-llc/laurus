use glam::Vec3;
use laurus_render::{Exposure, Finish, Grading, Lens, Material, Shutter, View};

use crate::{
    gpu_is_skipped,
    lighting::{NIGHT, Square, floor, matt},
    probed::{Differs, compared},
};

const MIRRORED: Differs = Differs {
    together: 0.08,
    a_block: 0.4,
    a_block_by_the_mean: 0.25,
};
const HEARD_OF_BY_PROBES: Differs = Differs {
    together: 0.16,
    a_block: 0.5,
    a_block_by_the_mean: 0.35,
};

fn polished(gloss: f32) -> Square {
    Square {
        material: Material {
            finish: Finish::SpecularAndGloss {
                specular: Vec3::splat(0.9),
                gloss,
                texture: None,
            },
            ..matt(0.0, 0.0)
        },
        ..floor(0.0)
    }
}

fn bright(centre: Vec3, half: Vec3) -> Square {
    Square {
        centre,
        right: Vec3::X * half.x,
        up: Vec3::Y * half.y + Vec3::Z * half.z,
        material: matt(0.0, 100.0),
    }
}

fn toward(position: Vec3, at: Vec3) -> View {
    View {
        position: position.as_dvec3(),
        toward: (at - position).normalize(),
        up: Vec3::Y,
        vertical_field: 1.0,
        exposure: Exposure::Held { stops: 6.0 },
        white: None,
        flat: None,
        grade: Grading::NONE,
        lens: Lens::NONE,
        shutter: Shutter::NONE,
    }
}

#[test]
fn what_is_on_the_screen_is_mirrored_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    for gloss in [1.0, 0.7, 0.45] {
        let seen = compared(
            &[
                polished(gloss),
                bright(Vec3::new(0.3, 1.0, -2.0), Vec3::new(0.7, 0.5, 0.0)),
            ],
            (&[], NIGHT),
            toward(Vec3::new(0.0, 1.5, 3.0), Vec3::new(0.0, 0.2, -1.0)),
        );

        seen.is_within(&MIRRORED);
    }
}

#[test]
fn what_is_past_the_edge_of_the_screen_is_mirrored_dully_from_the_probes() {
    if gpu_is_skipped() {
        return;
    }

    let seen = compared(
        &[
            polished(0.45),
            bright(Vec3::new(0.3, 3.5, -2.0), Vec3::new(1.7, 0.7, 0.0)),
        ],
        (&[], NIGHT),
        toward(Vec3::new(0.0, 1.5, 3.0), Vec3::ZERO),
    );

    seen.is_within(&HEARD_OF_BY_PROBES);
}
