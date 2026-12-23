use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    time::Instant,
};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, query::With};
use glam::{DVec3, Vec3};
use laurus_asset::{InLevels, MOST_CHIPS};
use laurus_physics::{Blow, Body, Breaks, Moving, Shard, Solid};
use laurus_scene::{Clock, Lamp, Model as Wears, Place, Scene, Standing, Written};
use laurus_script::{Script, Scripts};
use toml::Table;

use super::{
    A_SIXTIETH, FAST, RATES, asks, back_from, begun, entity, id, is_broken, knows_its_pieces, lie,
    no_script_failed, plays_until, scene_of, section, shards_of, spins_with,
};
use crate::{
    breaking::{MOST_LOOSE_PIECES, is_struck},
    game::{Game, Taped},
    models::broken::{Cut, Cuttings},
    motion::stands_now,
};

const FLOORS: &str = r#"
laurus = "scene"
version = 1

[entities.ground]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.first]
place = { at = [0.0, 6.2, 0.0], pitch = 90.0 }
model.file = "models/wall.glb"
solid.size = [4.0, 2.4, 0.24]
breaks = { struck_over = 150.0, pieces = 24, seed = 3, reaches = 3.0, goes_after = 0.0, further = 1, further_into = 4, further_over = 120.0 }

[entities.second]
place = { at = [0.0, 3.6, 0.0], pitch = 90.0 }
model.file = "models/wall.glb"
solid.size = [4.0, 2.4, 0.24]
breaks = { struck_over = 150.0, pieces = 24, seed = 4, reaches = 3.0, goes_after = 0.0, further = 1, further_into = 4, further_over = 120.0 }

[entities.third]
place = { at = [0.0, 1.0, 0.0], pitch = 90.0 }
model.file = "models/wall.glb"
solid.size = [4.0, 2.4, 0.24]
breaks = { struck_over = 150.0, pieces = 24, seed = 5, reaches = 3.0, goes_after = 0.0, further = 1, further_into = 4, further_over = 120.0 }
"#;

const DROPPED: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.dropped]
place = { at = [0.0, 6.0, 0.0], bearing = 30.0, pitch = 20.0 }
model.file = "models/crate.glb"
solid.density = 180.0
body = {}
breaks = { struck_over = 250.0, pieces = 12, seed = 8, goes_after = 0.0, further = 2, further_into = 4, further_over = 15.0 }
"#;

const HALVES_OVER_A_PANE: &str = r#"
laurus = "scene"
version = 1

[entities.halves]
place.at = [0.0, 6.0, 0.0]
model.file = "models/crate.glb"
solid.density = 180.0
body = {}
breaks = { is_broken = true, pieces = 2, seed = 8, goes_after = 0.0, further = 1, further_into = 4, further_over = 5.0 }

[entities.pane]
place = { at = [0.0, 1.0, 0.0], pitch = 90.0 }
model.file = "models/wall.glb"
solid = { size = [4.0, 2.4, 0.24], density = 60.0 }
breaks = { struck_over = 5.0, pieces = 24, seed = 4, reaches = 3.0, goes_after = 0.0 }
"#;

const FLOORS_OF_THE_HOUSE: [&str; 3] = ["first", "second", "third"];
const ALL_HAS_FALLEN_AT: u64 = 240;
const HARD: f64 = 400.0;
const HARDER_THAN_ANY_FALL: f64 = 1500.0;
const GRAVITY: f64 = 9.81;
const SHARE_PRESSING_APART_GIVES: f64 = 0.004;
const SHARE_BREAKING_MAY_GIVE: f64 = 1e-5;

fn is_blown(game: &mut Game, what: Entity, impulse: DVec3) -> bool {
    let at = stands_now(&game.world, what).at;

    is_struck(&mut game.world, what, Blow { at, impulse })
}

fn first_gives_way(scene: &Scene) -> Game {
    let mut game = begun(scene);

    let first = entity(&game, "first");

    assert!(is_blown(&mut game, first, DVec3::Y * -HARD));

    game
}

fn kilograms_of(game: &Game, piece: Entity) -> Option<f64> {
    game.world.get::<Body>(piece)?.kilograms.map(f64::from)
}

fn kilograms_of_all(game: &mut Game, name: &str) -> f64 {
    let pieces = shards_of(game, name);

    pieces
        .into_iter()
        .filter_map(|(piece, _)| kilograms_of(game, piece))
        .sum()
}

fn a_crate_breaks_into(game: &Game, shard: &Shard) -> Vec<u32> {
    let dress = Wears {
        file: "models/crate.glb".to_owned(),
        ..Wears::default()
    }
    .dress();

    let Some(Cut::Into(chips)) = game.world.resource::<Cuttings>().of(dress, shard.cuts()) else {
        panic!("it was cut");
    };

    chips
        .pieces_of(shard.number as usize)
        .map(|number| number as u32)
        .collect()
}

fn piece(game: &mut Game, name: &str, number: u32) -> Option<(Entity, Shard)> {
    shards_of(game, name)
        .into_iter()
        .find(|(_, shard)| shard.number == number)
}

#[test]
fn a_piece_struck_hard_breaks_into_smaller_ones_down_to_the_size_said_and_no_further() {
    let mut scene = scene_of(DROPPED);

    asks(&mut scene, "dropped", |breaks| {
        breaks.is_broken = true;
        breaks.further_over = HARDER_THAN_ANY_FALL as f32;
    });

    let mut game = begun(&scene);

    plays_until(&mut game, A_SIXTIETH, 120);

    let whole = kilograms_of_all(&mut game, "dropped");
    let mut there: BTreeSet<u32> = (0..12).collect();
    let mut number = 0;

    for level in 0..=2 {
        let (struck, shard) = piece(&mut game, "dropped", number).expect("a piece");

        let weighed = kilograms_of(&game, struck).expect("it is weighed");
        let into = a_crate_breaks_into(&game, &shard);

        assert_eq!(into.len(), if level < 2 { 4 } else { 0 });
        assert!(!is_blown(
            &mut game,
            struck,
            DVec3::Y * (HARDER_THAN_ANY_FALL - 1.0)
        ));

        game.advance(A_SIXTIETH);

        assert_eq!(
            is_blown(&mut game, struck, DVec3::Y * HARDER_THAN_ANY_FALL),
            level < 2
        );

        game.advance(A_SIXTIETH);

        let all: BTreeSet<u32> = shards_of(&mut game, "dropped")
            .into_iter()
            .map(|(_, shard)| shard.number)
            .collect();

        if level < 2 {
            let of_its_pieces: f64 = into
                .iter()
                .filter_map(|number| {
                    let (piece, _) = piece(&mut game, "dropped", *number)?;

                    kilograms_of(&game, piece)
                })
                .sum();

            there.remove(&number);
            there.extend(&into);
            number = into[0];

            assert!((of_its_pieces - weighed).abs() < 1e-3 * weighed);
        }

        assert_eq!(all, there);
    }

    let together = kilograms_of_all(&mut game, "dropped");

    assert!((together - whole).abs() < 1e-3 * whole, "{together}");
}

#[test]
fn pieces_that_do_not_say_they_break_further_lie_as_they_came_loose_however_hard_they_are_struck() {
    let mut scene = scene_of(DROPPED);

    asks(&mut scene, "dropped", |breaks| breaks.further = 0);

    let mut game = begun(&scene);

    plays_until(&mut game, A_SIXTIETH, 120);

    for (piece, _) in shards_of(&mut game, "dropped") {
        is_blown(&mut game, piece, DVec3::Y * -4.0 * HARD);
    }

    plays_until(&mut game, A_SIXTIETH, 130);

    assert!(is_broken(&game, "dropped"));
    assert_eq!(shards_of(&mut game, "dropped").len(), 12);
}

#[test]
fn what_comes_down_breaks_again_only_where_its_pieces_strike_hard_enough() {
    let pieces_after = |further_over: f32| {
        let mut scene = scene_of(DROPPED);

        asks(&mut scene, "dropped", |breaks| {
            breaks.further_over = further_over;
        });

        let mut game = begun(&scene);

        plays_until(&mut game, A_SIXTIETH, ALL_HAS_FALLEN_AT);
        shards_of(&mut game, "dropped").len()
    };

    let [hard, soft] = [5000.0, 15.0].map(pieces_after);

    assert_eq!(hard, 12);
    assert!(soft > hard && soft < 12 * 4 * 4, "{soft}");
}

#[test]
fn each_of_three_floors_is_broken_by_the_pieces_of_the_one_above_it() {
    let mut game = first_gives_way(&scene_of(FLOORS));
    let mut broke_at = BTreeMap::new();

    while game.world.resource::<Clock>().steps < ALL_HAS_FALLEN_AT {
        game.advance(A_SIXTIETH);

        for floor in FLOORS_OF_THE_HOUSE {
            if is_broken(&game, floor) {
                let now = game.world.resource::<Clock>().steps;

                broke_at.entry(floor).or_insert(now);
            }
        }
    }

    let [first, second, third] =
        FLOORS_OF_THE_HOUSE.map(|floor| *broke_at.get(floor).expect("it broke"));

    assert!(first + 10 < second && second + 10 < third, "{broke_at:?}");

    let mut alone = begun(&scene_of(FLOORS));

    plays_until(&mut alone, A_SIXTIETH, ALL_HAS_FALLEN_AT);

    for floor in FLOORS_OF_THE_HOUSE {
        assert!(!is_broken(&alone, floor), "nothing falls on {floor}");
    }
}

fn joules_of_what_is_loose(game: &mut Game) -> f64 {
    let mut bodies = game.world.query_filtered::<(Entity, &Body), With<Moving>>();

    let bodies: Vec<(Entity, f64)> = bodies
        .iter(&game.world)
        .filter_map(|(entity, body)| Some((entity, f64::from(body.kilograms?))))
        .collect();

    bodies
        .into_iter()
        .map(|(entity, kilograms)| {
            let moving = game.world.get::<Moving>(entity).copied();
            let speed = moving.unwrap_or_default().velocity.as_dvec3();
            let high = stands_now(&game.world, entity).at.y;

            kilograms * (0.5 * speed.length_squared() + GRAVITY * high) + spins_with(game, entity)
        })
        .sum()
}

fn joules_of_what_stands(game: &mut Game) -> f64 {
    const KILOGRAMS_OF_A_FLOOR: f64 = 4.0 * 2.4 * 0.24 * 1000.0;

    FLOORS_OF_THE_HOUSE
        .into_iter()
        .filter(|floor| !is_broken(game, floor))
        .map(|floor| {
            let high = stands_now(&game.world, entity(game, floor)).at.y;

            KILOGRAMS_OF_A_FLOOR * GRAVITY * high
        })
        .sum()
}

fn all_numbers(game: &mut Game) -> BTreeSet<(u32, u32)> {
    lie(game)
        .into_iter()
        .map(|(seed, number, ..)| (seed, number))
        .collect()
}

#[test]
fn a_chain_of_floors_never_has_more_energy_than_its_height_gave_it() {
    for frame in RATES {
        let mut game = first_gives_way(&scene_of(FLOORS));

        let mut left = f64::INFINITY;
        let mut most = 0.0;
        let mut there = BTreeSet::new();
        let mut broke_with_what_broke_it = 0;

        game.advance(frame);

        while game.world.resource::<Clock>().steps < ALL_HAS_FALLEN_AT {
            let broken_before = FLOORS_OF_THE_HOUSE.map(|floor| is_broken(&game, floor));

            game.advance(frame);

            let broken = FLOORS_OF_THE_HOUSE.map(|floor| is_broken(&game, floor));
            let before = mem::replace(&mut there, all_numbers(&mut game));

            if broken != broken_before && !before.is_subset(&there) {
                broke_with_what_broke_it += 1;
            }

            let share = if before.is_superset(&there) {
                SHARE_PRESSING_APART_GIVES
            } else {
                SHARE_BREAKING_MAY_GIVE
            };

            let joules = joules_of_what_is_loose(&mut game) + joules_of_what_stands(&mut game);

            most = f64::max(most, joules);

            assert!(joules <= left + most * share, "{joules} after {left}");

            left = left.min(joules);
        }

        assert!(broke_with_what_broke_it > 0);
        assert!(left < 0.25 * most, "{left} of {most}");
    }
}

#[test]
fn a_piece_that_breaks_as_it_breaks_something_goes_through_it_with_no_more_than_it_brought() {
    const KILOGRAMS_OF_THE_PANE: f64 = 4.0 * 2.4 * 0.24 * 60.0;
    const SHARE_GOING_THROUGH_LEAVES: f64 = 0.65;

    let mut game = begun(&scene_of(HALVES_OVER_A_PANE));

    game.advance(A_SIXTIETH);

    let high = stands_now(&game.world, entity(&game, "pane")).at.y;
    let mut brought = 0.0;

    while !is_broken(&game, "pane") {
        assert!(game.world.resource::<Clock>().steps < ALL_HAS_FALLEN_AT);

        brought = joules_of_what_is_loose(&mut game);
        game.advance(A_SIXTIETH);
    }

    let stood = KILOGRAMS_OF_THE_PANE * GRAVITY * high;
    let left = joules_of_what_is_loose(&mut game) - stood;

    assert!(shards_of(&mut game, "halves").len() > 2);
    assert!(left <= brought, "{left} of {brought}");
    assert!(
        left > SHARE_GOING_THROUGH_LEAVES * brought,
        "{left} of {brought}"
    );
}

#[test]
fn pieces_that_break_again_lie_the_same_to_the_bit_at_every_frame_rate_and_on_a_tape() {
    for text in [FLOORS, DROPPED] {
        let scene = scene_of(text);
        let begun = || {
            if text == FLOORS {
                first_gives_way(&scene)
            } else {
                begun(&scene)
            }
        };

        let [slowest, sixtieth, fast] = RATES.map(|frame| {
            let mut game = begun();

            plays_until(&mut game, frame, ALL_HAS_FALLEN_AT);
            lie(&mut game)
        });

        let mut game = begun();
        let mut again = begun();

        game.record();
        plays_until(&mut game, FAST, 150);

        let tape: Vec<Taped> = game.recorded();

        for taped in &tape {
            again.replay(taped);
        }

        assert!(slowest.iter().any(|(_, number, ..)| *number >= 24));
        assert!(slowest == sixtieth && sixtieth == fast);
        assert_eq!(lie(&mut game), lie(&mut again));
    }
}

#[test]
fn what_broke_again_comes_back_from_a_save_and_what_was_about_to_does_so_after_it() {
    let scene = scene_of(DROPPED);
    let mut game = begun(&scene);

    while shards_of(&mut game, "dropped")
        .iter()
        .all(|(_, shard)| shard.number < 12)
    {
        assert!(game.world.resource::<Clock>().steps < ALL_HAS_FALLEN_AT);

        game.advance(A_SIXTIETH);
    }

    let midway = game.world.resource::<Clock>().steps;
    let (due, shard) = shards_of(&mut game, "dropped")
        .into_iter()
        .find(|(_, shard)| shard.number < 12)
        .expect("a piece yet whole");
    let number = shard.number;
    let into: BTreeSet<u32> = a_crate_breaks_into(&game, &shard).into_iter().collect();

    assert!(is_blown(&mut game, due, DVec3::Y * -HARD));

    let section = section(&mut game, &scene);
    let read: Table = section.to_string().parse().expect("toml");
    let mut back = back_from(&read, &scene, midway);

    assert_eq!(lie(&mut back), lie(&mut game));

    for game in [&mut game, &mut back] {
        game.advance(A_SIXTIETH);
    }

    for game in [&mut game, &mut back] {
        let numbers: BTreeSet<u32> = shards_of(game, "dropped")
            .into_iter()
            .map(|(_, shard)| shard.number)
            .collect();

        assert!(!numbers.contains(&number));
        assert!(into.is_subset(&numbers), "{into:?} of {numbers:?}");
    }

    plays_until(&mut back, A_SIXTIETH, midway + ALL_HAS_FALLEN_AT);
    no_script_failed(&back);
}

#[test]
fn a_save_that_says_nothing_of_breaking_further_comes_back_as_it_lay() {
    let mut scene = scene_of(DROPPED);

    asks(&mut scene, "dropped", |breaks| {
        *breaks = Breaks {
            struck_over: breaks.struck_over,
            goes_after: 0.0,
            ..Breaks::default()
        };
    });

    let mut game = begun(&scene);

    plays_until(&mut game, A_SIXTIETH, ALL_HAS_FALLEN_AT);

    let section = section(&mut game, &scene).to_string();

    assert!(!section.contains("further"), "{section}");

    let read: Table = section.parse().expect("toml");
    let mut back = back_from(&read, &scene, ALL_HAS_FALLEN_AT);

    assert_eq!(lie(&mut back), lie(&mut game));
}

#[test]
fn what_hung_from_a_piece_hangs_from_the_one_of_its_pieces_it_was_at() {
    let mut scene = scene_of(DROPPED);

    asks(&mut scene, "dropped", |breaks| {
        breaks.is_broken = true;
        breaks.further_over = HARDER_THAN_ANY_FALL as f32;
    });

    let mut game = begun(&scene);

    plays_until(&mut game, A_SIXTIETH, 90);

    let (hung_from, _) = piece(&mut game, "dropped", 3).expect("a piece");
    let lamp = game
        .world
        .spawn((
            Lamp::default(),
            Place::default(),
            Standing::default(),
            ChildOf(hung_from),
        ))
        .id();

    game.advance(A_SIXTIETH);

    let hung = stands_now(&game.world, lamp).at;

    assert!(is_blown(
        &mut game,
        hung_from,
        DVec3::Y * HARDER_THAN_ANY_FALL
    ));

    game.advance(A_SIXTIETH);

    let above = game.world.get::<ChildOf>(lamp).expect("it hangs").parent();
    let shard = game.world.get::<Shard>(above).expect("from a piece");

    assert!(shard.number >= 12);
    assert!(stands_now(&game.world, lamp).at.distance(hung) < 0.2);
    assert!(game.world.get_entity(hung_from).is_err());
}

pub fn crates_overhead(crates: usize, high: f64, breaks: &Breaks) -> Scene {
    const IN_A_ROW: usize = 6;
    const METRES_BETWEEN: f64 = 1.5;

    let mut scene = scene_of(DROPPED);

    let dropped = scene.entities.remove(&id("dropped")).expect("a crate");

    for nth in 0..crates {
        let [column, row] = [nth % IN_A_ROW, nth / IN_A_ROW];

        scene.entities.insert(
            id(&format!("crate-{nth}")),
            Written::default()
                .with(&dropped.part::<Wears>().expect("a model"))
                .with(&dropped.part::<Solid>().expect("it is solid"))
                .with(&Body::default())
                .with(breaks)
                .with(&Place {
                    at: [
                        column as f64 * METRES_BETWEEN - 4.0,
                        high,
                        row as f64 * METRES_BETWEEN,
                    ],
                    ..Place::default()
                }),
        );
    }

    scene
}

fn breaks_of(text: &str, name: &str) -> Breaks {
    scene_of(text)
        .entities
        .get(&id(name))
        .and_then(Written::part)
        .expect("it breaks")
}

#[test]
fn a_storm_of_blows_breaks_no_more_a_step_and_leaves_no_more_loose_than_may() {
    let scene = crates_overhead(24, 2.0, &breaks_of(DROPPED, "dropped"));

    let mut game = begun(&scene);
    let mut before: BTreeSet<Entity> = BTreeSet::new();
    let mut most_loose = 0;

    for step in 1..=300 {
        let everything: Vec<Entity> = game
            .world
            .query_filtered::<Entity, With<Body>>()
            .iter(&game.world)
            .collect();

        for piece in everything {
            is_blown(&mut game, piece, DVec3::Y * -HARD);
        }

        plays_until(&mut game, A_SIXTIETH, step);

        let there: BTreeSet<Entity> = game
            .world
            .query_filtered::<Entity, With<Shard>>()
            .iter(&game.world)
            .collect();
        let loose = game
            .world
            .query_filtered::<Entity, (With<Shard>, With<Body>)>()
            .iter(&game.world)
            .count();

        assert!(there.difference(&before).count() <= MOST_CHIPS);
        assert!(loose <= MOST_LOOSE_PIECES, "{loose}");

        most_loose = most_loose.max(loose);
        before = there;
    }

    assert_eq!(most_loose, MOST_LOOSE_PIECES);
}

#[test]
fn what_flies_of_a_piece_flies_on_from_where_it_was_as_fast_as_it_went() {
    const FLIES: Vec3 = Vec3::new(3.0, 2.0, -1.0);

    let mut scene = scene_of(DROPPED);

    asks(&mut scene, "dropped", |breaks| breaks.is_broken = true);

    let mut game = begun(&scene);

    game.advance(A_SIXTIETH);

    let (flies, shard) = piece(&mut game, "dropped", 0).expect("a piece");
    let into = a_crate_breaks_into(&game, &shard);

    for (piece, shard) in shards_of(&mut game, "dropped") {
        if shard.number != 0 {
            game.world.despawn(piece);
        }
    }

    game.world.entity_mut(flies).insert(Moving {
        velocity: FLIES,
        ..Moving::default()
    });

    let from = stands_now(&game.world, flies).at;

    assert!(is_blown(&mut game, flies, DVec3::X * 15.0));

    let kilograms = kilograms_of(&game, flies).expect("it is weighed");

    game.advance(A_SIXTIETH);

    let pieces = shards_of(&mut game, "dropped");
    let numbers: Vec<u32> = pieces.iter().map(|(_, shard)| shard.number).collect();

    assert_eq!(numbers, into);

    let (carried, middle) = pieces.iter().fold(
        (DVec3::ZERO, DVec3::ZERO),
        |(carried, middle), (piece, _)| {
            let share = kilograms_of(&game, *piece).expect("it is weighed") / kilograms;
            let moving = game.world.get::<Moving>(*piece).expect("it goes");

            (
                carried + moving.velocity.as_dvec3() * share,
                middle + stands_now(&game.world, *piece).at * share,
            )
        },
    );
    let brought = FLIES.as_dvec3() + DVec3::X * (15.0 / kilograms);

    assert!((carried - brought).length() < 0.3, "{carried} of {brought}");
    assert!(middle.distance(from) < 0.2, "{middle} {from}");
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_step_costs_while_pieces_that_may_break_again_tumble() {
    const STEPS: usize = 420;
    const RUNS: usize = 5;
    const CRATES: usize = 16;
    const HEARS: &str = "fn told(what, with_it) {}";

    let once = Breaks {
        struck_over: 250.0,
        pieces: 28,
        goes_after: 0.0,
        ..Breaks::default()
    };
    let further = Breaks {
        further: 1,
        further_into: 4,
        further_over: 1e6,
        ..once.clone()
    };

    for (what, breaks) in [
        ("break once", once.clone()),
        ("may break again and do not", further.clone()),
        (
            "are told over 20",
            Breaks {
                tells_over: 20.0,
                ..once
            },
        ),
        (
            "break again over 60",
            Breaks {
                further_over: 60.0,
                ..further
            },
        ),
    ] {
        let mut scene = crates_overhead(CRATES, 5.0, &breaks);

        let floor = scene.entities.remove(&id("floor")).expect("a floor");

        scene.entities.insert(
            id("floor"),
            floor.with(&Script {
                file: "hears.rhai".to_owned(),
                ..Script::default()
            }),
        );

        let mut least = vec![f64::INFINITY; STEPS];
        let mut loose = 0;

        for _ in 0..RUNS {
            let mut game = Game::default();

            knows_its_pieces(&mut game, &scene);
            game.world
                .resource_mut::<Scripts>()
                .read("hears.rhai", HEARS)
                .expect("a script");
            game.begin(&scene).expect("it begins");

            for least in &mut least {
                let began = Instant::now();

                game.advance(A_SIXTIETH);
                *least = least.min(began.elapsed().as_secs_f64() * 1e3);
            }

            loose = lie(&mut game).len();
        }

        let slowest = least.iter().copied().fold(0.0, f64::max);
        let worst_second = least
            .windows(60)
            .map(|second| second.iter().sum::<f64>() / 60.0)
            .fold(0.0, f64::max);
        let at_the_end = least[STEPS - 60..].iter().sum::<f64>() / 60.0;

        println!(
            "{loose} pieces that {what}: {worst_second:.2} ms a step in the worst second, {slowest:.2} in the slowest step, {at_the_end:.3} as they lie"
        );
    }
}
