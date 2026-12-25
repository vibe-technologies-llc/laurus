use std::time::{Duration, Instant};

use glam::DVec3;
use laurus_scene::Scene;
use laurus_script::Scripts;

use super::{A_SIXTIETH, SECONDS, after_steps, at, entity, has_arrived, saved, until};
use crate::{
    game::Game,
    navigation::agents_go,
    saves::{changes_in, comes_back_in},
};

const RATES: [u64; 3] = [30, 60, 144];
const A_WALKER_IS_WIDE: f64 = 0.5;
const FELL: f64 = -0.5;
const IN_THE_NARROW: f64 = 5.0;

fn slab(id: &str, [x, z]: [f64; 2], [wide, deep]: [f64; 2]) -> String {
    format!(
        "\n[entities.{id}]\nplace.at = [{x:?}, -0.5, {z:?}]\nsolid.size = [{wide:?}, 1.0, {deep:?}]\n"
    )
}

fn wall(id: &str, [x, z]: [f64; 2], [wide, deep]: [f64; 2]) -> String {
    format!(
        "\n[entities.{id}]\nplace.at = [{x:?}, 1.0, {z:?}]\nsolid.size = [{wide:?}, 2.0, {deep:?}]\n"
    )
}

fn someone(id: &str, [x, z]: [f64; 2], more: &str) -> String {
    format!("\n[entities.{id}]\nplace.at = [{x:?}, 0.02, {z:?}]\nwalker = {{}}\n{more}\n")
}

fn sent(id: &str, from: [f64; 2], [x, z]: [f64; 2]) -> String {
    someone(id, from, &format!("navigates.to = [{x:?}, 0.0, {z:?}]"))
}

fn a_world(of: &[String]) -> String {
    format!("laurus = \"scene\"\nversion = 1\n{}", of.concat())
}

fn a_plank_between_two_lands() -> String {
    [
        slab("west", [-9.0, 0.0], [8.0, 8.0]),
        slab("east", [9.0, 0.0], [8.0, 8.0]),
        slab("plank", [0.0, 0.0], [10.4, 0.8]),
    ]
    .concat()
}

fn begun(scene: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn nearest_of(places: &[DVec3]) -> f64 {
    places
        .iter()
        .enumerate()
        .flat_map(|(nth, one)| places[nth + 1..].iter().map(|other| one.distance(*other)))
        .fold(f64::INFINITY, f64::min)
}

fn seconds_until_all_arrive(game: &mut Game, ids: &[&str], most_seconds: usize) -> (f64, f64) {
    let mut nearest = f64::INFINITY;

    for step in 0..most_seconds * SECONDS {
        let places: Vec<DVec3> = ids.iter().map(|id| at(game, id)).collect();

        assert!(places.iter().all(|at| at.y > FELL), "{step} {places:?}");

        nearest = nearest.min(nearest_of(&places));

        if ids.iter().all(|id| has_arrived(game, id)) {
            return (step as f64 / SECONDS as f64, nearest);
        }

        game.advance(A_SIXTIETH);
    }

    let ends: Vec<_> = ids
        .iter()
        .map(|id| (*id, at(game, id), has_arrived(game, id)))
        .collect();

    panic!("{ends:?}")
}

#[test]
fn one_who_comes_to_a_plank_another_is_on_waits_at_its_mouth_until_it_is_free() {
    let mut game = begun(&a_world(&[
        a_plank_between_two_lands(),
        sent("first", [-6.0, 0.0], [10.0, 0.0]),
        sent("second", [10.0, 0.0], [-10.0, 0.0]),
    ]));

    let are_both_on_it = until(&mut game, 14, |game| {
        ["first", "second"]
            .iter()
            .all(|id| at(game, id).x.abs() < IN_THE_NARROW)
    });
    let (_, nearest) = seconds_until_all_arrive(&mut game, &["first", "second"], 20);

    assert!(!are_both_on_it);
    assert!(nearest > 0.9 * A_WALKER_IS_WIDE, "{nearest}");
}

#[test]
fn of_two_who_meet_on_a_plank_the_one_with_less_far_to_go_back_goes_back() {
    let mut game = begun(&a_world(&[
        a_plank_between_two_lands(),
        sent("a", [-1.0, 0.0], [10.0, 0.0]),
        sent("b", [3.0, 0.0], [-10.0, 0.0]),
    ]));
    let mut farthest_west: f64 = 0.0;
    let mut farthest_east: f64 = 0.0;

    for _ in 0..6 * SECONDS {
        game.advance(A_SIXTIETH);
        farthest_west = farthest_west.min(at(&game, "a").x);
        farthest_east = farthest_east.max(at(&game, "b").x);
    }

    let (_, nearest) = seconds_until_all_arrive(&mut game, &["a", "b"], 40);

    assert!(farthest_west > -1.5, "{farthest_west}");
    assert!(farthest_east > IN_THE_NARROW, "{farthest_east}");
    assert!(nearest > 0.9 * A_WALKER_IS_WIDE, "{nearest}");
}

#[test]
fn files_that_meet_at_a_plank_go_over_it_one_after_the_other() {
    let west: Vec<String> = (0..4).map(|nth| format!("west-{nth}")).collect();
    let east: Vec<String> = (0..4).map(|nth| format!("east-{nth}")).collect();
    let mut parts = vec![a_plank_between_two_lands()];

    for (nth, (one, other)) in west.iter().zip(&east).enumerate() {
        let (along, across) = (nth as f64 * 0.9, nth as f64 * 1.4 - 2.1);

        parts.push(sent(one, [-1.5 - along, 0.0], [10.0, across]));
        parts.push(sent(other, [6.5 + along, 0.0], [-10.0, across]));
    }

    let mut game = begun(&a_world(&parts));
    let ids: Vec<&str> = west.iter().chain(&east).map(String::as_str).collect();

    let turned_round = until(&mut game, 5, |game| {
        west.iter().any(|id| at(game, id).x < -5.5)
    });
    let (took, _) = seconds_until_all_arrive(&mut game, &ids, 60);

    assert!(!turned_round);
    assert!(took < 40.0, "{took}");
}

#[test]
fn where_someone_nobody_leads_stands_on_the_plank_another_way_is_taken() {
    let mut game = begun(&a_world(&[
        a_plank_between_two_lands(),
        slab("round-west", [-9.0, 10.0], [0.9, 12.4]),
        slab("round-east", [9.0, 10.0], [0.9, 12.4]),
        slab("round", [0.0, 16.0], [19.0, 0.9]),
        someone("stands", [0.0, 0.0], ""),
        sent("comes", [-10.0, 0.0], [10.0, 0.0]),
    ]));

    seconds_until_all_arrive(&mut game, &["comes"], 90);

    assert!(at(&game, "stands").with_y(0.0).length() < 0.1);
}

struct Rolls(u64);

impl Rolls {
    fn next(&mut self, most: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);

        (self.0 >> 33) as usize % most
    }
}

fn random_lands(seed: u64, across: usize, walkers: usize) -> (String, Vec<String>) {
    const APART: f64 = 7.0;
    const A_LAND: f64 = 3.6;

    let mut rolls = Rolls(seed);
    let mut parts = Vec::new();
    let land = |nth: usize| [(nth % across) as f64 * APART, (nth / across) as f64 * APART];
    let lands = across * across;

    for nth in 0..lands {
        parts.push(slab(&format!("land-{nth}"), land(nth), [A_LAND, A_LAND]));

        let [x, z] = land(nth);
        let (column, row) = (nth % across, nth / across);
        let has_both = rolls.next(2) == 0;
        let is_from_west = rolls.next(2) == 0;

        if column > 0 && (row == 0 || has_both || is_from_west) {
            parts.push(slab(
                &format!("along-{nth}"),
                [x - APART / 2.0, z],
                [APART - A_LAND + 0.2, 0.8],
            ));
        }

        if row > 0 && (column == 0 || has_both || !is_from_west) {
            parts.push(slab(
                &format!("down-{nth}"),
                [x, z - APART / 2.0],
                [0.8, APART - A_LAND + 0.2],
            ));
        }
    }

    let stands = |nth: usize, on: usize| {
        let [x, z] = land(on);
        let corner = nth / lands % 4;

        [
            x + if corner % 2 == 0 { -1.0 } else { 1.0 },
            z + if corner / 2 == 0 { -1.0 } else { 1.0 },
        ]
    };
    let turned = 1 + rolls.next(lands - 1);
    let ids: Vec<String> = (0..walkers).map(|nth| format!("one-{nth}")).collect();

    for (nth, id) in ids.iter().enumerate() {
        parts.push(sent(
            id,
            stands(nth, nth % lands),
            stands(nth, (nth * 2 + turned) % lands),
        ));
    }

    (a_world(&parts), ids)
}

#[test]
fn many_sent_about_lands_joined_by_planks_all_arrive_and_none_falls() {
    for seed in 1..=4 {
        let (scene, ids) = random_lands(seed, 3, 8 + 6 * seed as usize);
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();

        let mut game = begun(&scene);

        let (_, nearest) = seconds_until_all_arrive(&mut game, &ids, 120);

        assert!(nearest > 0.9 * A_WALKER_IS_WIDE, "{seed}: {nearest}");
    }
}

#[test]
fn where_someone_nobody_leads_bars_the_only_way_nobody_behind_is_held_for_ever() {
    let mut game = begun(&a_world(&[
        a_plank_between_two_lands(),
        someone("stands", [0.0, 0.0], ""),
        sent("comes", [-10.0, 0.0], [10.0, 0.0]),
        sent("goes-back", [-2.0, 0.0], [-10.0, 1.5]),
    ]));

    let is_back = until(&mut game, 60, |game| has_arrived(game, "goes-back"));
    let person = entity(&game, "stands");

    game.world.despawn(person);

    assert!(is_back);

    seconds_until_all_arrive(&mut game, &["comes"], 60);
}

#[test]
fn two_who_meet_between_walls_pass_where_the_corridor_is_wide_enough() {
    let mut game = begun(&a_world(&[
        slab("floor", [0.0, 0.0], [30.0, 10.0]),
        wall("north-west", [-4.0, -1.4], [6.0, 2.0]),
        wall("north-east", [4.0, -1.4], [6.0, 2.0]),
        wall("north", [0.0, -2.8], [14.0, 0.8]),
        wall("south", [0.0, 1.4], [14.0, 2.0]),
        sent("a", [-3.0, 0.0], [11.0, 0.0]),
        sent("b", [4.0, 0.0], [-11.0, 0.0]),
    ]));

    let (took, _) = seconds_until_all_arrive(&mut game, &["a", "b"], 40);

    assert!(took < 20.0, "{took}");
}

#[test]
fn who_yields_does_so_alike_at_every_rate_of_frames_and_however_they_were_written() {
    let [one, other, late] = [
        sent("a", [-1.0, 0.0], [10.0, 0.0]),
        sent("b", [1.0, 0.0], [-10.0, 0.0]),
        sent("c", [-9.0, 1.0], [10.0, 2.0]),
    ];
    let lands = a_plank_between_two_lands();

    let written = a_world(&[lands.clone(), one.clone(), other.clone(), late.clone()]);
    let turned_round = a_world(&[late, other, one, lands]);

    let ends = |scene: &str, rate: u64| {
        let mut game = begun(scene);

        [120, 240, 480, 900, 1500].map(|steps| {
            after_steps(&mut game, steps, |_| {
                Duration::from_nanos(1_000_000_000 / rate + 1)
            });

            ["a", "b", "c"].map(|id| at(&game, id))
        })
    };

    let [slow, sixtieth, fast] = RATES.map(|rate| ends(&written, rate));

    assert_eq!(slow, sixtieth);
    assert_eq!(sixtieth, fast);

    let other_order = ends(&turned_round, 60);
    let apart = sixtieth
        .iter()
        .flatten()
        .zip(other_order.iter().flatten())
        .map(|(one, other)| one.distance(*other))
        .fold(0.0, f64::max);

    assert!(apart < 0.5, "{apart}");
}

#[test]
fn a_save_made_as_one_goes_back_goes_on_and_both_arrive() {
    let whole = a_world(&[
        a_plank_between_two_lands(),
        sent("a", [-1.0, 0.0], [10.0, 0.0]),
        sent("b", [3.0, 0.0], [-10.0, 0.0]),
    ]);
    let mut game = begun(&whole);

    let scene = Scene::read(&whole, game.registry()).expect("a scene");

    let goes_back = until(&mut game, 10, |game| at(game, "b").x > 3.8);
    let section = saved(&mut game, &scene);

    let mut back = Game::default();

    let changed = changes_in(&section, back.registry())
        .and_then(|changes| changes.made_to(scene))
        .expect("a scene");

    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, &section);
    back.comes_to_life();

    assert!(goes_back);

    seconds_until_all_arrive(&mut back, &["a", "b"], 40);
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_taking_turns_costs_the_sample_crowd_and_who_meet_at_planks() {
    let sample = include_str!("../../../../../scenes/crowd.toml");
    let (planks, _) = random_lands(1, 3, 26);

    for (what, scene) in [
        ("the sample crowd", sample),
        ("twenty six among planks", &planks),
    ] {
        let mut game = Game::default();

        game.world
            .resource_mut::<Scripts>()
            .read(
                "scripts/crosses.rhai",
                include_str!("../../../../../scenes/scripts/crosses.rhai"),
            )
            .expect("its script");

        let scene = Scene::read(scene, game.registry()).expect("a scene");

        game.begin(&scene).expect("it begins");
        after_steps(&mut game, 120, |_| A_SIXTIETH);

        let mut took: Vec<f64> = (0..900)
            .map(|_| {
                game.advance(A_SIXTIETH);

                let leads = Instant::now();

                game.world
                    .run_system_cached(agents_go)
                    .expect("they are led");

                leads.elapsed().as_secs_f64() * 1e6
            })
            .collect();

        took.sort_by(f64::total_cmp);

        println!(
            "{what}: {:.0} us a step to lead them, {:.0} at the most",
            took[took.len() / 2],
            took[took.len() - 1]
        );
    }
}
