use std::{collections::BTreeMap, time::Instant};

use bevy_ecs::{entity::Entity, query::With};
use glam::DVec3;
use laurus_physics::{Body, Breaks, Shard};
use laurus_scene::{Place, Scene};
use toml::Table;

use super::{
    A_SIXTIETH, FAST, RATES, back_from, begun, entity, further::crates_overhead, id, lie,
    plays_until, scene_of, section,
};
use crate::{game::Game, navigation::Navigates};

const ALL_LIES_AT: u64 = 300;
const HAS_ARRIVED_AT: u64 = 1800;
const LIGHTEST_GONE_AROUND: f32 = 20.0;
const GOAL: DVec3 = DVec3::new(0.0, 0.0, 9.0);

const WHO_WALKS_BY: &str = r#"
laurus = "scene"
version = 1

[entities.guard]
place.at = [0.0, 0.02, -9.0]
walker = {}
navigates = {}

[entities.dropped]
place.at = [0.0, 1.0, 0.0]
model.file = "models/crate.glb"
solid.density = 2400.0
body = {}
breaks = { is_broken = true, pieces = 12, seed = 8, goes_after = 0.0 }
"#;

fn a_heap(crates: usize) -> Scene {
    let walks_by = scene_of(WHO_WALKS_BY);

    let breaks: Breaks = walks_by.entities[&id("dropped")].part().expect("it breaks");
    let mut scene = crates_overhead(crates, 1.0, &breaks);

    for (name, one) in &mut scene.entities {
        if name.as_str().starts_with("crate-") {
            let at = one.part::<Place>().expect("a place");

            *one = walks_by.entities[&id("dropped")].clone().with(&at);
        }
    }

    scene
        .entities
        .insert(id("guard"), walks_by.entities[&id("guard")].clone());
    scene
}

fn is_sent(game: &mut Game) {
    let guard = entity(game, "guard");

    game.world
        .get_mut::<Navigates>(guard)
        .expect("it navigates")
        .to = Some(GOAL.to_array());
}

fn stands(game: &Game) -> DVec3 {
    let guard = entity(game, "guard");

    DVec3::from(game.world.get::<Place>(guard).expect("a place").at)
}

fn lay(game: &mut Game) -> BTreeMap<Entity, DVec3> {
    let mut heavy = game
        .world
        .query_filtered::<(Entity, &Body, &Place), With<Shard>>();

    heavy
        .iter(&game.world)
        .filter(|(_, body, _)| {
            body.kilograms
                .is_some_and(|kilograms| kilograms >= LIGHTEST_GONE_AROUND)
        })
        .map(|(piece, _, place)| (piece, DVec3::from(place.at)))
        .collect()
}

fn farthest_apart(lies: &BTreeMap<Entity, DVec3>, alone: &BTreeMap<Entity, DVec3>) -> f64 {
    lies.iter()
        .map(|(piece, lies)| lies.distance(alone[piece]))
        .fold(0.0, f64::max)
}

#[test]
fn a_walker_finds_its_way_through_what_is_left_and_moves_none_of_it() {
    let scene = a_heap(6);
    let mut game = begun(&scene);
    let mut unwalked = begun(&scene);

    plays_until(&mut unwalked, A_SIXTIETH, HAS_ARRIVED_AT);
    plays_until(&mut game, A_SIXTIETH, ALL_LIES_AT);
    is_sent(&mut game);

    let mut farthest = 0.0_f64;

    for step in ALL_LIES_AT + 1..=HAS_ARRIVED_AT {
        plays_until(&mut game, A_SIXTIETH, step);
        farthest = farthest.max(stands(&game).x.abs());
    }

    let stands = stands(&game);
    let lies = lay(&mut game);
    let moved = farthest_apart(&lies, &lay(&mut unwalked));

    assert!(lies.len() > 40, "{}", lies.len());
    assert!(stands.distance(GOAL) < 0.4, "{stands}");
    assert!(farthest > 0.3, "{farthest}");
    assert!(moved < 0.05, "{moved}");
}

#[test]
fn a_way_through_a_heap_is_the_same_to_the_bit_at_every_frame_rate_and_on_a_tape() {
    let scene = a_heap(4);
    let walked = RATES.map(|frame| {
        let mut game = begun(&scene);

        is_sent(&mut game);
        plays_until(&mut game, frame, 500);
        (stands(&game), lie(&mut game))
    });

    let mut game = begun(&scene);
    let mut again = begun(&scene);

    is_sent(&mut game);
    is_sent(&mut again);
    game.record();
    plays_until(&mut game, FAST, 500);

    for taped in &game.recorded() {
        again.replay(taped);
    }

    assert!(walked[0].0.z > -6.0, "{}", walked[0].0);
    assert!(walked.iter().all(|walks| *walks == walked[0]));
    assert_eq!(stands(&game), stands(&again));
    assert_eq!(lie(&mut game), lie(&mut again));
}

#[test]
fn a_walker_goes_on_around_what_lies_after_a_save() {
    const HALFWAY: u64 = ALL_LIES_AT + 240;

    let scene = a_heap(6);
    let mut game = begun(&scene);

    plays_until(&mut game, A_SIXTIETH, ALL_LIES_AT);
    is_sent(&mut game);
    plays_until(&mut game, A_SIXTIETH, HALFWAY);

    let section = section(&mut game, &scene);
    let read: Table = section.to_string().parse().expect("toml");
    let mut back = back_from(&read, &scene, HALFWAY);

    plays_until(&mut game, A_SIXTIETH, HAS_ARRIVED_AT + 60);
    plays_until(&mut back, A_SIXTIETH, HAS_ARRIVED_AT + 60);

    let walked_on = stands(&game);
    let stands = stands(&back);

    assert!(walked_on.distance(GOAL) < 0.4, "{walked_on}");
    assert!(stands.distance(GOAL) < 0.4, "{stands}");
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_step_costs_while_somebody_walks_among_as_many_pieces_as_may_lie() {
    const CRATES: usize = 43;
    const STEPS: usize = 900;
    const RUNS: usize = 3;

    let around = a_heap(CRATES);
    let mut alone = around.clone();

    alone.entities.remove(&id("guard"));

    for (who, scene) in [("nobody walks", &alone), ("somebody walks", &around)] {
        let mut least = vec![f64::INFINITY; STEPS];
        let mut loose = 0;

        for _ in 0..RUNS {
            let mut game = begun(scene);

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
            "{loose} pieces while {who}: {worst_second:.2} ms a step in the worst second, {slowest:.2} in the slowest step, {at_the_end:.3} as they lie"
        );
    }
}
