use bevy_ecs::entity::Entity;
use glam::{DVec2, DVec3};
use laurus_physics::{Body, Fluid, Rapids, Rivers, Solid, Walker};
use laurus_scene::{Place, Point, River, Water};

use crate::yard::{A_SECOND, Yard, at, slab};

const DOWN: [[f64; 3]; 4] = [
    [0.0, 6.0, 0.0],
    [25.0, 4.0, 4.0],
    [50.0, 1.5, -4.0],
    [80.0, -0.2, 0.0],
];
const STILL_WATER: f64 = 0.0;

pub fn a_river(yard: &mut Yard, speed: f32) -> Entity {
    let river = yard.put((
        at([0.0; 3]),
        River {
            wide: 8.0,
            speed,
            ..River::default()
        },
    ));

    for (rank, place) in DOWN.into_iter().enumerate().rev() {
        yard.put_in(river, (at(place), Point { rank: rank as i32 }));
    }

    river
}

fn a_lake(yard: &mut Yard) {
    let sheet = yard.put((at([100.0, STILL_WATER, 0.0]), Water::default()));

    yard.put_in(
        sheet,
        (
            at([0.0, -10.0, 0.0]),
            slab([100.0, 20.0, 60.0]),
            Fluid::default(),
        ),
    );
}

fn a_crate(yard: &mut Yard, place: [f64; 3]) -> Entity {
    yard.put((
        at(place),
        Solid {
            density: 500.0,
            ..slab([0.8; 3])
        },
        Body::default(),
    ))
}

fn stands_over(yard: &Yard, river: Entity, floats: Entity) -> Option<f64> {
    let at = yard.at(floats);
    let rivers = yard.world.resource::<Rivers>();

    let running = rivers.of(river)?.at(DVec2::new(at.x, at.z))?;

    Some(at.y - running.height)
}

#[test]
fn what_floats_in_a_river_is_carried_down_it_on_its_face_and_out_into_the_lake() {
    let mut yard = Yard::empty();

    let river = a_river(&mut yard, 3.0);

    a_lake(&mut yard);

    let floats = a_crate(&mut yard, [3.0, 5.8, 0.5]);

    yard.steps(2 * A_SECOND);

    let mut was = yard.at(floats).x;

    for _ in 0..8 {
        yard.steps(A_SECOND);

        let is = yard.at(floats).x;
        let over = stands_over(&yard, river, floats).expect("it is in the river");

        assert!(is > was + 1.5, "{was} to {is}");
        assert!(over.abs() < 0.2, "{over}");

        was = is;
    }

    for _ in 0..30 * A_SECOND {
        yard.steps(1);

        assert!(yard.at(floats).is_finite());
    }

    let ends = yard.at(floats);

    assert!(ends.x > 72.0, "{ends}");
    assert!((ends.y - STILL_WATER).abs() < 0.2, "{ends}");
}

#[test]
fn where_a_river_meets_a_lake_only_the_higher_of_them_lifts() {
    let mut yard = Yard::empty();

    let river = a_river(&mut yard, 0.0);

    a_lake(&mut yard);

    for x in [60.0, 70.0, 75.0, 79.0, 90.0] {
        let floats = a_crate(&mut yard, [x, 1.0, 0.0]);
        let mut highest = f64::NEG_INFINITY;

        for _ in 0..4 * A_SECOND {
            yard.steps(1);

            let place = yard.at(floats);
            let face = stands_over(&yard, river, floats)
                .map_or(f64::NEG_INFINITY, |over| place.y - over)
                .max(STILL_WATER);

            highest = highest.max(place.y - face);
        }

        assert!(highest < 1.2, "{highest} at {x}");

        let settles = yard.at(floats);
        let face = stands_over(&yard, river, floats)
            .map_or(f64::NEG_INFINITY, |over| settles.y - over)
            .max(STILL_WATER);

        assert!((settles.y - face).abs() < 0.12, "{settles} under {face}");

        yard.world.despawn(floats);
    }
}

#[test]
fn a_river_lifts_nothing_beside_it_nor_far_beneath_it() {
    let mut yard = Yard::empty();

    a_river(&mut yard, 2.0);

    let [beside, beneath] = [[12.0, 6.0, 12.0], [12.0, 1.0, 0.0]].map(|at| a_crate(&mut yard, at));

    yard.steps(A_SECOND);

    for (falls, from) in [(beside, 6.0), (beneath, 1.0)] {
        assert!((from - yard.at(falls).y - 4.9).abs() < 0.2);
    }
}

#[test]
fn a_river_that_is_moved_wakes_what_lies_in_it() {
    let mut yard = Yard::empty();

    let river = a_river(&mut yard, 0.0);

    yard.world.get_mut::<River>(river).expect("a river").deep = 5.0;
    yard.put((
        Place {
            at: [40.0, -1.5, 0.0],
            ..Place::default()
        },
        slab([100.0, 1.0, 40.0]),
    ));

    let floats = a_crate(&mut yard, [100.0 - 15.0, -0.6, 0.0]);

    yard.steps(6 * A_SECOND);

    let lay = yard.at(floats);

    yard.put_in(river, (at([110.0, 3.0, 0.0]), Point { rank: -1 }));
    yard.steps(3 * A_SECOND);

    let rises = yard.at(floats);

    assert!(rises.y > lay.y + 0.5, "{lay} to {rises}");
}

#[test]
fn who_stands_in_a_river_is_carried_and_swims_where_it_is_deep() {
    let mut yard = Yard::empty();

    let river = a_river(&mut yard, 2.0);

    yard.world.get_mut::<River>(river).expect("a river").deep = 4.0;

    let walker = yard.put((at([10.0, 4.0, 1.0]), Walker::default()));

    yard.steps(5 * A_SECOND);

    let swims: DVec3 = yard.at(walker);

    assert!(swims.x > 14.0, "{swims}");
    assert!(stands_over(&yard, river, walker).is_some_and(|over| over > -2.0));
}

fn a_river_through(yard: &mut Yard, points: &[[f64; 3]], speed: f32) -> Entity {
    let river = yard.put((
        at([0.0; 3]),
        River {
            wide: 8.0,
            speed,
            ..River::default()
        },
    ));

    for (rank, place) in points.iter().enumerate() {
        yard.put_in(river, (at(*place), Point { rank: rank as i32 }));
    }

    river
}

const STRAIGHT_ON: [[f64; 3]; 3] = [[0.0, 5.0, 0.0], [50.0, 4.0, 0.0], [100.0, 3.0, 0.0]];

#[test]
fn what_floats_goes_from_one_river_into_another_on_the_face_of_both() {
    let mut yard = Yard::empty();

    let main = a_river_through(&mut yard, &STRAIGHT_ON, 2.0);
    let beside = a_river_through(
        &mut yard,
        &[[20.0, 6.5, 40.0], [30.0, 5.6, 20.0], [45.0, 3.0, 0.0]],
        2.0,
    );
    let floats = a_crate(&mut yard, [20.5, 6.3, 38.0]);

    yard.steps(A_SECOND);

    let mut has_been_in = [false; 2];

    for _ in 0..34 {
        yard.steps(A_SECOND);

        let stands = [main, beside].map(|river| stands_over(&yard, river, floats));
        let over = stands
            .into_iter()
            .flatten()
            .min_by(f64::total_cmp)
            .expect("it is in one of them");

        assert!(over.abs() < 0.25, "{over} at {}", yard.at(floats));

        has_been_in = [0, 1].map(|one| has_been_in[one] || stands[one].is_some());
    }

    assert_eq!(has_been_in, [true; 2]);
    assert!(yard.at(floats).x > 60.0, "{}", yard.at(floats));
}

#[test]
fn a_river_that_parts_carries_what_floats_down_either_way() {
    let mut yard = Yard::empty();

    let main = a_river_through(&mut yard, &STRAIGHT_ON, 2.0);
    let parts = a_river_through(
        &mut yard,
        &[[40.0, 4.6, 1.0], [55.0, 3.8, 8.0], [90.0, 2.0, 30.0]],
        2.0,
    );
    let [stays, leaves] = [-2.0, 6.0].map(|aside| a_crate(&mut yard, [52.0, 4.0, aside]));

    yard.steps(12 * A_SECOND);

    for (floats, river) in [(stays, main), (leaves, parts)] {
        let over = stands_over(&yard, river, floats).expect("it is in its river");

        assert!(over.abs() < 0.2, "{over}");
        assert!(yard.at(floats).x > 60.0);
    }

    assert!(stands_over(&yard, main, leaves).is_none());
}

#[test]
fn two_rivers_of_one_height_hold_up_what_floats_in_both_but_once() {
    let mut yard = Yard::empty();

    for _ in 0..2 {
        a_river_through(&mut yard, &STRAIGHT_ON, 0.0);
    }

    let floats = a_crate(&mut yard, [50.0, 4.0, 0.0]);

    yard.steps(6 * A_SECOND);

    let stands = yard.at(floats).y;

    assert!((stands - 4.0).abs() < 0.1, "{stands}");
}

#[test]
fn a_river_foams_at_what_stands_in_it_and_no_more_once_that_is_gone() {
    let mut yard = Yard::empty();

    let river = a_river_through(&mut yard, &[[0.0; 3], [150.0, -1.0, 0.0]], 2.5);
    let rock = yard.put((at([40.0, 0.0, 0.0]), slab([2.0, 4.0, 2.0])));

    yard.put((at([120.0, 0.0, 0.0]), slab([2.0, 4.0, 2.0])));

    let foam_behind_the_rock = |yard: &Yard| {
        yard.world
            .resource::<Rapids>()
            .of(river, 0)
            .map_or(0.0, |reach| reach.at(0.0, 41.7))
    };

    yard.steps(2);

    assert!(foam_behind_the_rock(&yard) > 0.4);
    assert!(yard.world.resource::<Rapids>().of(river, 1).is_some());

    yard.world.despawn(rock);
    yard.steps(A_SECOND * 2);

    assert_eq!(foam_behind_the_rock(&yard), 0.0);
}
