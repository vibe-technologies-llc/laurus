use std::time::Instant;

use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_physics::{Body, Doing, Fluid, Moving, Solid, Touches, Walker};
use laurus_scene::{Flat, Place, Tilemap, Tiles, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

const WIDE: usize = 150;
const HIGH: usize = 80;
const METRES: f64 = 0.5;
const DEEP: f64 = 80.0;
const FEELS: &str = "slope 0 0.5 4\nslope 0.5 1 5\nplatform 6";

struct Dice(u64);

impl Dice {
    fn under(&mut self, most: u64) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % most) as usize
    }
}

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

fn water(wide: usize, high: usize) -> Tiles {
    Tiles::read(&vec!["1 ".repeat(wide); high].join("\n")).expect("a grid")
}

fn as_deep_as(deep: f64) -> Solid {
    Solid {
        shape: "mesh".to_owned(),
        size: [1.0, 1.0, deep],
        ..Solid::default()
    }
}

fn of_density(size: [f64; 3], density: f32) -> Solid {
    Solid {
        density,
        ..slab(size)
    }
}

fn tilemap(tiles: &Tiles) -> Tilemap {
    Tilemap {
        tiles: tiles.clone().into(),
        feels: FEELS.to_owned(),
        metres: METRES as f32,
        ..Tilemap::default()
    }
}

fn a_pool(yard: &mut Yard, tiles: &Tiles, stands: Place, fluid: Fluid) -> Entity {
    yard.put((stands, tilemap(tiles), as_deep_as(DEEP), fluid))
}

fn paints(yard: &mut Yard, map: Entity, tiles: &Tiles) {
    yard.world.get_mut::<Tilemap>(map).expect("a tilemap").tiles = tiles.clone().into();
}

fn sleeps(yard: &Yard, what: Entity) -> bool {
    yard.world.get::<Moving>(what) == Some(&Moving::default())
}

fn turned_about_the_middle(roll: f32, bearing: f32) -> [Place; 2] {
    let slab = Place {
        roll,
        bearing,
        ..at([0.0, -20.0, 0.0])
    };
    let corner = DVec3::new(WIDE as f64, -(HIGH as f64), 0.0) * METRES / 2.0;

    let from = DVec3::from(slab.at) - slab.turned().as_dmat3() * corner;

    [
        slab.clone(),
        Place {
            at: from.to_array(),
            ..slab
        },
    ]
}

fn floats_over_borders(yard: &mut Yard) -> Vec<DVec3> {
    let rafts = [-14.0, -5.3, 0.4, 10.6].map(|x| {
        let raft = yard.put((
            Place {
                roll: 25.0,
                ..at([x, -2.0, 0.0])
            },
            of_density([3.0, 0.8, 1.5], 850.0),
            Body::default(),
        ));

        yard.world.entity_mut(raft).insert(Moving {
            velocity: Vec3::X * 4.0,
            spin: Vec3::ZERO,
        });
        raft
    });

    (0..A_SECOND * 6)
        .flat_map(|_| {
            yard.steps(1);
            rafts.map(|raft| yard.at(raft))
        })
        .collect()
}

#[test]
fn what_floats_over_the_borders_of_a_pool_of_tiles_goes_as_in_one_box_of_water_however_it_leans() {
    let stream = Fluid {
        speed: 1.5,
        ..Fluid::default()
    };

    for (roll, bearing) in [
        (0.0, 0.0),
        (0.0, 90.0),
        (12.0, 0.0),
        (-7.0, 90.0),
        (180.0, 0.0),
    ] {
        let [of_a_box, of_tiles] = turned_about_the_middle(roll, bearing);

        let mut boxed = Yard::empty();
        let mut tiled = Yard::empty();

        boxed.put((
            of_a_box,
            slab([WIDE as f64 * METRES, HIGH as f64 * METRES, DEEP]),
            stream.clone(),
        ));
        a_pool(&mut tiled, &water(WIDE, HIGH), of_tiles, stream.clone());

        let [boxed, tiled] = [boxed, tiled].map(|mut yard| floats_over_borders(&mut yard));

        let apart = boxed
            .iter()
            .zip(&tiled)
            .map(|(one, other)| one.distance(*other))
            .fold(0.0, f64::max);

        assert!(apart < 1e-6, "{apart} rolled {roll}, turned {bearing}");
    }
}

#[test]
fn a_raft_floats_at_the_top_of_a_pool_with_steps_and_in_its_lower_part_at_the_top_of_that() {
    let mut tiles = water(WIDE, HIGH);

    for row in 0..30 {
        for column in 70..WIDE {
            tiles.put([column, row], None);
        }
    }

    let mut yard = flat(true);

    a_pool(&mut yard, &tiles, at([0.0; 3]), Fluid::default());

    let rafts = [17.0, 32.5, 50.0].map(|x| {
        yard.put((
            at([x, -20.0, 0.0]),
            of_density([1.0, 1.0, 1.0], 500.0),
            Body::default(),
        ))
    });

    yard.steps(A_SECOND * 30);

    let [over_a_border, beside_the_step, on_the_lower_part] = rafts.map(|raft| yard.at(raft).y);

    assert!(over_a_border.abs() < 0.05, "{over_a_border}");
    assert!(beside_the_step.abs() < 0.05, "{beside_the_step}");
    assert!(
        (on_the_lower_part + 15.0).abs() < 0.05,
        "{on_the_lower_part}"
    );
}

#[test]
fn what_floats_is_not_told_of_a_pool_painted_elsewhere_every_step() {
    let [untouched, painted] = [false, true].map(|is_painted| {
        let mut yard = flat(true);
        let mut tiles = water(WIDE, HIGH);

        let pool = a_pool(&mut yard, &tiles, at([0.0; 3]), Fluid::default());
        let raft = yard.put((
            at([20.0, 1.0, 0.0]),
            of_density([2.0, 0.8, 1.0], 600.0),
            Body::default(),
        ));

        (0..A_SECOND * 5)
            .map(|step| {
                if is_painted {
                    let cell = [100 + step % 40, 20 + step % 30];
                    let tile = tiles.at(cell[0], cell[1]).is_none().then_some(1);

                    tiles.put(cell, tile);
                    tiles.put([50 + step % 20, 60 + step % 4], tile);
                    paints(&mut yard, pool, &tiles);
                }

                yard.steps(1);
                (
                    yard.at(raft),
                    *yard.world.get::<Moving>(raft).expect("it moves"),
                )
            })
            .collect::<Vec<_>>()
    });

    assert!(untouched == painted);
}

#[test]
fn a_raft_asleep_is_woken_by_the_water_taken_from_under_it_and_by_none_farther_off() {
    let mut yard = flat(true);
    let mut tiles = water(WIDE, HIGH);

    let pool = a_pool(&mut yard, &tiles, at([0.0; 3]), Fluid::default());
    let rafts = [16.0, 60.0].map(|x| {
        yard.put((
            at([x, 0.0, 0.0]),
            of_density([2.0, 1.0, 1.0], 500.0),
            Body::default(),
        ))
    });

    for _ in 0..30 {
        yard.steps(A_SECOND);

        if rafts.iter().all(|raft| sleeps(&yard, *raft)) {
            break;
        }
    }

    let slept = rafts.map(|raft| (sleeps(&yard, raft), yard.at(raft)));

    for row in 0..10 {
        for column in 22..42 {
            tiles.put([column, row], None);
        }
    }

    paints(&mut yard, pool, &tiles);
    yard.steps(1);

    let is_left_asleep = sleeps(&yard, rafts[1]);

    yard.steps(A_SECOND * 10);

    let sunk_to = yard.at(rafts[0]).y;

    for row in 0..30 {
        for column in 0..WIDE {
            tiles.put([column, row], None);
        }
    }

    let was = yard.at(rafts[1]);

    paints(&mut yard, pool, &tiles);
    yard.steps(A_SECOND * 10);

    let drained_to = yard.at(rafts[1]).y;

    assert!(slept.iter().all(|(sleeps, _)| *sleeps), "{slept:?}");
    assert!(is_left_asleep);
    assert_eq!(was, slept[1].1);
    assert!((drained_to + 15.0).abs() < 0.05, "{drained_to}");
    assert!((sunk_to + 5.0).abs() < 0.05, "{}", yard.at(rafts[0]));
}

#[test]
fn a_pool_and_a_map_that_lets_through_are_each_met_once_and_left_once_however_they_are_painted() {
    for is_a_pool in [true, false] {
        let mut yard = flat(true);
        let mut tiles = water(WIDE, 4);

        let map = yard.put((
            at([0.0; 3]),
            tilemap(&tiles),
            Solid {
                lets_through: true,
                ..as_deep_as(1.0)
            },
        ));

        if is_a_pool {
            yard.world.entity_mut(map).insert(Fluid {
                density: 0.0,
                ..Fluid::default()
            });
        }

        let goes_through = yard.put((
            at([-3.0, -1.0, 0.0]),
            slab([0.6, 0.6, 1.0]),
            Body {
                gravity: 0.0,
                ..Body::default()
            },
        ));

        let mut told = Vec::new();

        for step in 0..A_SECOND * 6 {
            yard.world.entity_mut(goes_through).insert(Moving {
                velocity: Vec3::X * 15.0,
                spin: Vec3::ZERO,
            });

            if step % 5 == 0 {
                tiles.put([step / 5 * 2, 3], None);
                tiles.put([step / 5 * 2, 0], Some(4));
                paints(&mut yard, map, &tiles);
            }

            yard.steps(1);

            let touches = yard.world.resource::<Touches>();

            told.extend(touches.began.iter().map(|pair| (true, *pair)));
            told.extend(touches.ended.iter().map(|pair| (false, *pair)));
        }

        assert_eq!(
            told.iter().map(|(began, _)| *began).collect::<Vec<_>>(),
            [true, false],
            "{told:?}"
        );
        assert!(
            told.iter()
                .all(|(_, pair)| pair.contains(&map) && pair.contains(&goes_through))
        );
    }
}

#[test]
fn a_pool_painted_until_it_is_another_floats_things_as_one_made_as_that() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    let mut tiles = water(WIDE, HIGH);

    let mut painted = flat(true);

    let pool = a_pool(&mut painted, &tiles, at([0.0; 3]), Fluid::default());

    painted.steps(2);

    for _ in 0..40 {
        for _ in 0..6 {
            let from = [dice.under(WIDE as u64), dice.under(HIGH as u64)];
            let tile = [None, Some(1), Some(4), Some(5), Some(6)][dice.under(5)];

            for column in from[0]..(from[0] + 1 + dice.under(9)).min(WIDE) {
                tiles.put([column, from[1]], tile);
            }
        }

        paints(&mut painted, pool, &tiles);
        painted.steps(1);
    }

    let mut afresh = flat(true);

    a_pool(&mut afresh, &tiles, at([0.0; 3]), Fluid::default());
    afresh.steps(42);

    let [painted, afresh] = [painted, afresh].map(|mut yard| {
        let stones: Vec<Entity> = (0..24)
            .map(|number| {
                let x = 2.0 + f64::from(number) * 3.0;

                yard.put((
                    at([x, -f64::from(number * 7 % 38), 0.0]),
                    of_density([0.9, 0.5, 0.7], 300.0 + number as f32 * 60.0),
                    Body::default(),
                ))
            })
            .collect();

        yard.steps(A_SECOND * 3);
        stones
            .into_iter()
            .map(|stone| yard.at(stone))
            .collect::<Vec<_>>()
    });

    assert_eq!(painted, afresh);
}

#[test]
fn a_swimmer_crosses_a_pool_of_tiles_on_its_top_as_one_box_of_water() {
    let swims = |of_tiles: bool| {
        let mut yard = Yard::empty();

        if of_tiles {
            a_pool(
                &mut yard,
                &water(WIDE, HIGH),
                at([-5.0, 0.0, 0.0]),
                Fluid::default(),
            );
        } else {
            yard.put((
                at([32.5, -20.0, 0.0]),
                slab([75.0, 40.0, DEEP]),
                Fluid::default(),
            ));
        }

        let walker = yard.put((at([10.0, -2.0, 0.0]), Walker::default()));

        (0..A_SECOND * 20)
            .map(|_| {
                yard.walks(walker, [2.0, 0.0, 0.0], 1);
                (yard.does(walker), yard.at(walker))
            })
            .collect::<Vec<_>>()
    };

    let (boxed, tiled) = (swims(false), swims(true));
    let (does, ends) = tiled[tiled.len() - 1];

    assert_eq!(does, Doing::Swimming);
    assert!(ends.x > 28.0, "{ends}");
    assert!(
        boxed
            .iter()
            .zip(&tiled)
            .all(|((did, one), (does, other))| did == does && one.distance(*other) < 1e-6)
    );
}

#[test]
fn a_pool_seen_from_above_holds_back_what_is_in_its_tiles_as_a_box_does_and_nothing_beside_them() {
    let mut narrower = water(WIDE, HIGH);

    for row in 0..HIGH {
        for column in 100..WIDE {
            narrower.put([column, row], None);
        }
    }

    let slides = |lays: &dyn Fn(&mut Yard)| {
        let mut yard = flat(false);

        lays(&mut yard);

        let crates = [30.0, 60.0].map(|x| {
            yard.put((
                at([x, -32.0, 0.0]),
                of_density([1.0; 3], 500.0),
                Body::default(),
                Moving {
                    velocity: Vec3::X * 3.0,
                    spin: Vec3::ZERO,
                },
            ))
        });

        yard.steps(A_SECOND);
        crates.map(|one| yard.at(one))
    };

    let on_the_ground = slides(&|_| {});
    let in_a_box = slides(&|yard| {
        yard.put((
            at([25.0, -20.0, 0.0]),
            slab([50.0, 40.0, DEEP]),
            Fluid::default(),
        ));
    });
    let in_tiles = slides(&|yard| {
        a_pool(yard, &narrower, at([0.0; 3]), Fluid::default());
    });

    assert_eq!(in_tiles, in_a_box);
    assert_ne!(in_tiles[0], on_the_ground[0]);
    assert_eq!(in_tiles[1], on_the_ground[1]);
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_it_costs_to_paint_a_tile_of_a_pool_every_step() {
    for side in [256, 1024, 4096] {
        for has_caves in [false, true] {
            let mut yard = flat(true);
            let mut tiles = water(side, side);

            if has_caves {
                for row in 24..side {
                    for column in 0..side {
                        if (column / 8 * 7 + row / 8 * 13).is_multiple_of(16) {
                            tiles.put([column, row], None);
                        }
                    }
                }
            }

            let begun = Instant::now();
            let pool = a_pool(&mut yard, &tiles, at([0.0; 3]), Fluid::default());

            for along in 0..20 {
                yard.put((
                    at([20.0 + f64::from(along) * 2.0, 0.5, 0.0]),
                    of_density([0.6, 0.6, 1.0], 500.0),
                    Body::default(),
                ));
            }

            yard.steps(1);

            let began_in = begun.elapsed();

            yard.steps(A_SECOND * 2);

            let mut timed = |paints_it: bool| {
                let mut took: Vec<f64> = (0..240)
                    .map(|step| {
                        if paints_it {
                            let cell = [40 + step % 20, 34 + step / 20 % 8];
                            let tile = tiles.at(cell[0], cell[1]).is_none().then_some(1);

                            tiles.put(cell, tile);
                            paints(&mut yard, pool, &tiles);
                        }

                        let begun = Instant::now();

                        yard.steps(1);
                        begun.elapsed().as_secs_f64() * 1e3
                    })
                    .collect();

                took.sort_by(f64::total_cmp);
                [took[0], took[took.len() / 2], took[took.len() - 1]]
            };

            for _ in 0..3 {
                let [still, painted] = [timed(false), timed(true)];

                println!(
                    "{side}, caves {has_caves}: made in {began_in:?}, a step {still:.3?} ms, \
                     painted {painted:.3?} at least, in the middle and at worst"
                );
            }
        }
    }
}
