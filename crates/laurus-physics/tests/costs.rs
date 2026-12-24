use std::time::Instant;

use bevy_ecs::entity::Entity;
use glam::Vec3;
use laurus_physics::{Body, Fluid, Moving, Solid};
use laurus_scene::{Flat, Tilemap, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

const THINGS: usize = 400;
const THINGS_IN_A_STACK: usize = 5;
const TILES_OF_A_FLOOR: usize = 400;
const WATERS: usize = 100;
const RUNS: usize = 5;

fn milliseconds_a_step(yard: &mut Yard, steps: usize) -> f64 {
    let began = Instant::now();

    yard.steps(steps);
    began.elapsed().as_secs_f64() * 1e3 / steps as f64
}

fn least_of_all_runs(run: impl Fn() -> f64) -> f64 {
    (0..RUNS).map(|_| run()).fold(f64::INFINITY, f64::min)
}

fn stacks(is_flat: bool, floor: Solid) -> (Yard, Vec<Entity>) {
    let mut yard = Yard::empty();

    if is_flat {
        yard.put((Whole, Flat::default()));
        yard.put((
            at([-(TILES_OF_A_FLOOR as f64) / 2.0, 0.0, 0.0]),
            Tilemap {
                tiles: vec!["1"; TILES_OF_A_FLOOR].join(" ").as_str().into(),
                ..Tilemap::default()
            },
            floor,
        ));
    } else {
        yard.put((
            at([0.0, -0.5, 0.0]),
            slab([TILES_OF_A_FLOOR as f64, 1.0, 40.0]),
        ));
    }

    let things = (0..THINGS)
        .map(|nth| {
            let [stack, up] =
                [nth / THINGS_IN_A_STACK, nth % THINGS_IN_A_STACK].map(|of| f64::from(of as u32));

            yard.put((
                at([stack * 2.0 - 80.0, 0.4 + up * 0.8, 0.0]),
                slab([0.8; 3]),
                Body::default(),
            ))
        })
        .collect();

    (yard, things)
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_hundreds_of_things_cost_at_rest_and_shoved_about() {
    let meshed = Solid {
        shape: "mesh".to_owned(),
        ..Solid::default()
    };

    for is_flat in [true, false] {
        let at_rest = least_of_all_runs(|| {
            let (mut yard, _) = stacks(is_flat, meshed.clone());

            yard.steps(A_SECOND * 5);
            milliseconds_a_step(&mut yard, A_SECOND * 5)
        });
        let shoved = least_of_all_runs(|| {
            let (mut yard, things) = stacks(is_flat, meshed.clone());

            yard.steps(A_SECOND);

            for (nth, thing) in things.into_iter().enumerate() {
                let toward = if nth.is_multiple_of(2) { 4.0 } else { -3.0 };

                yard.world.entity_mut(thing).insert(Moving {
                    velocity: Vec3::X * toward,
                    ..Moving::default()
                });
            }

            milliseconds_a_step(&mut yard, A_SECOND * 2)
        });

        println!(
            "{THINGS} things, flat {is_flat}: {at_rest:.3} ms a step at rest, {shoved:.3} shoved about"
        );
    }
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_waters_cost_with_what_lies_and_floats_in_them_at_rest() {
    for rafts in [0, 4] {
        let at_rest = least_of_all_runs(|| {
            let mut yard = Yard::empty();

            for nth in 0..WATERS {
                let across = f64::from(nth as u32) * 12.0;

                yard.put((at([across, -2.5, 0.0]), slab([10.0, 1.0, 10.0])));
                yard.put((
                    at([across, -1.0, 0.0]),
                    slab([10.0, 2.0, 10.0]),
                    Fluid::default(),
                ));

                for raft in 0..rafts {
                    let is_heavy = raft % 2 == 0;

                    yard.put((
                        at([
                            across + f64::from(raft) * 2.0 - 3.0,
                            if is_heavy { -1.7 } else { 0.0 },
                            0.0,
                        ]),
                        Solid {
                            density: if is_heavy { 2500.0 } else { 500.0 },
                            ..slab([0.6; 3])
                        },
                        Body::default(),
                    ));
                }
            }

            yard.steps(A_SECOND * 15);
            milliseconds_a_step(&mut yard, A_SECOND * 5)
        });

        println!("{WATERS} waters, {rafts} things in each: {at_rest:.3} ms a step at rest");
    }
}
