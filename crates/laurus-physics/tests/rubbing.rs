use bevy_ecs::{bundle::Bundle, entity::Entity};
use glam::{Mat3, Vec3};
use laurus_physics::{
    Body, Cast, Form, Forms, Moving, Piece, Rope, Solid, Walker, Weld, all_go_on_as, rests,
    underway,
};
use laurus_scene::{Flat, Model, Place, Tilemap, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

const PULLED_DOWN_BY: f64 = 9.81;
const RUBS_BY_ITSELF: f64 = 0.7;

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

fn shaped(shape: &str, size: [f64; 3]) -> Solid {
    Solid {
        shape: shape.to_owned(),
        size,
        ..Solid::default()
    }
}

fn over_tiles() -> Yard {
    let mut yard = flat(true);
    let tilemap = Tilemap {
        tiles: vec!["1"; 200].join(" ").as_str().into(),
        ..Tilemap::default()
    };

    yard.put((at([-100.0, 0.0, 0.0]), tilemap, shaped("mesh", [1.0; 3])));
    yard
}

fn shoved(yard: &mut Yard, what: Entity, velocity: Vec3) {
    yard.world.entity_mut(what).insert(Moving {
        velocity,
        spin: Vec3::ZERO,
    });
}

fn moves(yard: &Yard, what: Entity) -> Moving {
    *yard.world.get::<Moving>(what).expect("it moves")
}

fn slides_for(speed: f64, rubs: f64) -> f64 {
    speed * speed / (2.0 * rubs * PULLED_DOWN_BY)
}

#[test]
fn a_crate_shoved_over_tiles_seen_from_the_side_comes_to_rest_as_far_on_as_it_rubs() {
    for speed in [1.0_f32, 3.0, 8.0] {
        for rubs in [0.7_f32, 0.3, 0.0] {
            let mut yard = over_tiles();

            let crate_of_wood = yard.put((
                at([0.0, 0.251, 0.4]),
                Solid {
                    friction: rubs,
                    ..slab([1.0, 0.5, 1.0])
                },
                Body::default(),
            ));

            yard.steps(A_SECOND / 2);
            shoved(&mut yard, crate_of_wood, Vec3::X * speed);
            yard.steps(A_SECOND * 5);

            let slid = yard.at(crate_of_wood).x;
            let slides = slides_for(f64::from(speed), (f64::from(rubs) + RUBS_BY_ITSELF) / 2.0);

            assert!(
                (slid - slides).abs() < 0.03 * slides + 0.02,
                "{speed} {rubs}: {slid} {slides}"
            );
            assert_eq!(moves(&yard, crate_of_wood), Moving::default());
        }
    }
}

fn over_a_floor(is_flat: bool) -> Yard {
    let mut yard = if is_flat { flat(true) } else { Yard::empty() };

    yard.put((at([0.0, -0.5, 0.0]), slab([400.0, 1.0, 40.0])));
    yard
}

fn goes_alike(what: &str, happens: impl Fn(&mut Yard) -> Vec<f64>) {
    let [flat, deep] = [true, false].map(|is_flat| happens(&mut over_a_floor(is_flat)));

    for (one, other) in flat.iter().zip(&deep) {
        assert!(
            (one - other).abs() < 0.03 * other.abs() + 0.03,
            "{what}: {flat:?} in a plane and {deep:?} in depth"
        );
    }
}

#[test]
fn what_is_shoved_rolled_or_leant_on_in_a_plane_goes_as_far_as_it_does_where_there_is_depth() {
    for (shape, size, pitch, rests_at) in [
        ("box", [1.0, 0.5, 1.0], 0.0, 0.25),
        ("ball", [0.7; 3], 0.0, 0.35),
        ("cylinder", [1.2, 0.5, 1.2], 0.0, 0.25),
        ("cylinder", [0.8, 1.1, 0.8], 90.0, 0.4),
        ("box", [1.0, 0.5, 2.0], 90.0, 1.0),
    ] {
        goes_alike(shape, |yard| {
            let thrown = yard.put((
                Place {
                    pitch,
                    ..at([0.0, rests_at, 0.0])
                },
                shaped(shape, size),
                Body::default(),
            ));

            yard.steps(A_SECOND / 2);
            shoved(yard, thrown, Vec3::X * 4.0);
            yard.steps(A_SECOND * 2);

            let spins = f64::from(moves(yard, thrown).spin.z);

            vec![yard.at(thrown).x, spins]
        });
    }

    for kilograms in [20.0, 60.0] {
        goes_alike("walked into", |yard| {
            let leant_on = yard.put((
                at([1.0, 0.4, 0.0]),
                slab([0.8; 3]),
                Body {
                    kilograms: Some(kilograms),
                    ..Body::default()
                },
            ));
            let walker = yard.put((at([0.0; 3]), Walker::default()));

            yard.steps(A_SECOND / 2);
            yard.walks(walker, [2.0, 0.0, 0.0], A_SECOND * 3);
            yard.walks(walker, [0.0; 3], A_SECOND);

            vec![yard.at(leant_on).x, yard.at(walker).x]
        });
    }
}

#[test]
fn a_slope_in_a_plane_holds_what_rubs_enough_and_lets_the_rest_slide() {
    for (degrees, holds) in [(15.0_f64, true), (30.0, true), (40.0, false), (50.0, false)] {
        let mut yard = flat(true);
        let leans = degrees.to_radians();
        let up_the_slope = |along: f64, over: f64| Place {
            roll: -degrees as f32,
            ..at([
                along * leans.cos() - over * leans.sin(),
                along * leans.sin() + over * leans.cos(),
                0.0,
            ])
        };

        yard.put((up_the_slope(0.0, -0.5), slab([200.0, 1.0, 1.0])));

        let upon_it = yard.put((
            up_the_slope(50.0, 0.25),
            slab([1.0, 0.5, 1.0]),
            Body::default(),
        ));
        let from = yard.at(upon_it);

        yard.steps(A_SECOND * 2);

        let slid = yard.at(upon_it).distance(from);
        let pulled = PULLED_DOWN_BY * (leans.sin() - RUBS_BY_ITSELF * leans.cos());

        if holds {
            assert!(slid < 0.01, "{degrees}: {slid}");
            assert!(rests(&yard.world, upon_it), "{degrees}");
        } else {
            assert!(
                (slid - pulled * 2.0).abs() < 0.05 * slid,
                "{degrees}: {slid} {pulled}"
            );
        }
    }
}

#[test]
fn a_stack_in_a_plane_stands_and_sleeps_and_what_lies_on_a_crate_goes_with_it() {
    let mut yard = over_tiles();

    let stack: Vec<Entity> = (0..8)
        .map(|nth| {
            yard.put((
                at([20.0, 0.4 + f64::from(nth) * 0.8, f64::from(nth) * 0.1]),
                slab([0.8; 3]),
                Body::default(),
            ))
        })
        .collect();
    let below = yard.put((at([0.0, 0.25, 0.0]), slab([2.0, 0.5, 1.0]), Body::default()));
    let atop = yard.put((at([0.0, 0.7, 0.0]), slab([0.4; 3]), Body::default()));

    yard.steps(A_SECOND * 4);

    for (nth, one) in stack.iter().enumerate() {
        let stands = yard.at(*one);

        assert!((stands.x - 20.0).abs() < 0.02, "{nth}: {stands}");
        assert!(rests(&yard.world, *one), "{nth}: {:?}", moves(&yard, *one));
    }

    for _ in 0..A_SECOND {
        shoved(&mut yard, below, Vec3::X * 1.5);
        yard.steps(1);
    }

    yard.steps(A_SECOND * 2);

    let [carried, rides] = [below, atop].map(|one| yard.at(one));

    assert!(carried.x > 1.4, "{carried}");
    assert!((rides.x - carried.x).abs() < 0.4, "{rides} {carried}");
    assert!((rides.y - 0.7).abs() < 0.02, "{rides}");
}

#[test]
fn what_is_welded_and_what_is_tied_in_a_plane_slides_to_rest_as_it_does_where_there_is_depth() {
    goes_alike("welded", |yard| {
        let slippery = Solid {
            friction: 0.0,
            ..slab([1.0, 0.5, 1.0])
        };

        let first = yard.put((at([0.0, 0.25, 0.0]), slab([1.0, 0.5, 1.0]), Body::default()));
        let weld = yard.put_in(first, (at([0.6, 0.0, 0.0]), Weld::default()));
        let second = yard.put_in(weld, (at([0.6, 0.0, 0.0]), slippery, Body::default()));

        yard.steps(A_SECOND / 2);

        for one in [first, second] {
            shoved(yard, one, Vec3::X * 4.0);
        }

        yard.steps(A_SECOND * 4);

        vec![yard.at(first).x, f64::from(moves(yard, second).velocity.x)]
    });

    goes_alike("tied", |yard| {
        let tows = yard.put((at([0.0, 0.25, 0.0]), slab([1.0, 0.5, 1.0]), Body::default()));
        let rope = yard.put_in(
            tows,
            (
                at([0.0; 3]),
                Rope {
                    length: 2.0,
                    ..Rope::default()
                },
            ),
        );
        let towed = yard.put_in(
            rope,
            (at([-1.5, 0.0, 0.0]), slab([0.8, 0.5, 0.8]), Body::default()),
        );

        yard.steps(A_SECOND / 2);
        shoved(yard, tows, Vec3::X * 6.0);
        yard.steps(A_SECOND * 4);

        let [ahead, behind] = [tows, towed].map(|one| f64::from(moves(yard, one).velocity.x));

        vec![yard.at(tows).x, ahead, behind]
    });
}

fn leaning_toward_the_viewer(steep: f32, from: f32) -> Piece {
    let ends = [-3.0, 3.0];

    Piece {
        points: ends
            .into_iter()
            .flat_map(|x| {
                [
                    [x, from, -2.0],
                    [x, from, 2.0],
                    [x, 1.0 + 2.0 * steep, -2.0],
                    [x, 1.0 - 2.0 * steep, 2.0],
                ]
            })
            .collect(),
        triangles: Vec::new(),
        placed: vec![(Mat3::IDENTITY, Vec3::ZERO)],
    }
}

fn as_a_hull(file: &str) -> impl Bundle {
    let model = Model {
        file: file.to_owned(),
        ..Model::default()
    };

    (model, shaped("hull", [1.0; 3]))
}

#[test]
fn a_model_whose_faces_lean_out_of_the_picture_bears_and_stops_as_if_they_did_not() {
    let mut yard = over_tiles();

    let mut forms = yard.world.resource_mut::<Forms>();

    for (file, steep, from) in [("steep", 2.0, -8.0), ("gentle", 0.2, 0.0)] {
        let piece = leaning_toward_the_viewer(steep, from);

        forms.keep(
            file.to_owned(),
            Cast::Hull,
            Form::cast(Cast::Hull, &[piece]),
        );
    }

    yard.put((at([0.0, 0.0, 0.7]), as_a_hull("steep")));

    let borne = yard.put((at([-1.0, 4.0, 0.3]), slab([1.0; 3]), Body::default()));
    let rolls = yard.put((
        at([1.0, 4.0, 0.3]),
        shaped("ball", [0.7; 3]),
        Body::default(),
    ));
    let loose = yard.put((at([10.0, 0.0, -0.2]), as_a_hull("gentle"), Body::default()));

    yard.steps(A_SECOND * 3);

    for (one, x) in [(borne, -1.0), (rolls, 1.0)] {
        let lay = yard.at(one);

        assert!((lay.x - x).abs() < 0.02, "{lay}");
        assert!(lay.y > 1.7 && lay.z == 0.3, "{lay}");
        assert!(rests(&yard.world, one), "{:?}", moves(&yard, one));
    }

    shoved(&mut yard, loose, Vec3::X * 3.0);
    yard.steps(A_SECOND * 3);

    let slid = yard.at(loose);
    let slides = 10.0 + slides_for(3.0, RUBS_BY_ITSELF);

    assert!((slid.x - slides).abs() < 0.05, "{slid} {slides}");
    assert_eq!(slid.z, -0.2);
}

#[test]
fn what_is_shoved_in_a_plane_again_from_a_moment_told_ends_where_it_did() {
    let mut yard = over_tiles();

    let all: Vec<Entity> = (0..4)
        .map(|nth| {
            yard.put((
                at([f64::from(nth) * 1.2, 0.4, f64::from(nth) * 0.3]),
                slab([0.8; 3]),
                Body::default(),
            ))
        })
        .collect();

    yard.steps(A_SECOND);
    shoved(&mut yard, all[0], Vec3::new(9.0, 2.0, 40.0));
    yard.steps(A_SECOND / 4);

    let told: Vec<_> = all
        .iter()
        .map(|one| (*one, underway(&yard.world, *one).expect("a body")))
        .collect();

    yard.steps(A_SECOND * 3);

    let ended: Vec<_> = all.iter().map(|one| yard.at(*one)).collect();

    all_go_on_as(&mut yard.world, &told);
    yard.steps(A_SECOND * 3);

    for (one, was) in all.iter().zip(&ended) {
        let is = yard.at(*one);

        assert!(is.distance(*was) < 0.03, "{is} {was}");
        assert_eq!(is.z, was.z);
    }
}
