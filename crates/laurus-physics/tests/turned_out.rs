use std::f64::consts::{FRAC_PI_2, PI, TAU};

use bevy_ecs::{bundle::Bundle, entity::Entity};
use glam::{DVec2, DVec3, Mat3, Vec3};
use laurus_physics::{
    Body, Cast, Contour, Fluid, Form, Forms, Moving, Past, Physics, Piece, Solid, bulk_of, rests,
};
use laurus_scene::{Flat, FlatShape, Model, Place, Tilemap, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

const TURNED: [[f32; 3]; 8] = [
    [90.0, 0.0, 0.0],
    [0.0, 90.0, 0.0],
    [180.0, 0.0, 0.0],
    [35.0, 25.0, 20.0],
    [0.0, 40.0, 0.0],
    [-60.0, 0.0, -30.0],
    [150.0, -50.0, 75.0],
    [20.0, 170.0, 0.0],
];

const SIDES_LOOKED_AT_FROM: u32 = 16;
const SEEN_WITHIN: f64 = 5e-3;
const INWARD: f64 = 1e-3;
const FAR: f64 = 20.0;
const MOST_SUNK: f64 = 5e-3;
const DROPPED_FROM: f64 = 0.02;

fn flat(falls: bool) -> Yard {
    let mut yard = Yard::empty();

    yard.put((
        Whole,
        Flat {
            falls,
            ..Flat::default()
        },
    ));
    yard
}

fn turned([bearing, pitch, roll]: [f32; 3], place: Place) -> Place {
    Place {
        bearing,
        pitch,
        roll,
        ..place
    }
}

fn shaped(shape: &str, size: [f64; 3]) -> Solid {
    Solid {
        shape: shape.to_owned(),
        size,
        ..Solid::default()
    }
}

fn corners_of_a_box(size: [f64; 3]) -> Vec<DVec3> {
    (0..8)
        .map(|corner| {
            let side = [0, 1, 2].map(|axis| f64::from(corner >> axis & 1) - 0.5);

            DVec3::from(side) * DVec3::from(size)
        })
        .collect()
}

fn all_around(points: impl Fn(DVec3) -> DVec3) -> Vec<DVec3> {
    (0..=64)
        .flat_map(|up| {
            let (rises, across) = (f64::from(up) / 64.0 * PI - FRAC_PI_2).sin_cos();

            (0..128).map(move |round| {
                let (sin, cos) = (f64::from(round) / 128.0 * TAU).sin_cos();

                DVec3::new(cos * across, rises, sin * across)
            })
        })
        .map(points)
        .collect()
}

fn drawn(solid: &Solid) -> Vec<DVec3> {
    let [wide, high, _] = solid.size.map(|across| across / 2.0);

    match solid.shape.as_str() {
        "ball" => all_around(|way| way * wide),
        "capsule" => all_around(|way| way * wide + DVec3::Y * way.y.signum() * (high - wide)),
        "cylinder" => all_around(|way| {
            let around = way.with_y(0.0).normalize_or_zero() * wide;

            around.with_y(high * way.y.signum())
        }),
        _ => corners_of_a_box(solid.size),
    }
}

fn all_solids() -> Vec<Solid> {
    vec![
        slab([1.0, 0.6, 0.3]),
        slab([1.0; 3]),
        slab([0.1, 2.0, 1.4]),
        shaped("ball", [0.7; 3]),
        shaped("capsule", [0.5, 1.4, 0.5]),
        shaped("cylinder", [0.8, 1.0, 0.8]),
        shaped("cylinder", [0.3, 1.8, 0.3]),
    ]
}

fn seen(place: &Place, drawn: &[DVec3]) -> Vec<DVec2> {
    let turned = place.turned().as_dmat3() * f64::from(place.scale);

    drawn
        .iter()
        .map(|point| (DVec3::from(place.at) + turned * *point).truncate())
        .collect()
}

fn farthest(seen: &[DVec2], way: DVec2) -> DVec2 {
    seen.iter()
        .copied()
        .max_by(|one, other| one.dot(way).total_cmp(&other.dot(way)))
        .expect("something is seen")
}

fn is_felt_as_seen(yard: &Yard, seen: &[DVec2], what: &str) {
    let physics = yard.world.resource::<Physics>();
    let middle = seen.iter().sum::<DVec2>() / seen.len() as f64;

    for side in 0..SIDES_LOOKED_AT_FROM {
        let way = DVec2::from_angle(f64::from(side) / f64::from(SIDES_LOOKED_AT_FROM) * TAU);
        let tip = farthest(seen, way);

        let aimed = tip + (middle - tip).normalize() * INWARD;
        let past = tip + way * SEEN_WITHIN;

        let ray = |from: DVec2, toward: DVec2| {
            physics
                .ray(
                    from.extend(0.0),
                    toward.extend(0.0).as_vec3(),
                    FAR * 2.0,
                    Past::default(),
                )
                .map(|met| met.at.truncate())
        };

        let met = ray(aimed + way * FAR, -way).map(|met| (met - tip).dot(way));
        let by_it = ray(past - way.perp() * FAR, way.perp());

        assert!(
            met.is_some_and(|off| off.abs() < SEEN_WITHIN),
            "{what} from {way}: {met:?} off {tip}"
        );
        assert_eq!(by_it, None, "{what} from {way}");
    }
}

fn floor(yard: &mut Yard) {
    yard.put((at([0.0, -0.5, 0.0]), slab([200.0, 1.0, 1.0])));
}

fn box_from(from: [f32; 3], to: [f32; 3]) -> Piece {
    const FACES: [[u32; 4]; 6] = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];

    Piece {
        points: (0..8)
            .map(|corner| {
                [0, 1, 2].map(|axis| {
                    if corner >> axis & 1 == 1 {
                        to[axis]
                    } else {
                        from[axis]
                    }
                })
            })
            .collect(),
        triangles: FACES
            .into_iter()
            .flat_map(|[a, b, c, d]| [[a, b, c], [a, c, d]])
            .collect(),
        placed: vec![(Mat3::IDENTITY, Vec3::ZERO)],
    }
}

fn as_one(pieces: Vec<Piece>) -> Piece {
    let mut one = Piece {
        points: Vec::new(),
        triangles: Vec::new(),
        placed: vec![(Mat3::IDENTITY, Vec3::ZERO)],
    };

    for piece in pieces {
        let before = one.points.len() as u32;

        one.points.extend(piece.points);
        one.triangles.extend(
            piece
                .triangles
                .into_iter()
                .map(|corners| corners.map(|corner| corner + before)),
        );
    }

    one
}

fn a_model(yard: &mut Yard, file: &str, cast: Cast, pieces: &[Piece]) -> impl Bundle + use<> {
    yard.world
        .resource_mut::<Forms>()
        .keep(file.to_owned(), cast, Form::cast(cast, pieces));

    let model = Model {
        file: file.to_owned(),
        ..Model::default()
    };
    let shape = if cast == Cast::Hull { "hull" } else { "mesh" };

    (model, shaped(shape, [1.0; 3]))
}

fn places_of(yard: &Yard, things: &[Entity]) -> Vec<Place> {
    things.iter().map(|one| yard.place(*one).clone()).collect()
}

#[test]
fn a_shape_turned_out_of_the_picture_is_felt_by_its_silhouette() {
    for solid in all_solids() {
        for way in TURNED {
            for scale in [1.0, 1.7] {
                let mut yard = flat(true);

                let stands = Place {
                    scale,
                    ..turned(way, at([0.4, 1.0, 3.0]))
                };

                yard.put((stands.clone(), solid.clone()));
                yard.steps(1);

                is_felt_as_seen(
                    &yard,
                    &seen(&stands, &drawn(&solid)),
                    &format!("{} {:?} {way:?}", solid.shape, solid.size),
                );
            }
        }
    }
}

#[test]
fn a_model_turned_out_of_the_picture_is_felt_by_its_silhouette() {
    const FROM: [f32; 3] = [-0.8, -0.2, -0.1];
    const TO: [f32; 3] = [0.5, 0.9, 0.4];

    for cast in [Cast::Hull, Cast::Mesh] {
        for way in TURNED {
            let mut yard = flat(true);

            let stands = turned(way, at([0.4, 1.0, 3.0]));
            let block = box_from(FROM, TO);
            let corners: Vec<DVec3> = block
                .points
                .iter()
                .map(|corner| Vec3::from(*corner).as_dvec3())
                .collect();
            let model = a_model(&mut yard, "block", cast, &[block]);

            let what = yard.put((stands.clone(), model));

            yard.steps(1);

            let told = bulk_of(&yard.world, what).expect("it is solid");
            let corners_told = match told.contour {
                Contour::Edges(edges) => edges.into_iter().flatten().collect(),
                Contour::Box { half } => corners_of_a_box((half * 2.0).to_array()),
                other => panic!("a block is told as {other:?}"),
            };

            let outlined: Vec<DVec2> = corners_told
                .into_iter()
                .map(|corner| (told.at + told.turned * corner).truncate())
                .collect();

            is_felt_as_seen(
                &yard,
                &seen(&stands, &corners),
                &format!("{cast:?} {way:?}"),
            );
            is_felt_as_seen(&yard, &outlined, &format!("{cast:?} {way:?} as it is told"));
        }
    }
}

#[test]
fn a_flat_shape_turned_out_of_the_picture_is_felt_as_narrow_as_it_is_seen() {
    const AWAY_FROM_ITS_EDGE: [[f32; 3]; 4] = [
        [180.0, 0.0, 0.0],
        [60.0, 0.0, 0.0],
        [35.0, 25.0, 20.0],
        [150.0, -50.0, 75.0],
    ];

    for way in AWAY_FROM_ITS_EDGE {
        let mut yard = flat(true);

        let stands = turned(way, at([0.4, 1.0, 3.0]));
        let card = FlatShape {
            wide: 1.4,
            high: 0.6,
            ..FlatShape::default()
        };

        yard.put((stands.clone(), card, shaped("hull", [1.0, 1.0, 0.0])));
        yard.steps(1);

        is_felt_as_seen(
            &yard,
            &seen(&stands, &corners_of_a_box([1.4, 0.6, 0.0])),
            &format!("{way:?}"),
        );
    }
}

#[test]
fn what_is_turned_out_of_the_picture_comes_to_rest_on_a_floor_by_what_is_seen_of_it() {
    for solid in all_solids() {
        for way in TURNED {
            let mut yard = flat(true);
            let drawn = drawn(&solid);

            floor(&mut yard);

            let above = turned(way, at([0.0, 0.0, 2.0]));
            let foot = farthest(&seen(&above, &drawn), DVec2::NEG_Y).y;

            let thing = yard.put((
                Place {
                    at: [0.0, DROPPED_FROM - foot, 2.0],
                    ..above
                },
                solid.clone(),
                Body::default(),
            ));

            let rested = (0..20).any(|_| {
                yard.steps(A_SECOND);
                rests(&yard.world, thing)
            });
            let lies = yard.place(thing);
            let foot = farthest(&seen(lies, &drawn), DVec2::NEG_Y).y;

            assert!(rested, "{} {way:?}: {lies:?}", solid.shape);
            assert!(foot.abs() < MOST_SUNK, "{} {way:?}: {foot}", solid.shape);
            assert_eq!(lies.at[2], 2.0);
        }
    }
}

#[test]
fn a_box_seen_from_another_side_goes_floats_and_weighs_as_one_written_as_it_is_seen() {
    for (way, written) in [
        ([90.0, 0.0, 0.0], [0.3, 0.6, 1.0]),
        ([0.0, 90.0, 0.0], [1.0, 0.3, 0.6]),
        ([180.0, 0.0, 0.0], [1.0, 0.6, 0.3]),
    ] {
        let [turned_out, as_seen] =
            [(way, [1.0, 0.6, 0.3]), ([0.0; 3], written)].map(|(way, size)| {
                let mut yard = flat(true);

                yard.put((at([0.0, -2.5, 0.0]), slab([200.0, 1.0, 1.0])));
                yard.put((
                    at([6.0, -1.0, 0.0]),
                    slab([8.0, 2.0, 1.0]),
                    Fluid::default(),
                ));

                let struck = yard.put((
                    turned(way, at([0.0, 0.0, 0.0])),
                    Solid {
                        density: 500.0,
                        ..slab(size)
                    },
                    Body::default(),
                ));
                let strikes = yard.put((
                    at([-2.0, 0.1, 0.0]),
                    shaped("ball", [0.4; 3]),
                    Body::default(),
                    Moving {
                        velocity: Vec3::new(8.0, 2.0, 0.0),
                        ..Moving::default()
                    },
                ));

                (0..5)
                    .flat_map(|_| {
                        yard.steps(A_SECOND / 2);

                        places_of(&yard, &[struck, strikes])
                            .into_iter()
                            .map(|place| DVec3::from(place.at))
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<DVec3>>()
            });

        for (one, other) in turned_out.iter().zip(&as_seen) {
            assert!(
                one.distance(*other) < 1e-3,
                "{way:?}: {turned_out:?} and {as_seen:?}"
            );
        }
    }
}

#[test]
fn what_is_turned_while_it_is_played_is_felt_anew_and_as_it_was_once_turned_back() {
    const SIZE: [f64; 3] = [2.0, 0.6, 0.3];

    #[derive(Clone, Copy, Debug)]
    enum Turns {
        Itself,
        ALooseBody,
        WhatItIsUnder,
        ALooseBodyItIsUnder,
    }

    for turns in [
        Turns::Itself,
        Turns::ALooseBody,
        Turns::WhatItIsUnder,
        Turns::ALooseBodyItIsUnder,
    ] {
        let mut yard = flat(true);

        let weightless = Body {
            gravity: 0.0,
            ..Body::default()
        };
        let top = match turns {
            Turns::Itself => yard.put((at([0.0; 3]), slab(SIZE))),
            Turns::ALooseBody => yard.put((at([0.0; 3]), slab(SIZE), weightless)),

            Turns::WhatItIsUnder => {
                let top = yard.put(at([0.0; 3]));

                yard.put_in(top, (at([0.0; 3]), slab(SIZE)));
                top
            }

            Turns::ALooseBodyItIsUnder => {
                let top = yard.put((at([0.0; 3]), weightless));

                yard.put_in(top, (at([0.0; 3]), slab(SIZE)));
                top
            }
        };

        for way in [[0.0; 3], TURNED[0], TURNED[3], TURNED[3], [0.0; 3]] {
            let stands = turned(way, at([0.0; 3]));

            *yard.world.get_mut::<Place>(top).expect("it stands") = stands.clone();
            yard.steps(1);

            is_felt_as_seen(
                &yard,
                &seen(&stands, &corners_of_a_box(SIZE)),
                &format!("{turns:?} {way:?}"),
            );
        }
    }
}

#[test]
fn a_hollow_model_turned_out_of_the_picture_still_holds_what_is_thrown_in_it() {
    for (bearing, is_one_piece) in [
        (0.0, true),
        (0.0, false),
        (180.0, true),
        (180.0, false),
        (30.0, true),
    ] {
        let mut yard = flat(true);

        let trough = vec![
            box_from([-1.5, 0.0, -2.0], [1.5, 0.2, 2.0]),
            box_from([-1.5, 0.2, -2.0], [-1.3, 1.5, 2.0]),
            box_from([1.3, 0.2, -2.0], [1.5, 1.5, 2.0]),
        ];
        let pieces = if is_one_piece {
            vec![as_one(trough)]
        } else {
            trough
        };
        let model = a_model(&mut yard, "trough", Cast::Mesh, &pieces);

        yard.put((turned([bearing, 0.0, 0.0], at([0.0; 3])), model));

        let thrown_in = yard.put((
            at([0.0, 0.6, 0.0]),
            shaped("ball", [0.5; 3]),
            Body::default(),
        ));

        yard.steps(A_SECOND * 3);

        let lies = yard.at(thrown_in).y;

        assert!(
            (lies - 0.45).abs() < MOST_SUNK,
            "{bearing} {is_one_piece}: {lies}"
        );
    }
}

#[test]
fn tiles_seen_from_behind_are_felt_where_they_are_seen() {
    for bearing in [0.0, 180.0] {
        let mut yard = flat(true);

        let map = yard.put((
            Place {
                bearing,
                ..at([0.0; 3])
            },
            Tilemap {
                tiles: "1 1 . . . 1".into(),
                ..Tilemap::default()
            },
            shaped("mesh", [1.0; 3]),
        ));
        let row = |yard: &Yard| -> Vec<bool> {
            let physics = yard.world.resource::<Physics>();

            (-6..6)
                .map(|across| {
                    let above = DVec3::new(f64::from(across) + 0.5, 5.0, 0.0);

                    physics
                        .ray(above, Vec3::NEG_Y, 10.0, Past::default())
                        .is_some()
                })
                .collect()
        };

        yard.steps(1);

        let felt = row(&yard);

        yard.world.get_mut::<Place>(map).expect("it stands").bearing += 180.0;
        yard.steps(1);

        let turned = row(&yard);
        let mirrored: Vec<bool> = turned.iter().rev().copied().collect();

        assert_eq!(felt, mirrored);
        assert_eq!(felt.iter().filter(|is_met| **is_met).count(), 3);
        assert_eq!(felt[6] && felt[7] && felt[11], bearing == 0.0);
    }
}

#[test]
fn water_in_a_vat_seen_from_its_end_floats_what_is_deep_all_over_it() {
    let mut yard = flat(true);

    yard.put((at([0.0, -2.5, 0.0]), slab([20.0, 1.0, 1.0])));
    yard.put((
        turned([0.0, 90.0, 0.0], at([0.0; 3])),
        shaped("cylinder", [4.0, 1.0, 4.0]),
        Fluid::default(),
    ));

    let raft = yard.put((
        at([0.0, 0.0, 0.0]),
        Solid {
            density: 500.0,
            ..slab([0.6, 0.4, 3.0])
        },
        Body::default(),
    ));

    yard.steps(A_SECOND * 20);

    let floats = yard.at(raft).y;

    assert!((floats - 2.0).abs() < 0.05, "{floats}");
}
