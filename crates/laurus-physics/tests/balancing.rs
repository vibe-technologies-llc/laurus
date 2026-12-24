use bevy_ecs::entity::Entity;
use glam::Vec3;
use laurus_physics::{Body, Moving, Solid, rests};
use laurus_scene::{Flat, FlatShape, Place, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

const PLANKS: [([f64; 3], f32); 3] = [
    ([2.0, 0.1, 0.6], 0.5),
    ([0.6, 0.1, 0.4], 1.0),
    ([1.2, 0.3, 0.6], 0.5),
];
const WHETHER_WHAT_IS_BORNE_IS_PUT_FIRST: [bool; 2] = [false, true];
const SECONDS_UNTIL_ALL_RESTS: usize = 45;
const MOST_A_SWING_IS_WIDER_THAN_THE_LAST: f32 = 1.2;
const MOST_IT_ENDS_ASIDE: f64 = 0.02;

#[derive(Clone, Copy, Debug)]
enum Round {
    Ball,
    CapsuleOnItsEnd,
    BarrelSeenFromItsEnd,
    Disc,
}

fn flat() -> Yard {
    let mut yard = Yard::empty();

    yard.put((Whole, Flat::default()));
    yard
}

fn shaped(shape: &str, size: [f64; 3]) -> Solid {
    Solid {
        shape: shape.to_owned(),
        size,
        ..Solid::default()
    }
}

fn put_round(yard: &mut Yard, round: Round, across: f64) -> Entity {
    let stands = at([0.0, across / 2.0, 0.0]);

    match round {
        Round::Ball => yard.put((stands, shaped("ball", [across; 3]))),

        Round::CapsuleOnItsEnd => yard.put((
            at([0.0, across - 1.0, 0.0]),
            shaped("capsule", [across, 2.0, across]),
        )),

        Round::BarrelSeenFromItsEnd => yard.put((
            Place {
                pitch: 90.0,
                ..stands
            },
            shaped("cylinder", [across, 1.2, across]),
        )),

        Round::Disc => yard.put((
            stands,
            FlatShape {
                form: "disc".to_owned(),
                wide: across as f32,
                high: across as f32,
                ..FlatShape::default()
            },
            shaped("hull", [1.0; 3]),
        )),
    }
}

fn swings_until_it_rests(yard: &mut Yard, plank: Entity) -> Option<Vec<f32>> {
    let mut swings = Vec::new();

    for _ in 0..SECONDS_UNTIL_ALL_RESTS {
        let widest = (0..A_SECOND)
            .map(|_| {
                yard.steps(1);
                yard.world
                    .get::<Moving>(plank)
                    .expect("it moves")
                    .spin
                    .z
                    .abs()
            })
            .fold(0.0, f32::max);

        swings.push(widest);

        if rests(&yard.world, plank) {
            return Some(swings);
        }
    }

    None
}

fn nudged_over(yard: &mut Yard, top: f64, (size, spin): ([f64; 3], f32)) -> Entity {
    yard.put((
        at([0.0, top + size[1] / 2.0, 0.0]),
        slab(size),
        Body::default(),
        Moving {
            spin: Vec3::Z * spin,
            ..Moving::default()
        },
    ))
}

fn put_with_a_plank(
    yard: &mut Yard,
    (round, across): (Round, f64),
    plank: ([f64; 3], f32),
    is_the_plank_first: bool,
) -> (Entity, Entity) {
    if is_the_plank_first {
        let plank = nudged_over(yard, across, plank);

        (put_round(yard, round, across), plank)
    } else {
        (
            put_round(yard, round, across),
            nudged_over(yard, across, plank),
        )
    }
}

#[test]
fn a_plank_nudged_on_something_round_that_stands_rocks_less_and_less_and_rests_on_it() {
    for round in [
        Round::Ball,
        Round::CapsuleOnItsEnd,
        Round::BarrelSeenFromItsEnd,
        Round::Disc,
    ] {
        for across in [0.7, 1.0, 1.6] {
            for plank in PLANKS {
                for is_put_first in WHETHER_WHAT_IS_BORNE_IS_PUT_FIRST {
                    let mut yard = flat();

                    let (_, is) = put_with_a_plank(&mut yard, (round, across), plank, is_put_first);
                    let swings = swings_until_it_rests(&mut yard, is);
                    let lies = yard.at(is);

                    let what =
                        format!("{round:?} {across} {plank:?} {is_put_first}: {swings:?} {lies}");
                    let swings = swings.expect(&what);

                    assert!(
                        swings.iter().zip(&swings[1..]).all(|(before, after)| {
                            *after <= before * MOST_A_SWING_IS_WIDER_THAN_THE_LAST
                        }),
                        "{what}"
                    );
                    assert!(swings.last() < swings.first(), "{what}");
                    assert!(lies.x.abs() < MOST_IT_ENDS_ASIDE, "{what}");
                    assert!(
                        (lies.y - across - plank.0[1] / 2.0).abs() < MOST_IT_ENDS_ASIDE,
                        "{what}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_plank_on_a_loose_barrel_comes_to_rest_on_it_or_beside_it() {
    for round in [Round::Ball, Round::BarrelSeenFromItsEnd] {
        for plank in PLANKS {
            for is_put_first in WHETHER_WHAT_IS_BORNE_IS_PUT_FIRST {
                let mut yard = flat();

                yard.put((at([0.0, -0.5, 0.0]), slab([200.0, 1.0, 20.0])));

                let (barrel, is) = put_with_a_plank(&mut yard, (round, 1.0), plank, is_put_first);

                yard.world.entity_mut(barrel).insert(Body::default());

                let swings = swings_until_it_rests(&mut yard, is);

                assert!(
                    swings.is_some(),
                    "{round:?} {plank:?} {is_put_first}: {}",
                    yard.at(is)
                );
            }
        }
    }
}
