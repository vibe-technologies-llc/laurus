use std::time::Instant;

use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_physics::{
    Basin, Basins, Body, Breaks, Doing, Fluid, Gauge, Opening, Ran, Shard, Solid, Walker, Walking,
    gauges_crossed, water_over,
};
use laurus_scene::{Id, Place, Point, River, Water};

use crate::yard::{A_SECOND, Yard, at, slab};

const A_LITRE: f64 = 1e-3;

fn id(id: &str) -> Id {
    Id::new(id).expect("an id")
}

fn holding(size: [f64; 3], holds: f64) -> Basin {
    Basin {
        size,
        holds,
        ..Basin::default()
    }
}

fn door(wide: f32, high: f32) -> Opening {
    Opening {
        wide,
        high,
        ..Opening::default()
    }
}

fn wood(size: [f64; 3], density: f32) -> Solid {
    Solid {
        density,
        ..slab(size)
    }
}

fn holds(yard: &Yard, basin: Entity) -> f64 {
    yard.world.get::<Basin>(basin).expect("a basin").holds
}

fn level(yard: &Yard, basin: Entity) -> f64 {
    yard.world
        .resource::<Basins>()
        .of(basin)
        .expect("a room")
        .level()
}

fn runs(yard: &Yard, opening: Entity) -> Option<Ran> {
    yard.world
        .resource::<Basins>()
        .runs_through(opening)
        .copied()
}

fn sleeps(yard: &mut Yard, body: Entity) -> bool {
    let was = yard.at(body);

    yard.steps(A_SECOND);
    yard.at(body) == was
}

#[test]
fn rooms_in_a_ring_keep_their_water_to_the_litre_over_an_hour_of_doors_that_open_and_shut() {
    let mut yard = Yard::empty();

    let rooms: Vec<Entity> = (0..6)
        .map(|number| {
            let round = f64::from(number) * 60.0;

            yard.put((
                at([round, f64::from(number % 3) * 0.4, 0.0]),
                holding([5.0 + f64::from(number), 3.0, 4.0], f64::from(number) * 9.0),
                id(&format!("room-{number}")),
            ))
        })
        .collect();
    let doors: Vec<Entity> = (0..6)
        .map(|number| {
            yard.put((
                at([f64::from(number) * 60.0, 0.0, 2.0]),
                Opening {
                    from: format!("room-{number}"),
                    to: format!("room-{}", (number + 1) % 6),
                    ..door(0.2 + number as f32 * 0.4, 2.0)
                },
                id(&format!("door-{number}")),
            ))
        })
        .collect();

    let all = |yard: &Yard| rooms.iter().map(|room| holds(yard, *room)).sum::<f64>();
    let began = all(&yard);

    for turn in 0..360 {
        for (number, door) in doors.iter().enumerate() {
            let is_open = (turn + number) % 3 != 0;
            let mut door = yard.world.get_mut::<Opening>(*door).expect("a door");

            door.open = if is_open { 1.0 } else { 0.0 };
        }

        yard.steps(A_SECOND * 10);
    }

    assert!((all(&yard) - began).abs() < A_LITRE, "{}", all(&yard));

    for door in &doors {
        yard.world.get_mut::<Opening>(*door).expect("a door").open = 1.0;
    }

    yard.steps(A_SECOND * 240);

    let levels: Vec<f64> = rooms.iter().map(|room| level(&yard, *room)).collect();
    let held: Vec<f64> = rooms.iter().map(|room| holds(&yard, *room)).collect();

    for one in &levels {
        assert!((one - levels[0]).abs() < 1e-4, "{levels:?}");
    }

    yard.steps(A_SECOND * 5);

    assert_eq!(
        held,
        rooms
            .iter()
            .map(|room| holds(&yard, *room))
            .collect::<Vec<_>>()
    );
}

#[test]
fn water_runs_from_a_lock_into_a_cellar_until_it_stands_as_high_in_both_and_no_level_swings() {
    let mut yard = Yard::empty();

    let lock = yard.put((at([-4.0, 2.0, 0.0]), holding([8.0, 4.0, 5.0], 100.0)));
    let cellar = yard.put((at([3.0, 1.0, 0.0]), holding([6.0, 2.0, 6.0], 0.0)));
    let door = yard.put_in(
        lock,
        (
            Place {
                bearing: 90.0,
                ..at([4.0, -1.0, 0.0])
            },
            door(1.0, 2.0),
        ),
    );

    let mut levels = [level_or_none(&yard, lock), level_or_none(&yard, cellar)];

    for _ in 0..A_SECOND * 120 {
        yard.steps(1);

        let now = [level(&yard, lock), level(&yard, cellar)];

        assert!(now[0] <= levels[0] + 1e-9 && now[1] >= levels[1] - 1e-9);
        assert!(now[0] >= now[1] - 1e-5, "{now:?}");

        levels = now;
    }

    assert_eq!(runs(&yard, door), None);
    assert!((levels[0] - levels[1]).abs() < 1e-5, "{levels:?}");
    assert!((levels[0] - 100.0 / 76.0).abs() < 1e-3, "{levels:?}");
}

fn level_or_none(yard: &Yard, basin: Entity) -> f64 {
    yard.world
        .resource::<Basins>()
        .of(basin)
        .map_or(if holds(yard, basin) > 0.0 { 9.0 } else { -9.0 }, |room| {
            room.level()
        })
}

#[test]
fn a_room_is_measured_by_what_stands_still_in_it_and_not_by_what_moves() {
    let mut yard = Yard::empty();

    yard.put((at([0.0, -0.25, 0.0]), slab([10.0, 0.5, 10.0])));
    yard.put((at([-1.0, 0.5, 0.0]), slab([2.0, 1.0, 10.0])));
    yard.put((
        at([1.0, 5.0, 0.0]),
        slab([1.0, 1.0, 1.0]),
        Body {
            gravity: 0.0,
            ..Body::default()
        },
    ));

    let room = yard.put((at([0.0, 1.0, 0.0]), holding([4.0, 2.4, 4.0], 4.0)));

    yard.steps(3);

    assert!(
        (level(&yard, room) - 0.5).abs() < 1e-6,
        "{}",
        level(&yard, room)
    );

    yard.world.get_mut::<Basin>(room).expect("a basin").holds = 24.0;
    yard.steps(1);

    assert!((level(&yard, room) - 2.0).abs() < 1e-6);

    yard.world.get_mut::<Basin>(room).expect("a basin").holds = 1e6;
    yard.steps(1);

    assert!((holds(&yard, room) - (8.0 + 16.0 * 1.2)).abs() < 1e-6);
}

#[test]
fn what_floats_rises_with_the_water_and_sleeps_once_that_rests() {
    let mut yard = Yard::empty();

    yard.put((at([0.0, -0.5, 0.0]), slab([20.0, 1.0, 20.0])));

    for side in [-1.0, 1.0] {
        yard.put((at([side * 3.2, 2.0, 0.0]), slab([0.4, 4.0, 11.0])));
        yard.put((at([0.0, 2.0, side * 5.2]), slab([6.0, 4.0, 0.4])));
    }

    let lock = yard.put((
        at([0.0, 2.0, 0.0]),
        holding([6.0, 4.0, 10.0], 0.0),
        id("lock"),
    ));
    let raft = yard.put((
        at([0.0, 0.2, 0.0]),
        wood([2.0, 0.4, 3.0], 500.0),
        Body::default(),
    ));
    let stone = yard.put((
        at([2.0, 0.25, 3.0]),
        wood([0.5; 3], 2500.0),
        Body::default(),
    ));
    let sluice = yard.put((
        at([0.0, 0.5, 5.0]),
        Opening {
            from: "canal".to_owned(),
            to: "lock".to_owned(),
            ..door(1.0, 0.5)
        },
    ));

    yard.put((at([0.0, 3.0, 60.0]), Water::default(), id("canal")));
    yard.steps(A_SECOND * 12);

    let half_way = level(&yard, lock);

    assert!((0.1..2.0).contains(&half_way), "{half_way}");
    assert!((yard.at(raft).y - half_way).abs() < 0.12);

    yard.steps(A_SECOND * 170);

    assert!((level(&yard, lock) - 3.0).abs() < 1e-3);
    assert!((yard.at(raft).y - 3.0).abs() < 0.02, "{}", yard.at(raft));
    assert!(yard.at(stone).y < 0.3);
    assert!(sleeps(&mut yard, raft) && sleeps(&mut yard, stone));

    *yard.world.get_mut::<Opening>(sluice).expect("a sluice") = Opening {
        from: "lock".to_owned(),
        ..door(1.0, 0.5)
    };
    yard.steps(A_SECOND * 170);

    assert!(level(&yard, lock) < 0.45, "{}", level(&yard, lock));
    assert!(yard.at(raft).y < 0.55, "{}", yard.at(raft));
}

#[test]
fn a_walker_wades_and_swims_once_the_room_is_deep_enough() {
    let mut yard = Yard::empty();

    yard.put((at([0.0, -0.5, 0.0]), slab([20.0, 1.0, 20.0])));

    let room = yard.put((at([0.0, 2.0, 0.0]), holding([8.0, 4.0, 8.0], 0.0)));
    let someone = yard.put((at([0.0, 0.0, 0.0]), Walker::default(), Walking::default()));

    yard.steps(A_SECOND / 2);

    assert_eq!(yard.does(someone), Doing::OnFoot);

    let mut swam_at = None;

    for _ in 0..A_SECOND * 20 {
        yard.world.get_mut::<Basin>(room).expect("a basin").holds += 0.1;
        yard.steps(1);

        if yard.does(someone) == Doing::Swimming {
            swam_at = Some(level(&yard, room));

            break;
        }
    }

    let swam_at = swam_at.expect("deep enough to swim");

    assert!((1.2..1.8).contains(&swam_at), "{swam_at}");
}

#[test]
fn a_stream_carries_off_what_stands_in_an_opening_and_not_what_stands_aside() {
    let mut yard = Yard::empty();

    yard.put((at([0.0, -0.5, 0.0]), slab([60.0, 1.0, 60.0])));
    yard.put((
        at([-10.0, 2.0, 0.0]),
        holding([20.0, 4.0, 20.0], 800.0),
        id("full"),
    ));

    let low = yard.put((at([10.0, 2.0, 0.0]), holding([20.0, 4.0, 20.0], 240.0)));
    let crate_at = |yard: &mut Yard, x: f64, z: f64| {
        yard.put((at([x, 0.3, z]), wood([0.6; 3], 1100.0), Body::default()))
    };
    let door = yard.put((
        Place {
            bearing: -90.0,
            ..at([0.0, 1.0, 0.0])
        },
        door(1.5, 2.0),
    ));

    let before = crate_at(&mut yard, 1.0, 0.0);
    let aside = crate_at(&mut yard, 1.0, 6.0);

    yard.steps(5);

    let ran = runs(&yard, door).expect("it runs");
    let drowned = level(&yard, low);
    let fell = 2.0 - drowned;

    let mean = (2.0 * 9.81 * fell).sqrt() * (drowned + fell * 2.0 / 3.0) / 2.0;

    assert!(ran.toward.x > 0.999, "{ran:?}");
    assert!((ran.metres_a_second - mean).abs() < 0.05, "{ran:?} {mean}");

    yard.steps(A_SECOND * 3);

    assert!(yard.at(before).x > 2.0, "{}", yard.at(before));
    assert!((yard.at(aside).x - 1.0).abs() < 0.05, "{}", yard.at(aside));
}

#[test]
fn a_sluice_opens_by_as_much_as_its_gate_is_drawn_up() {
    let mut yard = Yard::empty();

    let tank = yard.put((
        at([0.0, 2.0, 0.0]),
        holding([10.0, 4.0, 10.0], 300.0),
        id("tank"),
    ));
    let gate = yard.put((at([0.0, 0.5, 5.0]), slab([1.1, 1.1, 0.1]), id("gate")));
    let sluice = yard.put_in(
        tank,
        (
            at([0.0, -1.5, 5.0]),
            Opening {
                closed_by: "gate".to_owned(),
                ..door(1.0, 1.0)
            },
        ),
    );

    yard.steps(10);

    assert_eq!(runs(&yard, sluice), None);
    assert_eq!(holds(&yard, tank), 300.0);

    let mut ran = Vec::new();

    for drawn in [0.33, 0.58, 2.0] {
        yard.world.get_mut::<Place>(gate).expect("a place").at[1] = 0.5 + drawn;
        yard.world.get_mut::<Basin>(tank).expect("a basin").holds = 300.0;
        yard.steps(2);
        ran.push(runs(&yard, sluice).expect("it runs").cubic_metres_a_second);
    }

    let through = |high: f64| 0.61 * high * (2.0 * 9.81 * (3.0 - high / 2.0)).sqrt();

    for (ran, high) in ran.iter().zip([0.25, 0.5, 1.0]) {
        assert!((ran / through(high) - 1.0).abs() < 0.02, "{ran} at {high}");
    }
}

#[test]
fn a_wall_whose_piece_is_gone_lets_water_through_where_that_was() {
    let mut yard = Yard::empty();

    let tank = yard.put((
        at([0.0, 1.0, 0.0]),
        holding([4.0, 2.0, 3.8], 30.4),
        id("tank"),
    ));
    let wall = yard.put((at([0.0, 1.0, 2.0]), Breaks::default(), id("wall")));
    let pieces: Vec<Entity> = [[-1.0, -0.5], [1.0, -0.5], [-1.0, 0.5], [1.0, 0.5]]
        .into_iter()
        .zip(0..)
        .map(|([x, y], number)| {
            yard.put_in(
                wall,
                (
                    at([x, y, 0.0]),
                    slab([2.0, 1.0, 0.2]),
                    Shard {
                        number,
                        ..Shard::default()
                    },
                ),
            )
        })
        .collect();

    yard.put_in(
        tank,
        (
            at([0.0, 0.0, 2.0]),
            Opening {
                closed_by: "wall".to_owned(),
                ..door(4.0, 2.0)
            },
        ),
    );
    yard.steps(5);

    assert!((holds(&yard, tank) - 30.4).abs() < 1e-9);

    yard.world.despawn(pieces[3]);
    yard.steps(A_SECOND * 120);

    let left = level(&yard, tank);

    assert!((0.99..1.04).contains(&left), "{left}");

    yard.world.despawn(pieces[0]);
    yard.steps(A_SECOND * 60);

    assert!(level(&yard, tank) < 0.05, "{}", level(&yard, tank));
}

#[test]
fn a_vessel_that_broke_runs_out_by_itself_into_the_room_it_stands_in() {
    let mut yard = Yard::empty();

    let cellar = yard.put((at([0.0, 2.0, 0.0]), holding([10.0, 4.0, 10.0], 0.0)));
    let glass = yard.put((at([0.0, 1.0, 0.0]), Breaks::default()));
    let water = yard.put_in(glass, (at([0.0; 3]), holding([1.0; 3], 1.0)));
    let mut shard = |middle: [f64; 3], size: [f64; 3]| {
        yard.put_in(glass, (at(middle), slab(size), Shard::default()))
    };

    let foot = [
        shard([0.0, -0.51, 0.0], [1.0, 0.02, 1.0]),
        shard([0.51, -0.35, 0.0], [0.02, 0.3, 1.0]),
        shard([-0.51, -0.35, 0.0], [0.02, 0.3, 1.0]),
        shard([0.0, -0.35, 0.51], [1.0, 0.3, 0.02]),
        shard([0.0, -0.35, -0.51], [1.0, 0.3, 0.02]),
    ];

    yard.steps(5);

    assert_eq!(holds(&yard, water), 1.0);

    yard.world
        .get_mut::<Breaks>(glass)
        .expect("it breaks")
        .is_broken = true;
    yard.steps(A_SECOND * 5);

    let left = holds(&yard, water);

    assert!((0.25..0.36).contains(&left), "{left}");
    assert!((holds(&yard, cellar) + left - 1.0).abs() < 1e-9);

    for shard in foot {
        yard.world.despawn(shard);
    }

    yard.steps(A_SECOND * 5);

    assert_eq!(holds(&yard, water), 0.0);
    assert!((level(&yard, cellar) - 0.01).abs() < 1e-6);
}

#[test]
fn a_room_fills_from_a_river_no_higher_than_that_stands_there() {
    let mut yard = Yard::empty();

    let beck = yard.put((at([0.0, 1.5, 0.0]), River::default(), id("beck")));

    for (rank, z) in [-20.0, 0.0, 20.0].into_iter().enumerate() {
        yard.put_in(beck, (at([0.0, 0.0, z]), Point { rank: rank as i32 }));
    }

    let room = yard.put((at([8.0, 1.0, 0.0]), holding([4.0, 2.0, 4.0], 0.0)));

    yard.put_in(
        room,
        (
            at([-2.0, 0.0, 0.0]),
            Opening {
                to: "beck".to_owned(),
                ..door(1.0, 1.0)
            },
        ),
    );
    yard.steps(A_SECOND * 60);

    assert!(
        (level(&yard, room) - 1.5).abs() < 0.03,
        "{}",
        level(&yard, room)
    );
}

#[test]
fn a_cave_below_the_sea_that_keeps_it_out_is_dry_and_floats_nothing() {
    let floats = |keeps_out: bool| {
        let mut yard = Yard::empty();

        yard.put((at([0.0, -10.5, 0.0]), slab([10.0, 1.0, 10.0])));
        yard.put((
            at([0.0, -5.0, 0.0]),
            slab([100.0, 10.0, 100.0]),
            Fluid::default(),
        ));
        yard.put((
            at([0.0, -8.0, 0.0]),
            Basin {
                keeps_out,
                ..holding([8.0, 4.0, 8.0], 0.0)
            },
        ));

        let raft = yard.put((at([0.0, -9.5, 0.0]), wood([1.0; 3], 500.0), Body::default()));

        yard.steps(A_SECOND * 10);

        let over = water_over(&yard.world, DVec3::new(0.0, -8.0, 3.0));

        (yard.at(raft).y > -1.0, over)
    };

    assert_eq!(floats(false), (true, Some(8.0)));
    assert_eq!(floats(true), (false, None));
}

#[test]
fn a_gauge_tells_once_as_the_water_rises_over_it_and_once_as_it_falls_below() {
    let mut yard = Yard::empty();

    let room = yard.put((at([0.0, 1.0, 0.0]), holding([2.0, 2.0, 2.0], 0.0)));
    let gauge = yard.put_in(room, (at([0.0; 3]), Gauge::default()));
    let mut told = Vec::new();

    for step in 0..400 {
        let up = if step < 200 { 0.03 } else { -0.03 };

        yard.world.get_mut::<Basin>(room).expect("a basin").holds += up;
        yard.steps(1);
        told.extend(
            gauges_crossed(&mut yard.world)
                .into_iter()
                .map(|(which, is_under)| (which, is_under, (level(&yard, room) * 50.0).round())),
        );
    }

    assert_eq!(told, [(gauge, true, 50.0), (gauge, false, 50.0)]);
}

#[test]
fn one_that_is_told_of_its_water_runs_none_and_still_feels_the_stream() {
    let mut yard = Yard::empty();

    let full = yard.put((at([-5.0, 1.0, 0.0]), holding([10.0, 2.0, 10.0], 150.0)));
    let door = yard.put((
        Place {
            bearing: -90.0,
            ..at([0.0, 1.0, 0.0])
        },
        door(1.0, 2.0),
    ));

    yard.put((at([5.0, 1.0, 0.0]), holding([10.0, 2.0, 10.0], 20.0)));
    yard.world.resource_mut::<Basins>().are_told_of(true);
    yard.steps(A_SECOND);

    assert_eq!(holds(&yard, full), 150.0);
    assert!(runs(&yard, door).expect("it runs").metres_a_second > 3.0);
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_step_with_many_rooms_costs() {
    const STEPS: usize = 600;
    const STEPS_TO_REST: usize = 6_000;

    #[derive(Clone, Copy, Debug)]
    enum Holds {
        Nothing,
        ASheet,
        Amounts,
    }

    let step_of_the_middle = |yard: &mut Yard| {
        let mut milliseconds: Vec<f64> = (0..STEPS)
            .map(|_| {
                let began = Instant::now();

                yard.steps(1);
                began.elapsed().as_secs_f64() * 1000.0
            })
            .collect();

        milliseconds.sort_by(f64::total_cmp);
        milliseconds[STEPS / 2]
    };
    let two_rooms_with_a_door = |yard: &mut Yard, across: f64, crates: usize, holds: Holds| {
        yard.put((at([across, -0.25, 0.0]), slab([20.4, 0.5, 10.4])));

        for side in [-1.0, 1.0] {
            yard.put((at([across, 1.5, side * 5.1]), slab([20.0, 3.0, 0.2])));
            yard.put((at([across + side * 10.1, 1.5, 0.0]), slab([0.2, 3.0, 10.4])));
            yard.put((at([across, 1.5, side * 3.0]), slab([0.2, 3.0, 4.0])));

            for one in 0..crates {
                yard.put((
                    at([across + side * 5.0, 0.5, f64::from(one as u32) * 2.0 - 1.0]),
                    wood([0.8; 3], 400.0),
                    Body::default(),
                ));
            }

            if matches!(holds, Holds::Amounts) {
                yard.put((
                    at([across + side * 5.0, 1.5, 0.0]),
                    holding([10.0, 3.2, 10.0], 100.0 + side * 80.0),
                ));
            }
        }

        match holds {
            Holds::Nothing => {}

            Holds::ASheet => {
                yard.put((
                    at([across, 0.5, 0.0]),
                    slab([20.0, 1.0, 10.0]),
                    Fluid::default(),
                    Water {
                        wide: 20.0,
                        long: 10.0,
                        ..Water::default()
                    },
                ));
            }

            Holds::Amounts => {
                yard.put((
                    Place {
                        bearing: 90.0,
                        ..at([across, 1.0, 0.0])
                    },
                    door(2.0, 2.0),
                ));
            }
        }
    };

    for (pairs, crates) in [(1, 0), (10, 0), (100, 0), (100, 2)] {
        for holds in [Holds::Nothing, Holds::ASheet, Holds::Amounts] {
            let mut yard = Yard::empty();

            for pair in 0..pairs {
                two_rooms_with_a_door(&mut yard, f64::from(pair) * 30.0, crates, holds);
            }

            yard.steps(10);

            let at_first = step_of_the_middle(&mut yard);

            yard.steps(STEPS_TO_REST);

            let at_rest = step_of_the_middle(&mut yard);

            println!(
                "{} rooms, {crates} crates in each, {holds:?}: {at_first:.3} ms a step, {at_rest:.3} at rest",
                pairs * 2,
            );
        }
    }
}
