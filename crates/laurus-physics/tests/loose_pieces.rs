use std::{f64::consts::FRAC_PI_2, sync::Arc};

use bevy_ecs::entity::Entity;
use glam::{DAffine3, DVec3, Vec3};
use laurus_physics::{
    Around, Blowing, Body, Cloth, Holds, Hung, Moving, Past, Physics, Shard, Walker, Walking, Weave,
};
use laurus_scene::{Flat, Place, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

const STEP: f64 = 1.0 / A_SECOND as f64;

fn piece(kilograms: f32) -> (Shard, Body) {
    (
        Shard::default(),
        Body {
            kilograms: Some(kilograms),
            ..Body::default()
        },
    )
}

fn thrown(velocity: [f32; 3]) -> Moving {
    Moving {
        velocity: Vec3::from(velocity),
        ..Moving::default()
    }
}

fn goes(yard: &Yard, walker: Entity) -> DVec3 {
    yard.world.get::<Walking>(walker).expect("it walks").goes()
}

fn fastest_along_x(yard: &mut Yard, walker: Entity, steps: usize) -> f64 {
    (0..steps)
        .map(|_| {
            yard.steps(1);
            goes(yard, walker).x
        })
        .fold(0.0, f64::max)
}

fn struck_by(kilograms: f32, speed: f32) -> (f64, f64) {
    let mut yard = Yard::with_ground();

    let walker = yard.put((at([0.0; 3]), Walker::default()));

    yard.steps(A_SECOND / 2);

    let stood = yard.at(walker);

    yard.put((
        at([-1.0, 1.0, 0.0]),
        slab([0.4, 0.4, 0.4]),
        piece(kilograms),
        thrown([speed, 0.0, 0.0]),
    ));

    let fastest = fastest_along_x(&mut yard, walker, A_SECOND);

    ((yard.at(walker) - stood).x, fastest)
}

#[test]
fn a_heavy_piece_shoves_the_walker_it_strikes_and_never_faster_than_it_came() {
    let (moved, fastest) = struck_by(120.0, 6.0);

    assert!(moved > 0.2, "{moved}");
    assert!((1.0..6.0).contains(&fastest), "{fastest}");
}

#[test]
fn a_crumb_moves_nobody_off_their_feet() {
    let (moved, fastest) = struck_by(0.3, 6.0);

    assert!(moved.abs() < 0.04, "{moved}");
    assert_eq!(fastest, 0.0);
}

#[test]
fn a_loose_crate_that_is_no_piece_shoves_no_walker() {
    let mut yard = Yard::with_ground();

    let walker = yard.put((at([0.0; 3]), Walker::default()));

    yard.steps(A_SECOND / 2);
    yard.put((
        at([-1.0, 1.0, 0.0]),
        slab([0.4, 0.4, 0.4]),
        Body {
            kilograms: Some(120.0),
            ..Body::default()
        },
        thrown([6.0, 0.0, 0.0]),
    ));

    let fastest = fastest_along_x(&mut yard, walker, A_SECOND);

    assert_eq!(fastest, 0.0);
}

#[test]
fn a_piece_that_topples_onto_a_walker_pushes_it_out_of_its_way() {
    let mut yard = Yard::with_ground();

    let walker = yard.put((at([0.0; 3]), Walker::default()));

    yard.steps(A_SECOND / 2);
    yard.put((
        Place {
            at: [-0.8, 1.55, 0.0],
            roll: 14.0,
            ..Place::default()
        },
        slab([0.4, 3.0, 2.0]),
        piece(1500.0),
    ));
    yard.steps(A_SECOND * 2);

    let pushed = yard.at(walker);

    assert!(pushed.x > 0.2, "{pushed}");
    assert!(pushed.y < 0.05, "{pushed}");
}

#[test]
fn a_walker_seen_from_above_is_shoved_by_a_piece_too() {
    let mut yard = Yard::empty();

    yard.put((
        Whole,
        Flat {
            falls: false,
            ..Flat::default()
        },
    ));

    let walker = yard.put((at([0.0; 3]), Walker::default()));

    yard.steps(A_SECOND / 2);
    yard.put((
        at([-1.0, 0.0, 0.0]),
        slab([0.4, 0.4, 0.4]),
        piece(120.0),
        thrown([6.0, 0.0, 0.0]),
    ));
    yard.steps(A_SECOND);

    assert!(yard.at(walker).x > 0.2, "{}", yard.at(walker));
}

fn sheet() -> Arc<Weave> {
    const SIDE: u32 = 16;
    const ACROSS: u32 = SIDE + 1;

    let points: Vec<[f32; 3]> = (0..ACROSS * ACROSS)
        .map(|corner| {
            [
                (corner % ACROSS) as f32 * 0.1 - 0.8,
                0.0,
                (corner / ACROSS) as f32 * 0.1 - 0.8,
            ]
        })
        .collect();
    let triangles: Vec<[u32; 3]> = (0..SIDE * SIDE)
        .flat_map(|square| {
            let from = square / SIDE * ACROSS + square % SIDE;

            [
                [from, from + ACROSS, from + 1],
                [from + 1, from + ACROSS, from + ACROSS + 1],
            ]
        })
        .collect();

    Arc::new(Weave::of(&points, &triangles).expect("a sheet is a cloth"))
}

fn deepest_a_curtain_is_pushed_by(size: [f64; 3], speed: f32) -> f64 {
    let mut yard = Yard::with_ground();

    let thrown = yard.put((
        at([0.0, 0.9, 1.5]),
        slab(size),
        piece(40.0),
        thrown([0.0, 0.0, -speed]),
    ));

    let stands = DAffine3::from_translation(DVec3::Y * 0.9) * DAffine3::from_rotation_x(FRAC_PI_2);
    let holds = Holds {
        least: Vec3::new(-1.0, -0.1, -0.81),
        most: Vec3::new(1.0, 0.1, -0.79),
        into_the_holder: DAffine3::IDENTITY,
    };

    let mut hung = Hung::new(
        sheet(),
        Cloth::default().wears(1.0),
        &stands,
        &[holds],
        &[stands],
    );
    let mut pushed = 0.0_f64;

    while yard.at(thrown).z > -0.4 {
        yard.steps(1);

        let [least, most] = hung.reach();

        let nearby = yard.world.resource::<Physics>().nearby(
            [least - DVec3::ONE, most + DVec3::ONE],
            Past::default(),
            |_| false,
        );

        hung.goes_on(&Around {
            seconds: STEP,
            holders: &[stands],
            limbs: &[],
            nearby: &nearby,
            blowing: Blowing::default(),
        });
        pushed = hung
            .how_it_hangs()
            .corners()
            .map(|at| -at.z)
            .fold(pushed, f64::max);
    }

    pushed
}

#[test]
fn a_piece_pushes_the_cloth_it_flies_into_ahead_of_it_however_thin_and_fast_it_is() {
    for (size, speed) in [
        ([0.4, 0.4, 0.4], 4.0),
        ([0.4, 0.4, 0.4], 14.0),
        ([0.4, 0.4, 0.06], 4.0),
        ([0.4, 0.4, 0.06], 14.0),
        ([0.06, 0.06, 0.06], 4.0),
        ([0.06, 0.06, 0.06], 14.0),
    ] {
        let pushed = deepest_a_curtain_is_pushed_by(size, speed);

        assert!(pushed > 0.2, "{size:?} at {speed}: {pushed}");
    }
}
