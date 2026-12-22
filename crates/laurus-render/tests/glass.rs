use std::iter::repeat_n;

use glam::{DVec3, Vec3};
use laurus_render::{Effort, Exposure, Finish, Inside, Material, Sky, View};

use crate::{
    gpu_is_skipped,
    lighting::{
        Chamber, Lit, NIGHT, NO_STOPS, Square, down_at_the_floor, floor, held, matt, mean_nits,
        near,
    },
};

const CLEAR: Inside = Inside::Filled {
    left: Vec3::ONE,
    after_metres: 1.0,
};

pub(crate) fn glass(index: f32, inside: Inside) -> Material {
    Material {
        finish: Finish::MetalAndRoughness {
            metalness: 0.0,
            roughness: 0.0,
            texture: None,
        },
        transmission: 1.0,
        index,
        inside,
        ..matt(1.0, 0.0)
    }
}

pub(crate) fn block(half: f32, centre: Vec3, material: Material) -> impl Iterator<Item = Square> {
    Chamber { half, material }
        .squares()
        .into_iter()
        .map(move |square| Square {
            centre: square.centre + centre,
            ..square
        })
}

pub(crate) fn glowing(nits: f32) -> impl Iterator<Item = Square> {
    Chamber {
        half: 8.0,
        material: matt(0.0, nits),
    }
    .squares()
    .into_iter()
}

#[test]
fn glass_in_a_room_that_glows_evenly_cannot_be_told_from_the_room() {
    if gpu_is_skipped() {
        return;
    }

    let ahead = Vec3::NEG_Z * 4.0;
    let looking = Vec3::new(0.12, 0.08, -1.0).normalize();

    for roughness in [0.0, 0.3, 0.7] {
        let material = Material {
            finish: Finish::MetalAndRoughness {
                metalness: 0.0,
                roughness,
                texture: None,
            },
            ..glass(1.5, CLEAR)
        };
        let mut lit = Lit::of(
            &glowing(3.0)
                .chain(block(1.0, ahead, material))
                .collect::<Vec<_>>(),
        );

        for effort in [Effort::REFERENCE, Effort::LIVE] {
            let views = repeat_n(held(DVec3::ZERO, looking, Vec3::Y, NO_STOPS), 64);
            let found = mean_nits(&lit.filmed(&[], NIGHT, effort, views));

            assert!(near(found, 3.0, 0.012), "{roughness}: {found}");
        }

        lit.heard_nothing();
    }
}

#[test]
fn a_solid_takes_light_by_how_deep_it_is_and_a_pane_does_not() {
    if gpu_is_skipped() {
        return;
    }

    let half = 0.75;
    let filled = Inside::Filled {
        left: Vec3::new(0.8, 0.4, 0.1),
        after_metres: 2.0,
    };
    let deep = Vec3::new(0.8, 0.4, 0.1).powf(half * 2.0 / 2.0) * 3.0;

    for (inside, wanted) in [(filled, deep), (Inside::Nothing, Vec3::splat(3.0))] {
        let block = block(half, Vec3::NEG_Z * 4.0, glass(1.0, inside));
        let mut lit = Lit::of(&glowing(3.0).chain(block).collect::<Vec<_>>());

        for effort in [Effort::REFERENCE, Effort::LIVE] {
            let views = repeat_n(held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS), 4);
            let found = mean_nits(&lit.filmed(&[], NIGHT, effort, views));

            assert!(
                (found - wanted).abs().max_element() < 0.03,
                "{found} against {wanted}"
            );
        }

        lit.heard_nothing();
    }
}

#[test]
fn water_bends_what_is_seen_through_it_to_where_snell_put_it() {
    if gpu_is_skipped() {
        return;
    }

    let deep = 1.0;
    let slanted = 1.0_f32;
    let looking = Vec3::new(slanted.sin(), -slanted.cos(), 0.0);
    let eye = Vec3::Y * 1.0 - looking * 2.0;

    for (index, sine) in [(1.0, slanted.sin()), (1.5, slanted.sin() / 1.5)] {
        let reaches = deep * sine / (1.0 - sine * sine).sqrt();

        for (off, is_lit) in [(0.0, true), (0.4, false), (-0.4, false)] {
            let mark = Square {
                centre: Vec3::X * (reaches + off) + Vec3::Y * 0.001,
                right: Vec3::X * 0.25,
                up: Vec3::NEG_Z * 0.25,
                material: matt(0.0, 10.0),
            };
            let water = Square {
                centre: Vec3::Y * deep,
                right: Vec3::X * 20.0,
                up: Vec3::NEG_Z * 20.0,
                material: glass(index, CLEAR),
            };

            let mut lit = Lit::of(&[floor(0.0), mark, water]);

            let found = lit.nits(
                &[],
                NIGHT,
                View {
                    vertical_field: 0.03,
                    ..held(eye.as_dvec3(), looking, Vec3::Z, NO_STOPS)
                },
                32,
            );

            assert_eq!(found.x > 8.0, is_lit, "{index}, {off}: {found}");
            assert!(is_lit || found.x < 0.5, "{index}, {off}: {found}");

            lit.heard_nothing();
        }
    }
}

#[test]
fn light_that_passed_through_glass_is_counted_once() {
    if gpu_is_skipped() {
        return;
    }

    let lamp = || Square {
        centre: Vec3::Y * 3.0,
        right: Vec3::X,
        up: Vec3::Z,
        material: matt(0.0, 10.0),
    };
    let pane = Square {
        centre: Vec3::Y * 1.5,
        ..floor(0.0)
    };
    let seen = |squares: &[Square]| {
        let mut lit = Lit::of(squares);

        let found = [Effort::REFERENCE, Effort::LIVE].map(|effort| {
            let views = repeat_n(down_at_the_floor(NO_STOPS), 128);

            mean_nits(&lit.filmed(&[], NIGHT, effort, views))
        });

        lit.heard_nothing();

        found
    };

    let bare = seen(&[floor(0.5), lamp()]);
    let through = seen(&[
        floor(0.5),
        lamp(),
        Square {
            material: glass(1.0, Inside::Nothing),
            ..pane
        },
    ]);

    for (bare, through) in bare.into_iter().zip(through) {
        assert!(near(through, bare.x, 0.03), "{through} against {bare}");
    }
}

#[test]
fn a_solid_shades_the_ground_by_what_it_takes_of_the_sun() {
    if gpu_is_skipped() {
        return;
    }

    let half = 0.5;
    let left = Vec3::new(0.9, 0.6, 0.3);

    let block = block(
        half,
        Vec3::Y * 3.0,
        glass(
            1.5,
            Inside::Filled {
                left,
                after_metres: 1.0,
            },
        ),
    );
    let noon = Sky {
        toward_the_sun: Vec3::Y,
        ..Sky::default()
    };
    let view = held(
        DVec3::new(0.0, 1.0, 0.0),
        Vec3::NEG_Y,
        Vec3::Z,
        Exposure::Held { stops: 14.0 },
    );
    let effort = Effort {
        bounces: 0,
        ..Effort::REFERENCE
    };

    let bare = mean_nits(&Lit::of(&[floor(0.5)]).filmed(&[], noon, effort, repeat_n(view, 32)));

    let mut lit = Lit::of(&[floor(0.5)].into_iter().chain(block).collect::<Vec<_>>());

    let shaded = mean_nits(&lit.filmed(&[], noon, effort, repeat_n(view, 32)));
    let wanted = bare * left * 0.96 * 0.96;

    assert!(
        ((shaded - wanted) / wanted).abs().max_element() < 0.02,
        "{shaded} against {wanted}"
    );

    lit.heard_nothing();
}
