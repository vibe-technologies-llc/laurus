use bevy_ecs::entity::Entity;
use glam::{DVec3, Mat3, Vec3};
use laurus_core::Through;
use laurus_physics::{
    Body, Cast, Cuts, Form, Forms, LaidForm, Moving, Piece, Pressed, Shard, Solid, Spring, bulk_of,
    jolted,
};
use laurus_scene::{Dress, Flat, FlatShape, Model, Place, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

const KILOGRAMS: f32 = 10.0;

fn ball() -> (Solid, Body) {
    (
        Solid {
            shape: "ball".to_owned(),
            size: [0.3; 3],
            ..Solid::default()
        },
        Body {
            kilograms: Some(KILOGRAMS),
            ..Body::default()
        },
    )
}

fn felt_over(yard: &mut Yard, entity: Entity, steps: usize) -> Vec<Pressed> {
    (0..steps)
        .filter_map(|_| {
            yard.steps(1);

            jolted(&mut yard.world, entity)
        })
        .collect()
}

fn hardest(felt: &[Pressed]) -> Pressed {
    *felt
        .iter()
        .max_by(|one, other| {
            let [one, other] = [one, other].map(|felt| felt.blow.impulse.length());

            one.total_cmp(&other)
        })
        .expect("it is felt")
}

#[test]
fn a_wall_hit_by_a_ball_feels_all_that_the_ball_brought() {
    let mut yard = Yard::empty();

    let wall = yard.put((at([0.0, 0.0, 0.0]), slab([4.0, 4.0, 0.2])));
    let thrown = Moving {
        velocity: Vec3::new(0.0, 0.0, 12.0),
        ..Moving::default()
    };

    yard.put((at([0.5, 0.3, -1.0]), ball(), thrown));

    let blows = felt_over(&mut yard, wall, A_SECOND / 2);
    let Pressed { blow, joules, .. } = hardest(&blows);

    assert!((blow.impulse.z - 120.0).abs() < 12.0, "{blow:?}");
    assert!((joules - 720.0).abs() < 40.0, "{joules}");
    assert!(
        (blow.at - DVec3::new(0.5, 0.3, -0.1)).length() < 0.1,
        "{blow:?}"
    );
}

#[test]
fn what_only_rests_on_a_thing_does_not_strike_it() {
    let mut yard = Yard::with_ground();

    let crate_ = yard.put((at([0.0, 0.5, 0.0]), slab([1.0; 3]), Body::default()));

    yard.put((
        at([0.0, 1.5, 0.0]),
        slab([1.0; 3]),
        Body {
            kilograms: Some(4000.0),
            ..Body::default()
        },
    ));
    felt_over(&mut yard, crate_, A_SECOND);

    let blows = felt_over(&mut yard, crate_, A_SECOND);

    assert!(
        blows.iter().all(|felt| felt.blow.impulse.length() < 5.0),
        "{blows:?}"
    );
}

#[test]
fn what_falls_feels_the_ground_as_hard_as_it_lands() {
    let mut yard = Yard::with_ground();

    let dropped = yard.put((
        at([0.0, 3.5, 0.0]),
        slab([1.0; 3]),
        Body {
            kilograms: Some(50.0),
            ..Body::default()
        },
    ));

    let blows = felt_over(&mut yard, dropped, A_SECOND * 2);
    let landed_at = (2.0 * 9.81 * 3.0_f64).sqrt() * 50.0;

    assert!(
        (hardest(&blows).blow.impulse.y - landed_at).abs() < landed_at * 0.15,
        "{} and {landed_at}",
        hardest(&blows).blow.impulse
    );
    assert_eq!(hardest(&blows).joules, 0.0);
}

#[test]
fn a_shard_is_solid_as_its_own_piece_of_the_model() {
    const CUTS: Cuts = Cuts {
        pieces: 2,
        seed: 5,
        through: None,
        further: None,
    };

    let mut yard = Yard::with_ground();
    let wearing = Model {
        file: "crate.glb".to_owned(),
        ..Model::default()
    };
    let hull = |half: f32| {
        let points = (0..8)
            .map(|corner| [0, 1, 2].map(|axis| if corner >> axis & 1 == 0 { -half } else { half }))
            .collect();

        Form::cast(
            Cast::Hull,
            &[Piece {
                points,
                triangles: Vec::new(),
                placed: vec![(Mat3::IDENTITY, Vec3::ZERO)],
            }],
        )
    };
    let shard = |number| Shard {
        number,
        pieces: CUTS.pieces,
        seed: CUTS.seed,
        ..Shard::default()
    };
    let solid = Solid {
        shape: "hull".to_owned(),
        ..Solid::default()
    };

    let small = yard.put((
        at([0.0, 3.0, 0.0]),
        wearing.clone(),
        solid.clone(),
        shard(0),
        Body::default(),
    ));
    let large = yard.put((
        at([5.0, 3.0, 0.0]),
        wearing,
        solid,
        shard(1),
        Body::default(),
    ));

    yard.steps(A_SECOND);

    assert_eq!(yard.at(small), DVec3::new(0.0, 3.0, 0.0));

    yard.world.resource_mut::<Forms>().keep_chips(
        Dress {
            file: "crate.glb".to_owned(),
            ..Dress::default()
        },
        CUTS,
        vec![hull(0.25), hull(0.5)],
    );
    yard.steps(A_SECOND * 3);

    assert!((yard.at(small).y - 0.25).abs() < 0.02);
    assert!((yard.at(large).y - 0.5).abs() < 0.02);
    assert!(bulk_of(&yard.world, large).is_some());
}

#[test]
fn a_shard_without_a_model_waits_where_it_is_until_the_form_of_its_piece_is_laid_down() {
    let mut yard = Yard::with_ground();

    let points = (0..8)
        .map(|corner| [0, 1, 2].map(|axis| (corner >> axis & 1) as f32 - 0.5))
        .collect();
    let form = Form::cast(
        Cast::Hull,
        &[Piece {
            points,
            triangles: Vec::new(),
            placed: vec![(Mat3::IDENTITY, Vec3::ZERO)],
        }],
    );
    let piece = yard.put((
        at([0.0, 3.0, 0.0]),
        FlatShape::default(),
        Solid {
            shape: "hull".to_owned(),
            ..Solid::default()
        },
        Shard::default(),
        Body::default(),
    ));

    yard.steps(A_SECOND);

    assert_eq!(yard.at(piece), DVec3::new(0.0, 3.0, 0.0));

    yard.world.entity_mut(piece).insert(LaidForm(Some(form)));
    yard.steps(A_SECOND * 3);

    assert!((yard.at(piece).y - 0.5).abs() < 0.02);

    yard.world.entity_mut(piece).insert(LaidForm(None));

    assert!(bulk_of(&yard.world, piece).is_none());
}

#[test]
fn a_piece_cut_through_the_picture_stands_in_it_and_weighs_what_it_is_however_it_was_turned() {
    const HALF: Vec3 = Vec3::new(0.5, 0.25, 0.005);
    const KILOGRAMS_OF_A_CUBIC_METRE: f64 = 700.0;
    const STIFFNESS: f32 = 1000.0;

    for (bearing, pitch, roll) in [(0.0, 0.0, 0.0), (90.0, 0.0, 0.0), (37.0, 24.0, -50.0)] {
        let mut yard = Yard::with_ground();

        let turned = Place {
            bearing,
            pitch,
            roll,
            ..Place::default()
        };
        let back = turned.turned().transpose();
        let through = Through::along(back * Vec3::Z).expect("a way");
        let cuts = Cuts {
            pieces: 2,
            seed: 5,
            through: Some(through),
            further: None,
        };
        let points: Vec<[f32; 3]> = (0..8)
            .map(|corner| {
                let side = [0, 1, 2].map(|axis| (corner >> axis & 1) as f32 * 2.0 - 1.0);

                (back * (Vec3::from(side) * HALF)).to_array()
            })
            .collect();

        let cubic_metres = f64::from(HALF.element_product()) * 8.0;
        let form = Form::as_seen_through(&points, through, cubic_metres).expect("a form");
        let dress = Dress {
            file: "plank.glb".to_owned(),
            ..Dress::default()
        };

        yard.put((Whole, Flat::default()));
        yard.world
            .resource_mut::<Forms>()
            .keep_chips(dress, cuts, vec![form]);

        let piece = |at: [f64; 3]| {
            (
                Place { at, ..turned },
                Model {
                    file: "plank.glb".to_owned(),
                    ..Model::default()
                },
                Solid {
                    shape: "hull".to_owned(),
                    density: KILOGRAMS_OF_A_CUBIC_METRE as f32,
                    ..Solid::default()
                },
                Shard {
                    pieces: cuts.pieces,
                    seed: cuts.seed,
                    through: Some(through.written()),
                    ..Shard::default()
                },
                Body::default(),
            )
        };

        let stands = yard.put(piece([0.0, 1.0, 3.0]));
        let spring = yard.put((
            at([5.0, 4.0, 0.0]),
            Spring {
                stiffness: STIFFNESS,
                damping: 100.0,
                ..Spring::default()
            },
        ));
        let hangs = yard.put_in(spring, piece([0.0, -1.0, 0.0]));

        yard.steps(A_SECOND * 10);

        let sags = -1.0 - yard.at(hangs).y;
        let weighs = cubic_metres * KILOGRAMS_OF_A_CUBIC_METRE * 9.81;

        assert!((yard.at(stands).y - f64::from(HALF.y)).abs() < 5e-3);
        assert_eq!(yard.at(stands).z, 3.0);
        assert_eq!(
            yard.world.get::<Moving>(stands).copied(),
            Some(Moving::default())
        );
        assert!(
            (sags - weighs / f64::from(STIFFNESS)).abs() < 2e-3,
            "{sags}"
        );
    }
}
