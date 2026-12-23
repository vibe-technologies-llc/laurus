use std::time::Instant;

use glam::DVec3;
use laurus_physics::{Moving, Stir, Stirs};
use laurus_scene::{Clock, Place, Scene};
use toml::Table;

use super::{
    A_SIXTIETH, FAST, RATES, back_from, begun, further::crates_overhead, id, lie, plays_until,
    scene_of, section, shards_of,
};
use crate::{breaking::MOST_LOOSE_PIECES, game::Game, motion::stands_now};

const POND_IS_DEEP: f64 = 4.0;
const ALL_IS_IN_AT: u64 = 90;
const ALL_LIES_AT: u64 = 900;
const FLOATS: &str = "solid.density = 500.0\nbody = {}";
const SINKS: &str = "solid.density = 2400.0\nbody = {}";
const FLOATS_BY_ITS_WEIGHT: &str = "solid = {}\nbody.kilograms = 100.0";
const SINKS_BY_ITS_WEIGHT: &str = "solid = {}\nbody.kilograms = 700.0";

fn over_water(crate_is: &str, fluid: &str) -> Scene {
    scene_of(&format!(
        r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -4.5, 0.0]
solid.size = [90.0, 1.0, 90.0]

[entities.pond]
place = {{}}
water = {{ wide = 90.0, long = 90.0 }}

[entities.depth]
parent = "pond"
place = {{ at = [0.0, -2.0, 0.0], bearing = 90.0 }}
solid.size = [90.0, 4.0, 90.0]
fluid = {{ {fluid} }}

[entities.dropped]
place = {{ at = [0.0, 2.0, 0.0], bearing = 30.0, pitch = 20.0 }}
model.file = "models/crate.glb"
{crate_is}
breaks = {{ is_broken = true, pieces = 12, seed = 8, goes_after = 0.0 }}
"#
    ))
}

fn over_a_pond(crate_is: &str) -> Scene {
    over_water(crate_is, "")
}

fn stand(game: &mut Game) -> Vec<DVec3> {
    shards_of(game, "dropped")
        .into_iter()
        .map(|(piece, _)| stands_now(&game.world, piece).at)
        .collect()
}

fn fastest(game: &mut Game) -> f32 {
    shards_of(game, "dropped")
        .into_iter()
        .filter_map(|(piece, _)| game.world.get::<Moving>(piece))
        .map(|moving| moving.velocity.length())
        .fold(0.0, f32::max)
}

fn stirs(game: &Game) -> Vec<Stir> {
    game.world
        .resource::<Stirs>()
        .past()
        .last()
        .map(|stirred| stirred.stirs.clone())
        .unwrap_or_default()
}

#[test]
fn pieces_float_or_sink_by_what_they_are_made_of_however_their_weight_was_told() {
    for floats in [FLOATS, FLOATS_BY_ITS_WEIGHT] {
        let mut game = begun(&over_a_pond(floats));

        plays_until(&mut game, A_SIXTIETH, ALL_LIES_AT);

        let stand = stand(&mut game);

        assert_eq!(stand.len(), 12);
        assert!(
            stand.iter().all(|at| (-0.8..0.3).contains(&at.y)),
            "{floats}: {stand:?}"
        );
    }

    for sinks in [SINKS, SINKS_BY_ITS_WEIGHT] {
        let mut game = begun(&over_a_pond(sinks));

        plays_until(&mut game, A_SIXTIETH, ALL_LIES_AT);

        let stand = stand(&mut game);

        assert_eq!(stand.len(), 12);
        assert!(
            stand.iter().all(|at| at.y < 0.8 - POND_IS_DEEP),
            "{sinks}: {stand:?}"
        );
    }
}

#[test]
fn pieces_that_float_come_to_rest() {
    let mut game = begun(&over_a_pond(FLOATS_BY_ITS_WEIGHT));

    plays_until(&mut game, A_SIXTIETH, ALL_LIES_AT);

    let fastest = fastest(&mut game);

    assert!(fastest < 0.1, "{fastest}");
}

#[test]
fn pieces_splash_and_ring_the_water_they_fall_into_and_those_that_sank_let_it_lie() {
    let mut game = begun(&over_a_pond(SINKS));
    let mut most_churned: f32 = 0.0;
    let mut most_at_once = 0;

    for step in 1..=ALL_LIES_AT {
        plays_until(&mut game, A_SIXTIETH, step);

        let stirs = stirs(&game);

        most_at_once = most_at_once.max(stirs.len());
        most_churned = stirs
            .iter()
            .map(|stir| stir.churn)
            .fold(most_churned, f32::max);
    }

    assert!(most_at_once > 6, "{most_at_once}");
    assert!(most_churned > 0.5, "{most_churned}");
    assert!(stirs(&game).is_empty(), "{:?}", stirs(&game));
}

fn gone_in_ten_seconds(fluid: &str) -> Vec<DVec3> {
    let mut game = begun(&over_water(FLOATS, fluid));

    plays_until(&mut game, A_SIXTIETH, ALL_IS_IN_AT);

    let before = stand(&mut game);

    plays_until(&mut game, A_SIXTIETH, ALL_IS_IN_AT + 600);
    stand(&mut game)
        .into_iter()
        .zip(before)
        .map(|(now, before)| now - before)
        .collect()
}

#[test]
fn a_stream_carries_the_pieces_that_float_in_it() {
    let still = gone_in_ten_seconds("");
    let streams = gone_in_ten_seconds("speed = 1.0");

    for (still, streams) in still.iter().zip(&streams) {
        let carried = (streams - still).x.abs();

        assert!((9.0..13.0).contains(&carried), "{still} and {streams}");
    }
}

#[test]
fn pieces_float_the_same_to_the_bit_at_every_frame_rate_and_on_a_tape() {
    let scene = over_water(FLOATS, "speed = 1.0");
    let played = RATES.map(|frame| {
        let mut game = begun(&scene);

        plays_until(&mut game, frame, 300);
        lie(&mut game)
    });

    let mut game = begun(&scene);
    let mut again = begun(&scene);

    game.record();
    plays_until(&mut game, FAST, 300);

    for taped in &game.recorded() {
        again.replay(taped);
    }

    assert_eq!(played[0].len(), 12);
    assert!(played.iter().all(|lies| *lies == played[0]));
    assert_eq!(lie(&mut game), lie(&mut again));
}

#[test]
fn pieces_afloat_come_back_from_a_save_and_float_on() {
    for floats in [FLOATS, FLOATS_BY_ITS_WEIGHT] {
        let scene = over_a_pond(floats);
        let mut game = begun(&scene);

        plays_until(&mut game, A_SIXTIETH, ALL_IS_IN_AT);

        let section = section(&mut game, &scene);
        let read: Table = section.to_string().parse().expect("toml");
        let mut back = back_from(&read, &scene, ALL_IS_IN_AT);

        assert_eq!(lie(&mut back), lie(&mut game));

        plays_until(&mut game, A_SIXTIETH, ALL_LIES_AT);
        plays_until(&mut back, A_SIXTIETH, ALL_LIES_AT);

        for (here, there) in stand(&mut back).into_iter().zip(stand(&mut game)) {
            assert!((here.y - there.y).abs() < 0.15, "{here} and {there}");
        }
    }
}

fn crates_over(water: bool, crates: usize) -> Scene {
    let mut scene = over_a_pond(FLOATS_BY_ITS_WEIGHT);

    let dropped = scene.entities.remove(&id("dropped")).expect("a crate");
    let many = crates_overhead(crates, 2.0, &dropped.part().expect("it breaks"));

    for (name, one) in many.entities {
        if name.as_str().starts_with("crate-") {
            let at = one.part::<Place>().expect("a place");
            let one = dropped.clone().with(&at);

            scene.entities.insert(name, one);
        }
    }

    if !water {
        scene.entities.retain(|name, _| name.as_str() != "depth");
        scene.entities.retain(|name, _| name.as_str() != "pond");
    }

    scene
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_step_costs_while_as_many_pieces_as_may_float() {
    const CRATES: usize = 43;
    const STEPS: usize = 900;
    const RUNS: usize = 3;

    for (over, is_water) in [("over dry ground", false), ("over water", true)] {
        let scene = crates_over(is_water, CRATES);
        let mut least = vec![f64::INFINITY; STEPS];
        let mut most_stirs = 0;
        let mut loose = 0;

        for _ in 0..RUNS {
            let mut game = begun(&scene);

            for least in &mut least {
                let began = Instant::now();

                game.advance(A_SIXTIETH);
                *least = least.min(began.elapsed().as_secs_f64() * 1e3);
                most_stirs = most_stirs.max(stirs(&game).len());
            }

            loose = lie(&mut game).len();

            assert!(loose <= MOST_LOOSE_PIECES);
            assert!(game.world.resource::<Clock>().steps >= STEPS as u64);
        }

        let slowest = least.iter().copied().fold(0.0, f64::max);
        let worst_second = least
            .windows(60)
            .map(|second| second.iter().sum::<f64>() / 60.0)
            .fold(0.0, f64::max);
        let at_the_end = least[STEPS - 60..].iter().sum::<f64>() / 60.0;

        println!(
            "{loose} pieces {over}, {most_stirs} stirring it at once: {worst_second:.2} ms a step in the worst second, {slowest:.2} in the slowest step, {at_the_end:.3} as they lie"
        );
    }
}
