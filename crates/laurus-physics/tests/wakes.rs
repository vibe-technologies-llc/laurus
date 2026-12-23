use std::time::Instant;

use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_physics::{
    Again, Boat, Body, Fluid, Hands, Moving, Shard, Solid, drives_again, underway,
};
use laurus_scene::Water;

use crate::yard::{A_SECOND, Yard, at, slab};

const KNOTS_OF_A_SHIP: f32 = 7.0;
const WHERE_IT_COMES_FROM: [f64; 3] = [9.0, 0.0, 40.0];
const SECONDS_UNTIL_IT_FLOATS_AT_REST: usize = 25;

fn a_lake(shows_rings: bool) -> Yard {
    let mut yard = Yard::empty();
    let filled = (
        at([0.0, -10.0, 0.0]),
        slab([600.0, 20.0, 600.0]),
        Fluid::default(),
    );

    if shows_rings {
        let sheet = yard.put((at([0.0; 3]), Water::default()));

        yard.put_in(sheet, filled);
    } else {
        yard.put(filled);
    }

    yard
}

fn a_dinghy(yard: &mut Yard, stands: [f64; 3]) -> Entity {
    yard.put((
        at(stands),
        slab([1.4, 0.7, 2.6]),
        Body {
            kilograms: Some(500.0),
            ..Body::default()
        },
        Boat::default(),
    ))
}

fn a_ship_goes_by(yard: &mut Yard, stands: [f64; 3]) -> Entity {
    let ship = yard.put((
        at(stands),
        slab([4.0, 2.4, 12.0]),
        Body {
            kilograms: Some(48_000.0),
            ..Body::default()
        },
        Boat {
            drags_ahead: 0.0,
            ..Boat::default()
        },
    ));

    yard.steps(1);
    yard.world
        .get_mut::<Moving>(ship)
        .expect("it is a body")
        .velocity
        .z = -KNOTS_OF_A_SHIP;
    ship
}

fn heights(yard: &mut Yard, rider: Entity, steps: usize) -> Vec<DVec3> {
    (0..steps)
        .map(|_| {
            yard.steps(1);
            yard.at(rider)
        })
        .collect()
}

fn rocked(places: &[DVec3]) -> f64 {
    let [least, most] = places
        .iter()
        .fold([f64::INFINITY, f64::NEG_INFINITY], |[least, most], at| {
            [least.min(at.y), most.max(at.y)]
        });

    most - least
}

fn passed_by(shows_rings: bool) -> (Vec<DVec3>, Yard, Entity) {
    let mut yard = a_lake(shows_rings);

    let dinghy = a_dinghy(&mut yard, [0.0; 3]);

    yard.steps(A_SECOND * SECONDS_UNTIL_IT_FLOATS_AT_REST);
    a_ship_goes_by(&mut yard, WHERE_IT_COMES_FROM);

    (heights(&mut yard, dinghy, A_SECOND * 14), yard, dinghy)
}

#[test]
fn a_boat_at_rest_is_rocked_by_the_wake_of_a_ship_that_goes_by() {
    let (rides, ..) = passed_by(true);
    let (lies, ..) = passed_by(false);

    let [rides, lies] = [rides, lies].map(|places| rocked(&places));

    assert!(rides > 0.1, "{rides}");
    assert!(rides < 1.5, "{rides}");
    assert!(lies < 0.01, "{lies}");
}

#[test]
fn a_wake_is_the_same_every_time_and_dies_out() {
    let (one, mut yard, dinghy) = passed_by(true);
    let (again, ..) = passed_by(true);

    assert_eq!(one, again);

    yard.steps(A_SECOND * 45);

    let left = heights(&mut yard, dinghy, A_SECOND * 5);

    assert!(rocked(&left) < 0.01, "{}", rocked(&left));
}

#[test]
fn what_goes_alone_is_not_rocked_by_its_own_wake() {
    let gone = [true, false].map(|shows_rings| {
        let mut yard = a_lake(shows_rings);

        let ship = a_ship_goes_by(&mut yard, WHERE_IT_COMES_FROM);

        yard.steps(A_SECOND * 6);
        yard.at(ship)
    });

    assert_eq!(gone[0], gone[1]);
}

#[test]
fn a_boat_worked_out_again_rides_the_wake_it_rode() {
    const STEPS: usize = 24;

    let mut yard = a_lake(true);

    let dinghy = a_dinghy(&mut yard, [0.0; 3]);

    yard.steps(A_SECOND * SECONDS_UNTIL_IT_FLOATS_AT_REST);
    a_ship_goes_by(&mut yard, WHERE_IT_COMES_FROM);
    yard.steps(A_SECOND * 8);

    let from = underway(&yard.world, dinghy).expect("it is afloat");
    let rode = heights(&mut yard, dinghy, STEPS);

    let train = [Again {
        entity: dinghy,
        from,
        hands: vec![Hands::default(); STEPS],
    }];
    let rides: Vec<DVec3> = drives_again(&yard.world, &train, &[])
        .into_iter()
        .flatten()
        .map(|underway| DVec3::from(underway.place.at))
        .collect();
    let farthest = rode
        .iter()
        .zip(&rides)
        .map(|(rode, rides)| rode.distance(*rides))
        .fold(0.0, f64::max);

    assert_eq!(rides.len(), STEPS);
    assert!(rocked(&rode) > 0.05, "{}", rocked(&rode));
    assert!(
        farthest < 0.1 * rocked(&rode),
        "{farthest} of {}",
        rocked(&rode)
    );
}

const SPEED_IT_IS_THROWN_AT: f32 = 12.0;

fn pieces_afloat(yard: &mut Yard) -> [Entity; 2] {
    [[0.0, 0.0, 0.0], [0.6, 0.0, 0.0]].map(|stands| {
        yard.put((
            at(stands),
            Solid {
                density: 500.0,
                ..slab([0.5, 0.4, 0.5])
            },
            Body::default(),
            Shard::default(),
        ))
    })
}

#[test]
fn pieces_afloat_are_rocked_by_a_ship_that_goes_by() {
    let rocked = [true, false].map(|shows_rings| {
        let mut yard = a_lake(shows_rings);

        let [piece, _] = pieces_afloat(&mut yard);

        yard.steps(A_SECOND * SECONDS_UNTIL_IT_FLOATS_AT_REST);
        a_ship_goes_by(&mut yard, WHERE_IT_COMES_FROM);
        rocked(&heights(&mut yard, piece, A_SECOND * 14))
    });

    assert!(rocked[0] > 0.1, "{rocked:?}");
    assert!(rocked[1] < 0.02, "{rocked:?}");
}

#[test]
fn a_piece_that_goes_by_rocks_nothing_and_a_crate_as_heavy_does() {
    let [by_a_piece, by_a_crate] = [true, false].map(|is_a_piece| {
        let mut yard = a_lake(true);

        let dinghy = a_dinghy(&mut yard, [0.0; 3]);

        yard.steps(A_SECOND * SECONDS_UNTIL_IT_FLOATS_AT_REST);

        let thrown = yard.put((
            at([4.0, 0.0, 14.0]),
            Solid {
                density: 500.0,
                ..slab([2.0, 1.0, 2.0])
            },
            Body::default(),
        ));

        if is_a_piece {
            yard.world.entity_mut(thrown).insert(Shard::default());
        }

        yard.steps(1);
        yard.world
            .get_mut::<Moving>(thrown)
            .expect("it is a body")
            .velocity
            .z = -SPEED_IT_IS_THROWN_AT;

        rocked(&heights(&mut yard, dinghy, A_SECOND * 8))
    });

    assert!(by_a_piece < 0.02, "{by_a_piece}");
    assert!(by_a_crate > 0.03, "{by_a_crate}");
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_it_costs_to_be_rocked_by_wakes() {
    for ships in [0, 1, 8] {
        for shows_rings in [false, true] {
            let mut yard = a_lake(shows_rings);

            for number in 0..20 {
                a_dinghy(&mut yard, [f64::from(number) * 4.0 - 40.0, 0.0, 0.0]);
            }

            for number in 0..ships {
                a_ship_goes_by(&mut yard, [f64::from(number) * 12.0 - 46.0, 0.0, 60.0]);
            }

            yard.steps(A_SECOND * 7);

            let begun = Instant::now();

            yard.steps(A_SECOND * 2);

            let milliseconds = begun.elapsed().as_secs_f64() * 1000.0 / (A_SECOND * 2) as f64;

            println!("{ships} ships, rings {shows_rings}: {milliseconds:.3} ms a step");
        }
    }
}
