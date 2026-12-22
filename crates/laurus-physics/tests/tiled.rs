use std::time::Instant;

use bevy_ecs::{bundle::Bundle, entity::Entity};
use glam::{DVec3, Vec3};
use laurus_physics::{
    Body, Doing, Driving, Hearing, Moving, Past, Physics, Solid, Touches, Vehicle, Walker, Walking,
};
use laurus_scene::{Flat, Place, Tilemap, Tiles, Whole};

use crate::{
    vehicles::plain_car,
    yard::{A_SECOND, Yard, at, slab},
};

const FEELS: &str = "platform 3\nslope 0 0.5 4\nslope 0.5 1 5\nslope 1 0.5 6\nslope 0.5 0 7\n\
                     slope 0 1 8\nslope 1 0 9\nladder 10";
const HILLS: [&str; 3] = [
    ". . . . . . 4 5 1 1 1 6 7 . . . . . . . 8 1 1 9 . . . . . . . .",
    "1 1 1 1 1 1 1 1 1 1 1 1 1 3 3 3 3 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1",
    "1 1 1 1 1 1 1 1 1 1 1 1 1 . . . . 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1",
];
const LEVEL: [&str; 2] = [
    "1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1",
    "1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1",
];
const LONG: usize = 32;
const PADDED_TO: [usize; 2] = [100, 70];
const WITHOUT_A_BORDER: [usize; 2] = [0, 0];
const TILES_BEFORE_A_BORDER: usize = 64;
const ROWS_ABOVE_A_BORDER: usize = 63;
const TILES_LEFT_OF_A_BORDER: [usize; 3] = [7, 14, 25];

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

fn meshed() -> Solid {
    Solid {
        shape: "mesh".to_owned(),
        ..Solid::default()
    }
}

fn padded(rows: &[&str], [left, above]: [usize; 2]) -> String {
    let [wide, high] = PADDED_TO;
    let bare = |many: usize| ". ".repeat(many);

    (0..high)
        .map(
            |row| match row.checked_sub(above).and_then(|row| rows.get(row)) {
                Some(row) => format!("{}{row} {}", bare(left), bare(wide - left - LONG)),
                None => bare(wide),
            },
        )
        .collect::<Vec<_>>()
        .join("\n")
}

fn stretch(rows: &[&str], [left, above]: [usize; 2], solid: &Solid) -> impl Bundle {
    (
        at([-(left as f64), above as f64, 0.0]),
        Tilemap {
            tiles: padded(rows, [left, above]).into(),
            feels: FEELS.to_owned(),
            ..Tilemap::default()
        },
        solid.clone(),
    )
}

fn ground(wide: usize, high: usize) -> Tiles {
    Tiles::read(&vec!["1 ".repeat(wide); high].join("\n")).expect("a grid")
}

fn paints(yard: &mut Yard, map: Entity, tiles: &Tiles) {
    yard.world.get_mut::<Tilemap>(map).expect("a tilemap").tiles = tiles.clone().into();
}

fn moving(yard: &Yard, of: Entity) -> Moving {
    *yard.world.get::<Moving>(of).expect("it moves")
}

fn shoved(yard: &mut Yard, what: Entity, velocity: Vec3) {
    yard.world.entity_mut(what).insert(Moving {
        velocity,
        spin: Vec3::ZERO,
    });
}

fn sleeps(yard: &Yard, what: Entity) -> bool {
    moving(yard, what) == Moving::default()
}

struct Slid<'a> {
    rows: &'a [&'a str],
    what: &'a Solid,
    from: [f64; 2],
    speed: f32,
    steps: usize,
}

impl Slid<'_> {
    fn over(&self, padding: [usize; 2]) -> Vec<(DVec3, Moving)> {
        let mut yard = flat(true);
        let ground = Solid {
            friction: self.what.friction,
            ..meshed()
        };

        yard.put(stretch(self.rows, padding, &ground));

        let [x, y] = self.from;

        let body = yard.put((at([x, y, 0.0]), self.what.clone(), Body::default()));

        yard.steps(2);
        shoved(&mut yard, body, Vec3::X * self.speed);

        (0..self.steps)
            .map(|_| {
                yard.steps(1);
                (yard.at(body), moving(&yard, body))
            })
            .take_while(|(at, _)| (0.5..LONG as f64 - 0.5).contains(&at.x))
            .collect()
    }

    fn strays_most_past(&self, borders: &[usize]) -> f64 {
        let whole = self.over(WITHOUT_A_BORDER);

        borders
            .iter()
            .flat_map(|left| {
                let cut = self.over([TILES_BEFORE_A_BORDER - left, ROWS_ABOVE_A_BORDER]);

                assert_eq!(cut.len(), whole.len());

                whole
                    .iter()
                    .zip(cut)
                    .map(|((one, _), (other, _))| one.distance(other))
                    .collect::<Vec<_>>()
            })
            .fold(0.0, f64::max)
    }
}

#[test]
fn what_slides_over_a_border_of_level_ground_goes_as_it_does_where_there_is_none() {
    let shaped = |shape: &str, size: [f64; 3], friction: f32| Solid {
        shape: shape.to_owned(),
        friction,
        ..slab(size)
    };

    for what in [
        shaped("box", [0.6, 0.6, 1.0], 0.0),
        shaped("box", [2.3, 0.4, 1.0], 0.0),
        shaped("box", [0.15, 0.15, 1.0], 0.0),
        shaped("box", [0.6, 0.6, 1.0], 0.4),
        shaped("ball", [0.6, 0.6, 0.6], 0.7),
        shaped("ball", [0.3, 0.3, 0.3], 0.0),
    ] {
        for speed in [4.0_f32, 14.0, 45.0] {
            for way in [1.0_f32, -1.0] {
                let slid = Slid {
                    rows: &LEVEL,
                    what: &what,
                    from: [
                        if way > 0.0 { 1.7 } else { 30.3 },
                        what.size[1] / 2.0 + 1e-3,
                    ],
                    speed: speed * way,
                    steps: A_SECOND * 2,
                };
                let strays = slid.strays_most_past(&TILES_LEFT_OF_A_BORDER);

                assert!(strays < 1e-3, "{what:?} {speed} {way} {strays}");
            }
        }
    }
}

#[test]
fn a_ball_rolls_over_a_border_in_a_slope_a_ledge_or_a_platform_as_it_does_where_there_is_none() {
    let ball = Solid {
        shape: "ball".to_owned(),
        friction: 0.7,
        ..slab([0.6, 0.6, 0.6])
    };

    for speed in [2.0_f32, 5.0, 9.0] {
        for way in [1.0_f32, -1.0] {
            let slid = Slid {
                rows: &HILLS,
                what: &ball,
                from: [if way > 0.0 { 1.7 } else { 30.3 }, -1.0 + 0.3 + 1e-3],
                speed: speed * way,
                steps: A_SECOND * 2,
            };
            let borders: Vec<usize> = (2..LONG - 1).step_by(4).collect();

            let strays = slid.strays_most_past(&borders);

            assert!(strays < 0.15, "{speed} {way} {strays}");
        }
    }
}

#[test]
fn a_walker_crosses_a_border_anywhere_in_hills_and_platforms_as_it_does_where_there_is_none() {
    let walks = |padding: [usize; 2], speed: f32, way: f32| -> Vec<DVec3> {
        let mut yard = flat(true);

        yard.put(stretch(&HILLS, padding, &meshed()));

        let walker = yard.put((
            at([if way > 0.0 { 1.0 } else { 31.0 }, -1.0, 0.0]),
            Walker {
                height: 1.2,
                width: 0.5,
                step: 0.2,
                ..Walker::default()
            },
        ));

        yard.walks(walker, [0.0; 3], 10);

        (0..(29.0 / speed * A_SECOND as f32) as usize)
            .map(|_| {
                yard.walks(walker, [speed * way, 0.0, 0.0], 1);

                assert_eq!(yard.does(walker), Doing::OnFoot, "{speed} {way}");
                yard.at(walker)
            })
            .collect()
    };

    for speed in [3.0_f32, 9.0] {
        for way in [1.0_f32, -1.0] {
            let whole = walks(WITHOUT_A_BORDER, speed, way);

            for left in (1..LONG).step_by(4) {
                let cut = walks(
                    [TILES_BEFORE_A_BORDER - left, ROWS_ABOVE_A_BORDER],
                    speed,
                    way,
                );

                for (one, other) in whole.iter().zip(cut) {
                    assert!(
                        one.distance(other) < 1e-3,
                        "{speed} {way} {left} {one} {other}"
                    );
                }
            }
        }
    }
}

#[test]
fn what_is_pressed_along_a_wall_seen_from_above_passes_a_border_as_it_does_where_there_is_none() {
    let slides = |padding: [usize; 2], speed: f32| -> Vec<DVec3> {
        let mut yard = flat(false);
        let icy = Solid {
            friction: 0.0,
            ..meshed()
        };

        yard.put(stretch(&LEVEL, padding, &icy));

        let body = yard.put((
            at([1.7, 0.31, 0.0]),
            Solid {
                friction: 0.0,
                ..slab([0.6, 0.6, 1.0])
            },
            Body::default(),
        ));

        yard.steps(2);

        (0..A_SECOND)
            .map(|_| {
                shoved(&mut yard, body, Vec3::new(speed, -1.0, 0.0));
                yard.steps(1);
                yard.at(body)
            })
            .collect()
    };

    for speed in [3.0_f32, 12.0, 25.0] {
        let whole = slides(WITHOUT_A_BORDER, speed);

        assert!(whole[A_SECOND - 1].x > f64::from(speed) * 0.95);

        for left in TILES_LEFT_OF_A_BORDER {
            let cut = slides([TILES_BEFORE_A_BORDER - left, ROWS_ABOVE_A_BORDER], speed);

            for (one, other) in whole.iter().zip(cut) {
                assert!(one.distance(other) < 1e-3, "{speed} {left} {one} {other}");
            }
        }
    }
}

#[test]
fn a_car_drives_over_a_border_in_a_map_as_deep_as_a_road_as_it_does_where_there_is_none() {
    let drives = |padding: [usize; 2]| -> Vec<DVec3> {
        let mut yard = Yard::empty();
        let road = Solid {
            size: [1.0, 1.0, 12.0],
            ..meshed()
        };

        yard.put(stretch(&LEVEL, padding, &road));

        let car = plain_car(
            &mut yard,
            Place {
                bearing: 90.0,
                ..at([4.0, 0.6, 0.0])
            },
            Vehicle::default(),
            false,
        );

        (0..A_SECOND * 4)
            .map(|_| {
                yard.world
                    .get_mut::<Driving>(car)
                    .expect("it drives")
                    .throttle = 1.0;
                yard.steps(1);
                yard.at(car)
            })
            .take_while(|at| (3.0..28.0).contains(&at.x))
            .collect()
    };

    let whole = drives(WITHOUT_A_BORDER);

    assert!(whole.last().expect("it drove").x > 12.0, "{whole:?}");

    for left in TILES_LEFT_OF_A_BORDER {
        let cut = drives([TILES_BEFORE_A_BORDER - left, ROWS_ABOVE_A_BORDER]);

        for (one, other) in whole.iter().zip(cut) {
            assert!(one.distance(other) < 1e-2, "{left} {one} {other}");
        }
    }
}

#[test]
fn what_stands_on_tiles_taken_away_falls_and_what_lies_where_tiles_come_is_woken() {
    let mut yard = flat(true);
    let mut tiles = ground(100, 80);

    for column in 30..34 {
        for row in 0..4 {
            tiles.put([column, row], None);
        }
    }

    yard.put((at([32.0, -1.5, 0.0]), slab([3.0, 0.2, 1.0])));

    let map = yard.put((
        at([0.0, 0.0, 0.0]),
        Tilemap {
            tiles: tiles.clone().into(),
            ..Tilemap::default()
        },
        meshed(),
    ));
    let crate_ = |yard: &mut Yard, x: f64, y: f64| {
        yard.put((at([x, y, 0.0]), slab([0.6, 0.6, 1.0]), Body::default()))
    };
    let standing = crate_(&mut yard, 10.5, 0.31);
    let beside = crate_(&mut yard, 50.5, 0.31);
    let on_a_shelf = crate_(&mut yard, 33.15, -1.09);

    yard.steps(A_SECOND * 4);

    assert!([standing, beside, on_a_shelf].map(|one| sleeps(&yard, one)) == [true; 3]);

    for row in 0..5 {
        tiles.put([10, row], None);
    }

    tiles.put([32, 1], Some(1));
    paints(&mut yard, map, &tiles);
    yard.steps(A_SECOND * 2);

    let ends = [standing, beside, on_a_shelf].map(|one| yard.at(one));

    assert!((ends[0].y + 4.7).abs() < 0.02, "{}", ends[0]);
    assert!((ends[1].y - 0.3).abs() < 0.02, "{}", ends[1]);
    assert!(ends[2].x > 33.29, "{}", ends[2]);
}

#[test]
fn a_crate_at_rest_stays_while_tiles_beside_and_far_below_it_are_painted_every_step() {
    let mut yard = flat(true);
    let mut tiles = ground(100, 80);

    let map = yard.put((
        Place::default(),
        Tilemap {
            tiles: tiles.clone().into(),
            ..Tilemap::default()
        },
        meshed(),
    ));
    let rests = yard.put((
        at([63.8, 0.31, 0.0]),
        slab([0.6, 0.6, 1.0]),
        Body::default(),
    ));

    yard.steps(A_SECOND);

    let before = yard.at(rests);

    for step in 0..A_SECOND * 4 {
        let tile = (step % 2 == 1).then_some(1);

        tiles.put([66, 0], tile);
        tiles.put([63, 3], tile);
        paints(&mut yard, map, &tiles);
        yard.steps(1);

        assert!(yard.at(rests).distance(before) < 2e-3, "{step}");
    }

    assert!(yard.world.resource::<Touches>().ended.is_empty());
}

#[test]
fn a_map_is_told_as_one_thing_met_once_however_many_blocks_are_crossed_or_painted() {
    let mut yard = flat(true);
    let mut tiles = ground(90, 4);

    for column in [40, 41, 60] {
        tiles.put([column, 0], Some(3));
    }

    let map = yard.put((
        Place::default(),
        Tilemap {
            tiles: tiles.clone().into(),
            feels: FEELS.to_owned(),
            ..Tilemap::default()
        },
        Solid {
            friction: 0.0,
            ..meshed()
        },
    ));
    let slides = yard.put((
        at([20.0, 0.301, 0.0]),
        Solid {
            friction: 0.0,
            ..slab([0.6, 0.6, 1.0])
        },
        Body::default(),
    ));
    let mut began = 0;
    let mut ended = 0;

    for step in 0..A_SECOND * 5 {
        shoved(&mut yard, slides, Vec3::X * 12.0);

        if step % 7 == 0 {
            tiles.put([25 + step / 7, 0], Some(2));
            tiles.put([25 + step / 7, 2], None);
            paints(&mut yard, map, &tiles);
        }

        yard.steps(1);

        let touches = yard.world.resource::<Touches>();

        began += touches.began.len();
        ended += touches.ended.len();

        for pair in &touches.began {
            assert!(pair.contains(&map) && pair.contains(&slides));
        }
    }

    assert_eq!([began, ended], [1, 0]);

    yard.steps(1);
    paints(
        &mut yard,
        map,
        &Tiles::read(&vec![". ".repeat(90); 4].join("\n")).expect("a grid"),
    );
    yard.steps(1);

    assert_eq!(yard.world.resource::<Touches>().ended, [[map, slides]]);
}

#[test]
fn a_sound_goes_through_the_ground_of_a_map_once_whatever_blocks_and_caves_it_goes_over() {
    let mut yard = flat(true);
    let mut tiles = ground(200, 80);

    for column in (0..200).step_by(9) {
        for row in 0..80 {
            tiles.put([column, row], None);
        }
    }

    let map = yard.put((
        Place::default(),
        Tilemap {
            tiles: tiles.into(),
            ..Tilemap::default()
        },
        meshed(),
    ));

    yard.steps(1);

    let crossed = Hearing::by_the_solids(yard.world.resource::<Physics>(), None).crossed(
        DVec3::new(-5.0, -10.5, 0.0),
        DVec3::X,
        300.0,
        8,
    );

    assert_eq!(crossed.len(), 1);
    assert_eq!(crossed[0].met.entity, map);
}

fn met_from_all_over(yard: &Yard) -> Vec<Option<[i64; 2]>> {
    let physics = yard.world.resource::<Physics>();

    (0..60)
        .flat_map(|along| {
            let along = f64::from(along) * 1.8 - 4.0;

            [
                (DVec3::new(along, 20.0, 0.0), Vec3::NEG_Y),
                (DVec3::new(-20.0, 5.0 - along, 0.0), Vec3::X),
                (DVec3::new(along, 20.0, 0.0), Vec3::new(0.4, -1.0, 0.0)),
            ]
        })
        .map(|(from, toward)| {
            physics
                .ray(from, toward, 200.0, Past::default())
                .map(|met| [met.at.x, met.at.y].map(|at| (at * 1.0e5).round() as i64))
        })
        .collect()
}

#[test]
fn a_map_painted_moved_and_told_to_feel_otherwise_is_felt_as_one_put_there_afresh() {
    let mut dice = Dice(77);
    let mut tiles = ground(100, 80);
    let mut yard = flat(true);

    let of = |tiles: &Tiles, feels: &str, metres: f32| Tilemap {
        tiles: tiles.clone().into(),
        feels: feels.to_owned(),
        metres,
        ..Tilemap::default()
    };
    let map = yard.put((Place::default(), of(&tiles, FEELS, 1.0), meshed()));
    let (mut place, mut feels, mut metres) = (Place::default(), FEELS, 1.0);

    for round in 0..24 {
        for _ in 0..6 {
            let from = [dice.under(100), dice.under(80)];
            let tile = u32::try_from(dice.under(9)).ok().filter(|tile| *tile > 0);

            for column in from[0]..(from[0] + 6).min(100) {
                tiles.put([column, from[1]], tile);
            }
        }

        match round % 6 {
            2 => place.at[0] += 0.25,
            3 => feels = if feels == FEELS { "open 1" } else { FEELS },
            4 => metres = 1.5 - metres,
            5 => tiles = ground(100 + round, 80),
            _ => {}
        }

        yard.world.entity_mut(map).insert(place.clone());
        *yard.world.get_mut::<Tilemap>(map).expect("a tilemap") = of(&tiles, feels, metres);
        yard.steps(1);

        let mut afresh = flat(true);

        afresh.put((place.clone(), of(&tiles, feels, metres), meshed()));
        afresh.steps(1);

        assert_eq!(
            met_from_all_over(&yard),
            met_from_all_over(&afresh),
            "{round}"
        );
    }
}

#[test]
fn a_map_that_is_led_carries_its_tiles_and_is_painted_as_it_goes() {
    let mut yard = flat(true);
    let mut tiles = ground(40, 2);

    let map = yard.put((
        Place::default(),
        Tilemap {
            tiles: tiles.clone().into(),
            ..Tilemap::default()
        },
        meshed(),
        Body::default().led(),
    ));
    let walker = yard.put((at([33.5, 0.0, 0.0]), Walker::default()));

    yard.walks(walker, [0.0; 3], 10);

    for step in 1..=A_SECOND {
        yard.world.get_mut::<Place>(map).expect("a place").at[1] = step as f64 / 60.0;

        if step == 30 {
            tiles.put([3, 0], None);
            paints(&mut yard, map, &tiles);
        }

        yard.walks(walker, [0.0; 3], 1);
    }

    let stood = yard.at(walker).y;

    tiles.put([33, 0], None);
    tiles.put([33, 1], None);
    paints(&mut yard, map, &tiles);
    yard.walks(walker, [0.0; 3], A_SECOND);

    let is_met = |yard: &Yard| {
        yard.world
            .resource::<Physics>()
            .ray(
                DVec3::new(20.5, 9.0, 0.0),
                Vec3::NEG_Y,
                20.0,
                Past::default(),
            )
            .is_some()
    };

    assert!(is_met(&yard));

    yard.world.entity_mut(map).insert(Body::default());
    tiles.put([5, 0], None);
    paints(&mut yard, map, &tiles);
    yard.steps(1);

    assert!(!is_met(&yard), "a loose body is no mesh");
    assert!((stood - 1.0).abs() < 0.05, "{stood}");
    assert!(yard.at(walker).y < 0.0, "{}", yard.at(walker));
    assert!(yard.world.get::<Walking>(walker).is_some());
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_it_costs_to_paint_a_tile_of_a_solid_map_every_step() {
    for side in [256, 1024, 4096] {
        let mut yard = flat(true);
        let mut tiles = ground(side, side);

        for row in 0..side {
            for column in 0..side {
                let is_a_cave = (column / 8 * 7 + row / 8 * 13).is_multiple_of(16);
                let is_sky = row < 24 + (column / 5) % 9;

                if is_a_cave || is_sky {
                    tiles.put([column, row], None);
                }
            }
        }

        let map = yard.put((
            Place::default(),
            Tilemap {
                tiles: tiles.clone().into(),
                ..Tilemap::default()
            },
            meshed(),
        ));

        for along in 0..20 {
            yard.put((
                at([40.0 + f64::from(along), -20.0, 0.0]),
                slab([0.6, 0.6, 1.0]),
                Body::default(),
            ));
        }

        let begun = Instant::now();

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
                        paints(&mut yard, map, &tiles);
                    }

                    let begun = Instant::now();

                    yard.steps(1);
                    begun.elapsed().as_secs_f64() * 1e3
                })
                .collect();

            took.sort_by(f64::total_cmp);
            [took[took.len() / 2], took[took.len() - 1]]
        };

        for _ in 0..3 {
            let [still, painted] = [timed(false), timed(true)];

            println!(
                "{side}: made in {began_in:?}, a step {still:.3?} ms, painted {painted:.3?} \
                 in the middle and at worst"
            );
        }
    }
}
