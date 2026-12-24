use std::iter::repeat_n;

use glam::{DVec3, Mat3, Vec3};
use laurus_core::{Besides, Corner, Grid};
use laurus_platform::Size;
use laurus_render::{
    Effort, Exposure, Finish, Lamp, Lit as Lighting, Loader, Material, MeshId, PicturedSky,
    PicturedSun, Placing, Placings, Seeping, Shape, Sky, Stillness, Textured, View,
};

use self::by_hand::{Stuff, field_across, from_an_edge};
use crate::{
    gpu_is_skipped,
    lighting::{
        Chamber, Lit, NIGHT, NO_STOPS, Square, floor, held, loaded, matt, mean_nits, near, walked,
    },
    pictured::{ball, sky_of},
};

mod by_hand;

const NITS: f32 = 3.0;
const SETTLED: usize = 64;
const ACROSS: usize = 48;
const BITS_OF_A_PART: u32 = 32;
const LARGE_ENOUGH_TO_LACK_LIGHT_BY_CELLS: Size = Size {
    width: 640,
    height: 360,
};
const RASTERIZED: Effort = Effort {
    lit: Lighting::Rasterized,
    ..Effort::REFERENCE
};
const PLAYED_AND_RASTERIZED: Effort = Effort {
    lit: Lighting::Rasterized,
    ..Effort::LIVE
};
const EVERY_WAY: [Effort; 4] = [
    Effort::REFERENCE,
    Effort::LIVE,
    RASTERIZED,
    PLAYED_AND_RASTERIZED,
];

fn seeping(share: f32, metres: Vec3, forward: f32) -> Option<Seeping> {
    let alone = |factor| Textured {
        factor,
        texture: None,
    };

    Some(Seeping {
        metres: Textured {
            factor: metres,
            texture: None,
        },
        share: alone(share),
        forward: alone(forward),
        ..Seeping::default()
    })
}

fn stuff(reflects: Vec3, share: f32, metres: Vec3, forward: f32) -> Material {
    Material {
        colour: Textured {
            factor: reflects.extend(1.0).to_array(),
            texture: None,
        },
        seeps: seeping(share, metres, forward),
        ..matt(1.0, 0.0)
    }
}

fn boxed(loader: &mut Loader, halves: Vec3, material: &Material) -> MeshId {
    let corners: Vec<Corner> = [Vec3::X, Vec3::Y, Vec3::Z]
        .into_iter()
        .flat_map(|axis| [axis, -axis])
        .flat_map(|outward| {
            let right = outward.any_orthonormal_vector();
            let up = outward.cross(right);

            [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| Corner {
                position: ((outward + right * x + up * y) * halves).to_array(),
                normal: outward.to_array(),
                tangent: right.extend(1.0).to_array(),
                at: [x * 0.5 + 0.5, y * 0.5 + 0.5],
            })
        })
        .collect();
    let indices: Vec<u32> = (0..6)
        .flat_map(|side| [0, 1, 2, 0, 2, 3].map(|corner| side * 4 + corner))
        .collect();
    let grid = Grid::around(corners.iter().map(|corner| corner.position)).expect("a grid");

    let packed: Vec<u8> = corners
        .iter()
        .flat_map(|corner| grid.packed(corner))
        .collect();
    let material = loader.material(material).expect("a material");

    loader
        .mesh(&Shape {
            grid,
            corners: &packed,
            indices: &indices,
            material,
            holds: &[],
            besides: Besides::NOTHING,
            morphs: &[],
        })
        .expect("a box")
}

fn stood(placed: impl IntoIterator<Item = (MeshId, Vec3, u64)>) -> Placings {
    placed
        .into_iter()
        .zip(0..)
        .map(|((mesh, at, thing), part)| Placing {
            whose: thing << BITS_OF_A_PART | part,
            mesh,
            turned: Mat3::IDENTITY,
            at: at.as_dvec3(),
            pose: None,
            stillness: Stillness::Moves,
        })
        .collect()
}

fn things(load: impl FnOnce(&mut Loader) -> Vec<(MeshId, Vec3)>) -> Lit {
    let mut placed = Vec::new();

    let mut lit = Lit::with(|loader| {
        placed = load(loader);

        placed.clone()
    });

    lit.placings = stood(
        placed
            .into_iter()
            .zip(0..)
            .map(|((mesh, at), thing)| (mesh, at, thing)),
    );

    lit
}

fn white(share: f32, metres: Vec3, forward: f32) -> Material {
    stuff(Vec3::ONE, share, metres, forward)
}

fn whites() -> [(Material, Vec3); 9] {
    let flat = |thick: f32| Vec3::new(1.0, 1.0, thick);

    [
        (white(1.0, Vec3::splat(0.1), 0.0), Vec3::ONE),
        (white(1.0, Vec3::splat(0.1), 0.0), flat(0.05)),
        (white(1.0, Vec3::new(0.3, 0.1, 0.02), 0.0), flat(0.05)),
        (white(0.5, Vec3::splat(0.01), 0.5), flat(0.2)),
        (white(1.0, Vec3::splat(0.03), 0.8), flat(0.01)),
        (white(0.8, Vec3::splat(0.05), -0.6), flat(0.1)),
        (white(1.0, Vec3::splat(1e-3), 0.0), flat(0.05)),
        (white(1.0, Vec3::splat(1e-6), 0.0), Vec3::ONE),
        (white(0.7, Vec3::splat(10.0), 0.0), flat(0.05)),
    ]
}

fn straight_on() -> View {
    held(DVec3::Z * 4.0, Vec3::NEG_Z, Vec3::Y, NO_STOPS)
}

#[test]
fn a_white_stuff_cannot_be_told_from_an_even_glow_however_far_light_goes_in_it() {
    if gpu_is_skipped() {
        return;
    }

    let room = Chamber {
        half: 40.0,
        material: matt(0.0, NITS),
    };

    let strays = whites()
        .into_iter()
        .enumerate()
        .flat_map(|(which, (material, halves))| {
            let mut lit = things(|loader| {
                let mut placed = vec![(boxed(loader, halves, &material), Vec3::ZERO)];

                placed.extend(
                    room.squares()
                        .iter()
                        .map(|square| (loaded(loader, square), square.centre)),
                );

                placed
            });

            let strays = [
                ("traced to the end", Effort::REFERENCE, 0.0, 0.002),
                ("played still", Effort::LIVE, 0.0, 0.02),
                ("played walked", Effort::LIVE, 0.005, 0.03),
            ]
            .map(|(how, effort, step, within)| {
                let views = walked(straight_on(), DVec3::X * step, SETTLED as u32);

                (
                    how,
                    mean_nits(&lit.filmed(&[], NIGHT, effort, views)),
                    within,
                )
            })
            .into_iter()
            .filter(|(_, found, within)| !near(*found, NITS, *within))
            .map(|(how, found, _)| format!("stuff {which}, {how}: {}", found / NITS))
            .collect::<Vec<_>>();

            lit.heard_nothing();

            strays
        })
        .collect::<Vec<_>>();

    assert!(strays.is_empty(), "{}", strays.join("\n"));
}

#[test]
fn a_white_stuff_is_as_bright_by_raster_as_the_even_sky_it_stands_under() {
    if gpu_is_skipped() {
        return;
    }

    let strays = whites()
        .into_iter()
        .enumerate()
        .flat_map(|(which, (material, halves))| {
            let mut lit = things(|loader| vec![(boxed(loader, halves, &material), Vec3::ZERO)]);

            let sky = sky_of(&mut lit, |_| Vec3::ONE);

            let strays = EVERY_WAY
                .map(|effort| {
                    let views = repeat_n(straight_on(), SETTLED);

                    (effort, mean_nits(&lit.filmed(&[], sky, effort, views)))
                })
                .into_iter()
                .filter(|(_, found)| !near(*found, NITS, 0.02))
                .map(|(effort, found)| format!("stuff {which}, {effort:?}: {}", found / NITS))
                .collect::<Vec<_>>();

            lit.heard_nothing();

            strays
        })
        .collect::<Vec<_>>();

    assert!(strays.is_empty(), "{}", strays.join("\n"));
}

fn far_lamp(from: f64) -> Lamp {
    Lamp {
        at: DVec3::Z * from,
        toward: Vec3::NEG_Z * from.signum() as f32,
        candela: Vec3::splat(20_000.0),
        radius: 0.001,
        cone: None,
        pattern: None,
    }
}

fn in_the_sun(lit: &mut Lit) -> Sky {
    let unlit = sky_of(lit, |_| Vec3::ZERO);

    Sky {
        picture: unlit.picture.map(|shown| PicturedSky {
            sun: Some(PicturedSun {
                toward: Vec3::Z,
                lux: Vec3::splat(6.0),
                angle_across: 0.001,
            }),
            ..shown
        }),
        ..unlit
    }
}

fn by_columns(light: &[[f32; 4]]) -> Vec<Vec3> {
    (0..ACROSS)
        .map(|column| {
            light
                .iter()
                .skip(column)
                .step_by(ACROSS)
                .map(|[red, green, blue, _]| Vec3::new(*red, *green, *blue))
                .sum()
        })
        .collect()
}

#[test]
fn light_about_the_edge_of_a_shadow_goes_as_far_as_worked_out_by_hand() {
    if gpu_is_skipped() {
        return;
    }

    let reflects = Vec3::new(0.85, 0.6, 0.3);

    let mut strays = Vec::new();

    for (metres, forward) in [
        (Vec3::new(0.06, 0.04, 0.02), 0.0),
        (Vec3::new(0.02, 0.05, 0.08), 0.6),
    ] {
        let half = f64::from(metres.max_element()) * 5.0;
        let away = 1.0;

        let view = View {
            vertical_field: field_across(half, away),
            ..held(DVec3::Z * (1.0 + away), Vec3::NEG_Z, Vec3::Y, NO_STOPS)
        };

        let seen = |is_shadowed: bool| {
            let mut lit = things(|loader| {
                let material = stuff(reflects, 1.0, metres, forward);
                let mut placed = vec![(
                    boxed(loader, Vec3::splat(4.0), &material),
                    Vec3::NEG_Z * 3.0,
                )];

                if is_shadowed {
                    let card = Square {
                        centre: Vec3::new(-6.0, 0.0, 3.0),
                        right: Vec3::X * 6.0,
                        up: Vec3::Y * 6.0,
                        material: matt(0.0, 0.0),
                    };

                    placed.push((loaded(loader, &card), card.centre));
                }

                placed
            });

            let sky = in_the_sun(&mut lit);

            let found = EVERY_WAY
                .map(|effort| by_columns(&lit.filmed(&[], sky, effort, repeat_n(view, 200))));

            lit.heard_nothing();

            found
        };

        let whole = seen(false);
        let shadowed = seen(true);

        for colour in 0..3 {
            let by_hand = Stuff {
                gives_back: f64::from(reflects[colour]),
                metres: f64::from(metres[colour]),
                forward: f64::from(forward),
            };

            let emerged = by_hand.emerged(200_000);

            assert!(
                (0..ACROSS).all(|column| {
                    let past = from_an_edge(half, ACROSS, column);

                    (by_hand.by_its_profile(past) - emerged.past_the_edge(past)).abs() < 0.04
                }),
                "the profile is another than what is worked out by hand"
            );

            for column in (1..ACROSS).step_by(3) {
                let past = from_an_edge(half, ACROSS, column);
                let wanted = emerged.past_the_edge(past);
                let is_near = past.abs() < half * 4.0 / ACROSS as f64;

                for (way, effort) in EVERY_WAY.into_iter().enumerate() {
                    let found =
                        f64::from(shadowed[way][column][colour] / whole[way][column][colour]);
                    let (wanted, within) = match (effort.lit, effort.reconstructed) {
                        (Lighting::Traced, false) => (wanted, 0.02),
                        (Lighting::Traced, true) if is_near => (wanted, 0.15),
                        (Lighting::Traced, true) => (wanted, 0.06),

                        (Lighting::Rasterized, _) => {
                            let within = if is_near { 0.05 } else { 0.03 };

                            (by_hand.by_its_profile(past), within)
                        }
                    };

                    if (found - wanted).abs() > within {
                        strays.push(format!(
                            "colour {colour}, {past} m past the edge, {effort:?}: {found} against \
                             {wanted}"
                        ));
                    }
                }
            }
        }
    }

    assert!(strays.is_empty(), "{}", strays.join("\n"));
}

#[test]
fn what_is_lit_from_behind_shows_it_where_it_is_thin_and_the_colour_that_goes_farthest_longest() {
    if gpu_is_skipped() {
        return;
    }

    let material = stuff(
        Vec3::new(0.9, 0.8, 0.7),
        1.0,
        Vec3::new(0.05, 0.02, 0.01),
        0.0,
    );

    for effort in EVERY_WAY {
        let through = [0.005, 0.02, 0.06, 0.15].map(|half| {
            let mut lit = things(|loader| {
                let halves = Vec3::new(1.0, 1.0, half);

                vec![(boxed(loader, halves, &material), Vec3::ZERO)]
            });

            let views = repeat_n(straight_on(), 200);
            let found = mean_nits(&lit.filmed(&[far_lamp(-60.0)], NIGHT, effort, views));

            lit.heard_nothing();

            found
        });

        for pair in through.windows(2) {
            assert!(pair[1].cmplt(pair[0]).all(), "{through:?}, {effort:?}");
            assert!(
                pair[1].x / pair[1].y > pair[0].x / pair[0].y
                    && pair[1].y / pair[1].z > pair[0].y / pair[0].z,
                "{through:?}, {effort:?}"
            );
        }
    }
}

#[test]
fn a_lamp_close_behind_a_thick_piece_leaves_no_hole_in_it_as_one_walks() {
    if gpu_is_skipped() {
        return;
    }

    let halves = Vec3::new(0.2, 0.15, 0.04);
    let material = stuff(
        Vec3::new(0.95, 0.9, 0.8),
        1.0,
        Vec3::new(0.005, 0.004, 0.003),
        0.0,
    );
    let lamp = Lamp {
        at: DVec3::new(0.05, 0.02, -0.12),
        candela: Vec3::splat(40.0),
        radius: 0.02,
        ..far_lamp(-1.0)
    };

    let mut lit = things(|loader| {
        let ground = loaded(loader, &floor(0.5));

        vec![
            (boxed(loader, halves, &material), Vec3::ZERO),
            (ground, Vec3::NEG_Y * halves.y),
        ]
    });

    lit.size = LARGE_ENOUGH_TO_LACK_LIGHT_BY_CELLS;

    let standing = View {
        vertical_field: 0.45,
        exposure: Exposure::Metered { brighter: 0.0 },
        ..held(DVec3::Z, Vec3::NEG_Z, Vec3::Y, NO_STOPS)
    };
    let step = DVec3::X * 0.0008;

    let views: Vec<View> = walked(standing, step, 256).collect();
    let last = *views.last().expect("a view");

    let settled = lit.filmed(&[lamp], NIGHT, Effort::REFERENCE, repeat_n(last, 256));
    let played = lit.filmed(&[lamp], NIGHT, Effort::LIVE, views);

    let darkened = settled
        .iter()
        .zip(&played)
        .enumerate()
        .filter(|(_, ([settled, ..], [played, ..]))| played * 20.0 < *settled)
        .count();

    assert!(darkened < settled.len() / 500, "{darkened} dark pixels");

    lit.heard_nothing();
}

#[test]
fn light_never_seeps_out_of_one_thing_into_another_that_touches_it() {
    if gpu_is_skipped() {
        return;
    }

    const COLUMNS_IN_THE_SHADOW: usize = 22;

    let seeps = stuff(Vec3::new(0.9, 0.7, 0.5), 1.0, Vec3::splat(0.05), 0.0);
    let half = Vec3::splat(0.5);
    let card = Square {
        centre: Vec3::new(-6.0, 0.0, 3.0),
        right: Vec3::X * 6.0,
        up: Vec3::Y * 6.0,
        material: matt(0.0, 0.0),
    };
    let view = View {
        vertical_field: field_across(0.15, 1.5),
        ..held(DVec3::Z * 2.0, Vec3::NEG_Z, Vec3::Y, NO_STOPS)
    };

    let seen = |boxes: &[(Vec3, Vec3, Material)], effort: Effort| {
        let mut lit = things(|loader| {
            let mut placed: Vec<_> = boxes
                .iter()
                .map(|(at, halves, material)| (boxed(loader, *halves, material), *at))
                .collect();

            placed.push((loaded(loader, &card), card.centre));

            placed
        });

        let sky = in_the_sun(&mut lit);

        let found = by_columns(&lit.filmed(&[], sky, effort, repeat_n(view, 48)));

        lit.heard_nothing();

        found[..COLUMNS_IN_THE_SHADOW]
            .iter()
            .fold(Vec3::ZERO, |sum, column| sum + *column / ACROSS as f32)
            / COLUMNS_IN_THE_SHADOW as f32
    };

    for effort in EVERY_WAY {
        let shadowed = (Vec3::X * -0.5, half, seeps);
        let beside_a_lit_one = seen(&[shadowed, (Vec3::X * 0.5, half, seeps)], effort);
        let beside_a_black_one = seen(&[shadowed, (Vec3::X * 0.5, half, matt(0.0, 0.0))], effort);
        let of_one_thing = seen(&[(Vec3::ZERO, Vec3::new(1.0, 0.5, 0.5), seeps)], effort);

        assert!(
            of_one_thing.min_element() > 0.02,
            "{of_one_thing}, {effort:?}"
        );
        assert!(
            (beside_a_lit_one - beside_a_black_one).abs().max_element()
                < of_one_thing.min_element() * 0.02,
            "{beside_a_lit_one} against {beside_a_black_one}, {effort:?}"
        );
    }
}

#[test]
fn light_that_goes_no_farther_than_a_grain_leaves_as_from_a_plain_surface() {
    if gpu_is_skipped() {
        return;
    }

    let reflects = Vec3::new(0.8, 0.4, 0.2);

    let seen = |material: Material| {
        let mut lit = things(|loader| vec![(ball(loader, material), Vec3::ZERO)]);

        let lamp = Lamp {
            at: DVec3::new(30.0, 20.0, 50.0),
            ..far_lamp(60.0)
        };
        let view = View {
            vertical_field: 0.6,
            ..straight_on()
        };

        let found = EVERY_WAY
            .map(|effort| mean_nits(&lit.filmed(&[lamp], NIGHT, effort, repeat_n(view, 200))));

        lit.heard_nothing();

        found
    };

    let plain = seen(Material {
        seeps: None,
        coat: None,
        grain: None,
        ..stuff(reflects, 0.0, Vec3::ZERO, 0.0)
    });

    for metres in [1e-6, 1e-3, 4e-3] {
        let seeping = seen(stuff(reflects, 1.0, Vec3::splat(metres), 0.0));

        for ((plain, seeping), effort) in plain.into_iter().zip(seeping).zip(EVERY_WAY) {
            assert!(
                (plain - seeping).abs().max_element() < plain.max_element() * 0.02,
                "{seeping} against {plain} at {metres} m, {effort:?}"
            );
        }
    }
}

#[test]
fn light_leaves_an_open_sheet_as_it_would_what_has_no_far_side() {
    if gpu_is_skipped() {
        return;
    }

    let reflects = Vec3::new(0.9, 0.6, 0.3);
    let metres = Vec3::splat(0.02);

    let seen = |is_open: bool| {
        let mut lit = things(|loader| {
            let material = stuff(reflects, 1.0, metres, 0.0);

            vec![if is_open {
                let square = Square {
                    centre: Vec3::Z,
                    right: Vec3::X,
                    up: Vec3::Y,
                    material,
                };

                (loaded(loader, &square), square.centre)
            } else {
                (boxed(loader, Vec3::ONE, &material), Vec3::ZERO)
            }]
        });

        let found = EVERY_WAY.map(|effort| {
            let views = repeat_n(straight_on(), 100);

            mean_nits(&lit.filmed(&[far_lamp(60.0)], NIGHT, effort, views))
        });

        lit.heard_nothing();

        found
    };

    for ((open, closed), effort) in seen(true).into_iter().zip(seen(false)).zip(EVERY_WAY) {
        assert!(
            (open - closed).abs().max_element() < closed.max_element() * 0.05,
            "{open} against {closed}, {effort:?}"
        );
    }
}

#[test]
fn what_seeps_is_in_a_mirror_as_it_is_seen_straight() {
    if gpu_is_skipped() {
        return;
    }

    let mirror = Square {
        centre: Vec3::new(0.0, 0.0, 4.0),
        right: Vec3::NEG_X * 0.5,
        up: Vec3::Y * 0.5,
        material: Material {
            finish: Finish::MetalAndRoughness {
                metalness: 1.0,
                roughness: 0.0,
                texture: None,
            },
            ..matt(1.0, 0.0)
        },
    };

    let material = stuff(
        Vec3::new(0.9, 0.8, 0.7),
        0.9,
        Vec3::new(0.05, 0.02, 0.01),
        0.3,
    );

    let seen = |view: View, squares: &[Square], effort: Effort| {
        let mut lit = things(|loader| {
            let halves = Vec3::new(1.0, 1.0, 0.03);
            let mut placed = vec![(boxed(loader, halves, &material), Vec3::ZERO)];

            placed.extend(
                squares
                    .iter()
                    .map(|square| (loaded(loader, square), square.centre)),
            );

            placed
        });

        let light = mean_nits(&lit.filmed(&[far_lamp(-60.0)], NIGHT, effort, repeat_n(view, 200)));

        lit.heard_nothing();

        light
    };

    for (effort, within) in [(Effort::REFERENCE, 0.01), (Effort::LIVE, 0.12)] {
        let straight = seen(
            held(DVec3::Z * 6.0, Vec3::NEG_Z, Vec3::Y, NO_STOPS),
            &[],
            effort,
        );
        let mirrored = seen(
            held(DVec3::Z * 2.0, Vec3::Z, Vec3::Y, NO_STOPS),
            &[mirror],
            effort,
        );

        assert!(straight.min_element() > 0.01, "{straight}");
        assert!(
            (straight - mirrored).abs().max_element() < straight.max_element() * within,
            "{mirrored} in a mirror against {straight}, {effort:?}"
        );
    }
}

#[test]
fn what_nothing_seeps_in_is_the_same_to_the_bit_and_to_a_rounding_where_another_lets_it() {
    if gpu_is_skipped() {
        return;
    }

    const MOST_ANOTHER_PROGRAM_ROUNDS: f32 = 1e-6;

    let seen_with = |below: Material, seeps: Option<Seeping>, effort: Effort| {
        let mut lit = things(|loader| {
            let says = |material: Material| Material { seeps, ..material };
            let floor = Square {
                material: says(matt(0.6, 0.0)),
                ..floor(0.6)
            };
            let below = Square {
                centre: Vec3::NEG_Y * 200.0,
                material: below,
                ..floor
            };

            let mut placed = vec![(
                boxed(loader, Vec3::splat(0.3), &says(matt(0.8, 0.0))),
                Vec3::Y * 0.4,
            )];

            placed.extend([floor, below].map(|square| (loaded(loader, &square), square.centre)));

            placed
        });

        let view = View {
            vertical_field: 0.8,
            ..held(
                DVec3::new(0.0, 1.0, 2.0),
                Vec3::new(0.0, -0.4, -1.0),
                Vec3::Y,
                NO_STOPS,
            )
        };
        let lamp = Lamp {
            at: DVec3::new(10.0, 30.0, 20.0),
            ..far_lamp(60.0)
        };

        let light = lit.filmed(&[lamp], NIGHT, effort, repeat_n(view, 24));

        lit.heard_nothing();

        light
    };
    let to_the_bit = |light: &[[f32; 4]]| {
        light
            .iter()
            .map(|pixel| pixel.map(f32::to_bits))
            .collect::<Vec<_>>()
    };

    for effort in EVERY_WAY {
        let plain = matt(1.0, 0.0);

        let without = seen_with(plain, None, effort);
        let of_no_share = seen_with(plain, seeping(0.0, Vec3::splat(0.1), 0.5), effort);
        let beside_one = seen_with(white(1.0, Vec3::splat(0.1), 0.0), None, effort);

        let off = without
            .iter()
            .flatten()
            .zip(beside_one.iter().flatten())
            .map(|(without, beside)| (without - beside).abs() / without.max(NITS * 1e-3))
            .fold(0.0, f32::max);

        assert!(
            to_the_bit(&without) == to_the_bit(&of_no_share),
            "by {effort:?}"
        );
        assert!(off < MOST_ANOTHER_PROGRAM_ROUNDS, "{off} by {effort:?}");
    }
}

#[test]
fn what_seeps_is_put_on_and_taken_off_with_the_materials_that_say_it() {
    if gpu_is_skipped() {
        return;
    }

    let materials = [
        matt(0.5, 0.0),
        stuff(Vec3::splat(0.5), 0.5, Vec3::splat(0.1), 0.0),
        stuff(Vec3::splat(0.5), 1.0, Vec3::splat(0.02), 0.0),
    ];
    let halves = Vec3::new(1.0, 1.0, 0.03);
    let looked_at =
        |lit: &mut Lit| lit.nits(&[far_lamp(-60.0), far_lamp(60.0)], NIGHT, straight_on(), 1);

    let wanted = materials.map(|material| {
        looked_at(&mut things(|loader| {
            vec![(boxed(loader, halves, &material), Vec3::ZERO)]
        }))
    });

    let mut lit = Lit::of(&[]);

    let mut loader = lit.world.loader();

    let own = boxed(&mut loader, halves, &materials[0]);
    let parcel = loader.parcel().expect("a parcel");
    let parcel = lit.world.take_in(parcel).expect("it is taken in");

    lit.placings = stood([(own, Vec3::ZERO, 0)]);

    let redressed = [0, 1, 2, 0, 2, 0].map(|worn| {
        lit.world
            .redress(parcel, &[materials[worn]])
            .expect("it is redressed");

        looked_at(&mut lit)
    });

    assert_eq!(redressed, [0, 1, 2, 0, 2, 0].map(|worn| wanted[worn]));

    lit.world.let_go(parcel);
    lit.heard_nothing();
}

#[test]
fn what_is_round_gives_back_as_much_more_than_what_is_flat_as_worked_out_by_hand() {
    if gpu_is_skipped() {
        return;
    }

    let room = Chamber {
        half: 40.0,
        material: matt(0.0, NITS),
    };
    let reflects = Vec3::new(0.9, 0.6, 0.2);

    for metres in [0.01, 0.03, 0.1] {
        let material = stuff(reflects, 1.0, Vec3::splat(metres), 0.0);
        let mut lit = things(|loader| {
            let mut placed = vec![(ball(loader, material), Vec3::ZERO)];

            placed.extend(
                room.squares()
                    .iter()
                    .map(|square| (loaded(loader, square), square.centre)),
            );

            placed
        });

        let by_hand = reflects.to_array().map(|gives_back| {
            Stuff {
                gives_back: f64::from(gives_back),
                metres: f64::from(metres),
                forward: 0.0,
            }
            .given_back_by_a_ball(100_000)
        });

        for effort in [Effort::REFERENCE, Effort::LIVE] {
            let views = repeat_n(straight_on(), SETTLED);
            let found = mean_nits(&lit.filmed(&[], NIGHT, effort, views)) / NITS;

            assert!(
                found
                    .to_array()
                    .into_iter()
                    .zip(by_hand)
                    .all(|(found, wanted)| (f64::from(found) - wanted).abs() < 0.04),
                "{found} against {by_hand:?} at {metres} m, {effort:?}"
            );
        }

        lit.heard_nothing();
    }
}
