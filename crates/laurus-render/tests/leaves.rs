use std::iter::repeat_n;

use glam::{DVec3, Vec3};
use laurus_render::{Effort, Exposure, Finish, Lamp, Material, Sky, View};

use crate::{
    gpu_is_skipped,
    lighting::{Chamber, Lit, NIGHT, NO_STOPS, Square, held, matt, mean_nits, near},
};

const SETTLED: usize = 96;

fn leaf(lets_through: f32) -> Material {
    Material {
        lets_through,
        ..matt(0.5, 0.0)
    }
}

fn sheet(material: Material) -> Square {
    Square {
        centre: Vec3::ZERO,
        right: Vec3::X * 2.0,
        up: Vec3::NEG_Z * 2.0,
        material,
    }
}

fn from(side: f64, exposure: Exposure) -> View {
    held(DVec3::Y * side, Vec3::Y * -side as f32, Vec3::Z, exposure)
}

#[test]
fn a_leaf_in_a_room_that_glows_evenly_cannot_be_told_from_the_room() {
    if gpu_is_skipped() {
        return;
    }

    let room = Chamber {
        half: 8.0,
        material: matt(0.0, 3.0),
    };

    for lets_through in [0.3, 1.0] {
        for roughness in [0.2, 0.7] {
            let material = Material {
                finish: Finish::MetalAndRoughness {
                    metalness: 0.0,
                    roughness,
                    texture: None,
                },
                lets_through,
                ..matt(1.0, 0.0)
            };
            let mut lit = Lit::of(
                &room
                    .squares()
                    .into_iter()
                    .chain([sheet(material)])
                    .collect::<Vec<_>>(),
            );

            let [traced, live] = [Effort::REFERENCE, Effort::LIVE].map(|effort| {
                let views = repeat_n(from(1.0, NO_STOPS), SETTLED);

                mean_nits(&lit.filmed(&[], NIGHT, effort, views))
            });

            assert!(
                near(traced, 3.0, 0.02),
                "{lets_through} at {roughness}: {traced}"
            );
            assert!(
                near(live, traced.y, 0.02),
                "{lets_through} at {roughness}: {live} against {traced}"
            );

            lit.heard_nothing();
        }
    }
}

#[test]
fn a_leaf_shines_on_either_side_by_the_share_of_the_light_it_lets_through() {
    if gpu_is_skipped() {
        return;
    }

    let lets_through = 0.3;
    let lamp = Lamp {
        at: DVec3::Y * 4.0,
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(160.0),
        radius: 0.01,
        cone: None,
        pattern: None,
    };
    let shining = Square {
        centre: Vec3::Y * 3.0,
        right: Vec3::X,
        up: Vec3::Z,
        material: matt(0.0, 10.0),
    };
    let noon = Sky {
        toward_the_sun: Vec3::Y,
        ground_reflectance: 0.0,
        ..Sky::default()
    };
    let in_daylight = Exposure::Held { stops: 14.0 };

    let lights = [
        ("a lamp", Some(lamp), None, NIGHT, NO_STOPS),
        ("a square", None, Some(shining), NIGHT, NO_STOPS),
        ("the sun", None, None, noon, in_daylight),
    ];

    for (what, lamp, square, sky, exposure) in lights {
        let lit = |material, side, effort| {
            let squares = square
                .iter()
                .map(|square| Square { ..*square })
                .chain([sheet(material)])
                .collect::<Vec<_>>();
            let mut lit = Lit::of(&squares);

            let views = repeat_n(from(side, exposure), SETTLED);
            let found = mean_nits(&lit.filmed(lamp.as_slice(), sky, effort, views));

            lit.heard_nothing();

            found
        };

        for effort in [Effort::REFERENCE, Effort::LIVE] {
            let whole = lit(leaf(0.0), 1.0, effort);
            let dark = lit(leaf(0.0), -1.0, effort);
            let above = lit(leaf(lets_through), 1.0, effort) / whole;
            let beneath = lit(leaf(lets_through), -1.0, effort) / whole;

            assert!(
                dark.max_element() < whole.max_element() * 0.01,
                "{what}: {dark}"
            );
            assert!(near(above, 1.0 - lets_through, 0.03), "{what}: {above}");
            assert!(near(beneath, lets_through, 0.03), "{what}: {beneath}");
        }
    }
}
