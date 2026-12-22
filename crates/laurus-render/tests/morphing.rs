use std::{f32::consts::TAU, iter::repeat_n, sync::Arc};

use glam::{Affine3A, DVec3, Mat3, Vec3};
use laurus_core::{Corner, Hold, Morph, Shift};
use laurus_render::{Effort, Finish, Lit, Material, MeshId, Placing, Pose, Textured};

use crate::{
    gpu_is_skipped,
    posing::{
        AHEAD, Stage, Strip, apart, bent, brightness, loaded, morphed, painted, placed, rows_of,
        strip,
    },
};

const TILTED_TO_SHOW: f32 = 0.35;

fn mirror() -> Material {
    Material {
        colour: Textured {
            factor: [0.95, 0.95, 0.95, 1.0],
            texture: None,
        },
        finish: Finish::MetalAndRoughness {
            metalness: 1.0,
            roughness: 0.0,
            texture: None,
        },
        ..Material::default()
    }
}

fn shapes() -> [Vec<(u32, Shift)>; 3] {
    let of = |shift: fn(Vec3) -> Shift| {
        (0..)
            .zip(strip().corners)
            .map(|(number, corner)| (number, shift(corner.position.into())))
            .collect::<Vec<_>>()
    };

    [
        of(|at| Shift {
            place: [0.0, at.x * 0.7, 0.4 * (1.0 - at.x * at.x)],
            normal: [at.x * 0.8, 0.0, 0.0],
            turn: 0.4,
        }),
        of(|at| Shift {
            place: [0.0, if at.x > 0.0 { at.y * 1.2 } else { 0.0 }, 0.0],
            ..Shift::default()
        }),
        of(|_| Shift {
            place: [0.0, 9.0, 0.0],
            ..Shift::default()
        }),
    ]
}

fn morphs() -> [Morph; 3] {
    shapes().map(|shifts| Morph::of(&shifts))
}

fn in_the_shape(weights: [f32; 3]) -> Strip {
    let still = strip();
    let shapes = shapes();

    let corners = still
        .corners
        .iter()
        .enumerate()
        .map(|(index, corner)| {
            shapes
                .iter()
                .zip(weights)
                .fold(Shift::default(), |all, (shifts, weight)| {
                    all.and(&shifts[index].1, weight)
                })
                .moves(corner)
        })
        .collect::<Vec<Corner>>();

    Strip { corners, ..still }
}

fn unheld(strip: Strip) -> Strip {
    Strip {
        holds: Vec::new(),
        ..strip
    }
}

fn before_a_wall_and_over_a_mirror(
    placing: Placing,
    still: MeshId,
    mirror: MeshId,
) -> Vec<Placing> {
    vec![
        placing,
        Placing {
            whose: 8,
            turned: Mat3::from_diagonal(Vec3::new(4.0, 6.0, 1.0)),
            ..placed(still, AHEAD + DVec3::NEG_Z * 1.5, None)
        },
        Placing {
            whose: 9,
            turned: Mat3::from_rotation_x(TILTED_TO_SHOW - std::f32::consts::FRAC_PI_2)
                * Mat3::from_diagonal(Vec3::new(2.0, 1.5, 1.0)),
            ..placed(mirror, AHEAD + DVec3::new(0.0, -1.2, 0.6), None)
        },
    ]
}

#[test]
fn a_morphed_mesh_is_lit_shadowed_and_mirrored_as_one_made_in_that_shape() {
    if gpu_is_skipped() {
        return;
    }

    const WEIGHTS: [f32; 3] = [0.8, -0.5, 0.0];

    let joints = [
        Affine3A::from_rotation_x(0.2),
        Affine3A::from_translation(Vec3::new(0.1, 0.2, 0.3)) * Affine3A::from_rotation_y(-0.5),
    ];
    let shaped = unheld(in_the_shape(WEIGHTS));
    let shaped_and_bent = bent(&in_the_shape(WEIGHTS), &joints);

    let (mut stage, [alone, held, made, made_and_bent, still, glass]) = Stage::with(|loader| {
        [
            morphed(loader, &unheld(strip()), &morphs(), &painted()),
            morphed(loader, &strip(), &morphs(), &painted()),
            loaded(loader, &shaped),
            loaded(loader, &shaped_and_bent),
            loaded(loader, &unheld(strip())),
            morphed(loader, &unheld(strip()), &[], &mirror()),
        ]
    });

    let mut filmed = |lit: Lit, placing: Placing| {
        let frames = if lit == Lit::Traced { 48 } else { 3 };

        stage.filmed(
            Effort {
                lit,
                ..Effort::REFERENCE
            },
            &repeat_n(
                before_a_wall_and_over_a_mirror(placing, still, glass),
                frames,
            )
            .collect::<Vec<_>>(),
        )
    };

    let bends = Pose::of(joints.iter().map(rows_of));

    for (morphs, made, pose) in [(alone, made, Pose::of([])), (held, made_and_bent, bends)] {
        for lit in [Lit::Traced, Lit::Rasterized] {
            let of_the_morphed = filmed(
                lit,
                placed(morphs, AHEAD, Some(pose.clone().weighed(WEIGHTS))),
            );
            let of_the_made = filmed(lit, placed(made, AHEAD, None));
            let of_the_unweighed = filmed(lit, placed(morphs, AHEAD, Some(pose.clone())));

            let bright = brightness(&of_the_made);
            let off = apart(&of_the_morphed, &of_the_made);
            let unlike = apart(&of_the_unweighed, &of_the_made);

            assert!(bright > 0.1, "{bright}");
            assert!(off < bright * 0.03, "{lit:?} {off} of {bright}");
            assert!(unlike > bright * 0.1, "{lit:?} {unlike} of {bright}");
        }
    }

    assert_eq!(stage.gpu.complaints().heard, 0);
}

#[test]
fn what_a_weight_moves_is_followed_as_what_its_place_moves_is() {
    if gpu_is_skipped() {
        return;
    }

    let mut wide = unheld(strip());

    for aside in [-6.0, 6.0] {
        let first = wide.corners.len() as u32;

        for (x, y) in [(0.0, 0.0), (0.1, 0.0), (0.0, 0.1)] {
            wide.corners.push(Corner {
                position: [aside + x, y, 0.0],
                ..wide.corners[0]
            });
        }

        wide.indices.extend([first, first + 1, first + 2]);
    }

    let slides: Vec<(u32, Shift)> = (0..strip().corners.len() as u32)
        .map(|corner| {
            (
                corner,
                Shift {
                    place: [1.0, 0.0, 0.0],
                    ..Shift::default()
                },
            )
        })
        .collect();

    let (mut stage, mesh) =
        Stage::with(|loader| morphed(loader, &wide, &[Morph::of(&slides)], &painted()));
    let aside = |frame: u32| (frame.min(28) as f32 * 0.3).sin() * 0.6;

    for frames in [24, 40] {
        let of_the_weighed = stage.filmed(
            Effort::LIVE,
            &(0..frames)
                .map(|frame| {
                    vec![placed(
                        mesh,
                        AHEAD,
                        Some(Pose::of([]).weighed([aside(frame)])),
                    )]
                })
                .collect::<Vec<_>>(),
        );
        let of_the_carried = stage.filmed(
            Effort::LIVE,
            &(0..frames)
                .map(|frame| {
                    let to = AHEAD + DVec3::X * f64::from(aside(frame));

                    vec![placed(mesh, to, None)]
                })
                .collect::<Vec<_>>(),
        );

        let bright = brightness(&of_the_carried);
        let off = apart(&of_the_weighed, &of_the_carried);

        assert!(bright > 0.1, "{bright}");
        assert!(off < bright * 0.05, "{off} of {bright} after {frames}");
    }

    assert_eq!(stage.gpu.complaints().heard, 0);
}

#[test]
fn a_morph_of_corners_its_mesh_does_not_have_is_refused() {
    if gpu_is_skipped() {
        return;
    }

    let strip = strip();
    let corners = strip.corners.len();
    let past_the_end = Morph::of(&[(
        corners as u32,
        Shift {
            place: [1.0; 3],
            ..Shift::default()
        },
    )]);

    let (_, refused) = Stage::with(|loader| {
        let material = loader.material(&painted()).expect("a material");
        let grid = laurus_core::Grid::around(strip.corners.iter().map(|corner| corner.position))
            .expect("a grid");
        let packed: Vec<u8> = strip
            .corners
            .iter()
            .flat_map(|corner| grid.packed(corner))
            .collect();
        let holds: Vec<u8> = strip.holds.iter().flat_map(Hold::packed).collect();

        loader
            .mesh(&laurus_render::Shape {
                grid,
                corners: &packed,
                indices: &strip.indices,
                material,
                holds: &holds,
                besides: laurus_core::Besides::NOTHING,
                morphs: &[past_the_end],
            })
            .err()
    });

    assert!(matches!(
        refused,
        Some(laurus_render::Error::MorphOfAnotherMesh { morph: 0, corners: held }) if held == corners
    ));
}

fn tube(rows: u32, sides: u32) -> Strip {
    let corners = |row: u32| {
        (0..sides).map(move |side| {
            let (z, x) = (side as f32 / sides as f32 * TAU).sin_cos();
            let along = row as f32 / rows as f32;

            (
                Corner {
                    position: [along * 2.0 - 1.0, x * 0.4, z * 0.4],
                    normal: [0.0, x, z],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    at: [0.0; 2],
                },
                Hold::strongest([(0, 1.0 - along), (1, along)]),
            )
        })
    };
    let (corners, holds) = (0..=rows).flat_map(corners).unzip();

    Strip {
        corners,
        holds,
        indices: (0..rows)
            .flat_map(|row| (0..sides).map(move |side| [row, side]))
            .flat_map(|[row, side]| {
                let next = (side + 1) % sides;

                [
                    [row, side],
                    [row, next],
                    [row + 1, next],
                    [row, side],
                    [row + 1, next],
                    [row + 1, side],
                ]
            })
            .map(|[row, side]| row * sides + side)
            .collect(),
    }
}

#[test]
fn a_tube_twisted_between_two_joints_stays_as_thick_as_it_was_where_its_volume_is_kept() {
    if gpu_is_skipped() {
        return;
    }

    let (mut stage, mesh) = Stage::with(|loader| loaded(loader, &tube(16, 24)));
    let twisted = Pose::of(
        [Affine3A::IDENTITY, Affine3A::from_rotation_x(2.6)]
            .iter()
            .map(rows_of),
    );
    let pivots = Arc::from([Vec3::NEG_X, Vec3::X]);

    let mut filmed = |pose: Option<Pose>| {
        stage.filmed(
            Effort {
                lit: Lit::Rasterized,
                ..Effort::REFERENCE
            },
            &vec![vec![placed(mesh, AHEAD, pose)]; 3],
        )
    };

    let straight = filmed(None);
    let pinched = filmed(Some(twisted.clone()));
    let kept = filmed(Some(twisted.clone().keeping_volume(1.0, &pivots)));
    let half_kept = filmed(Some(twisted.keeping_volume(0.5, &pivots)));

    let bright = brightness(&straight);
    let [off, between, unlike] =
        [&kept, &half_kept, &pinched].map(|picture| apart(picture, &straight));

    assert!(bright > 0.1, "{bright}");
    assert!(off < bright * 0.05, "{off} of {bright}");
    assert!(unlike > bright * 0.15, "{unlike} of {bright}");
    assert!(
        off < between && between < unlike,
        "{off} {between} {unlike}"
    );
    assert_eq!(stage.gpu.complaints().heard, 0);
}

fn swept_into_one_column() -> (Vec<(u32, Shift)>, Strip) {
    let still = strip();

    let shifts = (0..)
        .zip(&still.corners)
        .skip(2)
        .map(|(number, corner)| {
            (
                number,
                Shift {
                    place: [1.0 - corner.position[0], 0.0, 0.0],
                    ..Shift::default()
                },
            )
        })
        .collect();
    let [near, far] = [
        &still.corners[..2],
        &still.corners[still.corners.len() - 2..],
    ];

    (
        shifts,
        Strip {
            corners: [near, far].concat(),
            holds: Vec::new(),
            indices: vec![0, 2, 3, 0, 3, 1],
        },
    )
}

fn swollen_at_one_end(tube: &Strip) -> (Vec<(u32, Shift)>, Strip) {
    let shifts: Vec<(u32, Shift)> = (0..)
        .zip(&tube.corners)
        .map(|(number, corner)| {
            let [along, up, aside] = corner.position;
            let grows = if along > 0.8 { 3.0 } else { -0.9 };

            (
                number,
                Shift {
                    place: [0.0, up * grows, aside * grows],
                    ..Shift::default()
                },
            )
        })
        .collect();

    let corners = tube
        .corners
        .iter()
        .zip(&shifts)
        .map(|(corner, (_, shift))| shift.moves(corner))
        .collect();

    (
        shifts,
        Strip {
            corners,
            ..tube.clone()
        },
    )
}

#[test]
fn what_a_glowing_mesh_lights_is_as_quiet_once_bent_as_if_it_were_made_so() {
    if gpu_is_skipped() {
        return;
    }

    const FRAMES: usize = 6;

    let glows = Material {
        nits: Textured {
            factor: Vec3::splat(400.0),
            texture: None,
        },
        ..painted()
    };
    let fine = unheld(tube(40, 80));

    for (still, (shifts, shaped)) in [
        (unheld(strip()), swept_into_one_column()),
        (fine.clone(), swollen_at_one_end(&fine)),
    ] {
        let (mut stage, [morphs, made, floor]) = Stage::with(|loader| {
            [
                morphed(loader, &still, &[Morph::of(&shifts)], &glows),
                morphed(loader, &shaped, &[], &glows),
                loaded(loader, &unheld(strip())),
            ]
        });

        let above_a_floor = |placing: Placing| {
            let lies = Mat3::from_rotation_x(-1.2);

            vec![
                Placing {
                    turned: Mat3::from_diagonal(Vec3::splat(0.3)),
                    ..placing
                },
                Placing {
                    whose: 8,
                    turned: lies * Mat3::from_diagonal(Vec3::new(3.0, 5.0, 1.0)),
                    ..placed(floor, AHEAD + DVec3::NEG_Y * 0.8, None)
                },
            ]
        };
        let mut filmed = |placing: &Placing, frames: usize| {
            stage.filmed(
                Effort::REFERENCE,
                &vec![above_a_floor(placing.clone()); frames],
            )
        };

        let bent = placed(morphs, AHEAD, Some(Pose::of([]).weighed([1.0])));
        let made = placed(made, AHEAD, None);

        let settled = filmed(&made, 400);
        let settled_bent = filmed(&bent, 400);
        let noise_of_the_made = apart(&filmed(&made, FRAMES), &settled);
        let noise_of_the_bent = apart(&filmed(&bent, FRAMES), &settled);

        let bright = brightness(&settled);
        let off = apart(&settled_bent, &settled);

        assert!(bright > 0.1, "{bright}");
        assert!(off < bright * 0.02, "{off} of {bright}");
        assert!(
            noise_of_the_bent < noise_of_the_made * 1.15,
            "{noise_of_the_bent} against {noise_of_the_made}"
        );
        assert_eq!(stage.gpu.complaints().heard, 0);
    }
}
