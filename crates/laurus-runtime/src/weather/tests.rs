use std::time::{Duration, Instant};

use bevy_ecs::{query::With, world::Mut};
use laurus_net::Key;
use laurus_scene::{Registry, Scene, Weather, Whole};
use laurus_script::{Faults, Scripts};

use crate::{
    game::Game,
    net::{Net, Role},
};

const RATES: [u32; 3] = [30, 60, 144];
const LONGEST_WAIT: Duration = Duration::from_secs(20);
const A_FRAME: Duration = Duration::from_millis(16);
const TURNS: &str = r#"
fn begins() { turn_the_weather(1.0, 0.0, 3.0); }
"#;
const TURNED_BY_A_SCRIPT: &str = r#"laurus = "scene"
version = 1

[weather]
wets_over = 4

[entities.caller]
script = { file = "turns.rhai" }
"#;
const TURNED_BY_A_LANE: &str = r#"laurus = "scene"
version = 1

[weather]
wets_over = 4

[entities.front]
cutscene = { plays = true, lasts = 5 }

[entities.gathers]
parent = "front"
lane = { sets = "weather.rain", keys = "0 0\n3 1" }

[entities.passes]
parent = "front"
lane = { sets = "weather.snow", keys = "2 0\n4 0.5" }
"#;

fn begun(text: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(text, game.registry()).expect("a scene");

    game.world
        .resource_mut::<Scripts>()
        .read("turns.rhai", TURNS)
        .expect("a script");
    game.begin(&scene).expect("it begins");

    game
}

fn weather(game: &mut Game) -> Weather {
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");

    game.world
        .query_filtered::<&Weather, With<Whole>>()
        .iter(&game.world)
        .next()
        .expect("a weather")
        .clone()
}

fn played(text: &str, seconds: u32) -> [Weather; 3] {
    RATES.map(|rate| {
        let mut game = begun(text);

        for _ in 0..rate * seconds {
            game.advance(Duration::from_secs(1) / rate);
        }

        weather(&mut game)
    })
}

fn are_the_same(left: &Weather, right: &Weather) -> bool {
    [
        (left.rain, right.rain),
        (left.snow, right.snow),
        (left.wet, right.wet),
        (left.pools, right.pools),
    ]
    .iter()
    .all(|(left, right)| (left - right).abs() < 0.02)
}

#[test]
fn a_script_turns_the_weather_alike_at_any_frame_rate() {
    let [slow, usual, fast] = played(TURNED_BY_A_SCRIPT, 2);

    assert!((usual.rain - 2.0 / 3.0).abs() < 0.02, "{usual:?}");
    assert!(usual.wet > 0.05 && usual.is_turning());
    assert!(are_the_same(&slow, &usual), "{slow:?} {usual:?}");
    assert!(are_the_same(&usual, &fast), "{usual:?} {fast:?}");

    let [_, there, _] = played(TURNED_BY_A_SCRIPT, 4);

    assert!((there.rain - 1.0).abs() < f32::EPSILON && !there.is_turning());
}

#[test]
fn a_lane_of_a_cutscene_turns_the_weather_alike_at_any_frame_rate() {
    let [slow, usual, fast] = played(TURNED_BY_A_LANE, 3);

    assert!(usual.rain > 0.97, "{usual:?}");
    assert!((usual.snow - 0.25).abs() < 0.02, "{usual:?}");
    assert!(usual.wet > 0.1);
    assert!(are_the_same(&slow, &usual), "{slow:?} {usual:?}");
    assert!(are_the_same(&usual, &fast), "{usual:?} {fast:?}");
}

#[test]
fn a_save_made_while_the_weather_turns_goes_on_where_it_was() {
    let mut game = begun(TURNED_BY_A_LANE.replace("plays = true, ", "").as_str());

    game.world
        .query::<&mut Weather>()
        .iter_mut(&mut game.world)
        .for_each(|mut weather| weather.turns_to(0.9, 0.2, 5.0));

    for _ in 0..120 {
        game.advance(A_FRAME);
    }

    let saved = game
        .world
        .resource_scope(|world, registry: Mut<'_, Registry>| Scene::of(world, &registry))
        .written(game.registry());
    let mut loaded = begun(&saved);

    assert!(weather(&mut game).is_turning());
    assert!(are_the_same(&weather(&mut game), &weather(&mut loaded)));

    for _ in 0..400 {
        game.advance(A_FRAME);
        loaded.advance(A_FRAME);
    }

    let (went, goes) = (weather(&mut game), weather(&mut loaded));

    assert!((goes.rain - 0.9).abs() < f32::EPSILON, "{goes:?}");
    assert!(are_the_same(&went, &goes), "{went:?} {goes:?}");
}

#[test]
fn who_joined_has_the_weather_of_the_host_and_turns_none() {
    let key = || Key::new().expect("a key");
    let mut host = begun(TURNED_BY_A_LANE.replace("plays = true, ", "").as_str());
    let mut guest = begun("laurus = \"scene\"\nversion = 1\n");
    let hosting = Net::of(Role::Hosts { port: 0 }, key()).expect("hosting");
    let port = hosting.address().expect("an address").port();

    let joining = Role::Joins {
        at: ([127, 0, 0, 1], port).into(),
        expects: None,
    };

    host.world.insert_resource(hosting);
    guest
        .world
        .insert_resource(Net::of(joining, key()).expect("joining"));
    host.world
        .query::<&mut Weather>()
        .iter_mut(&mut host.world)
        .for_each(|mut weather| weather.turns_to(0.7, 0.0, 1.0));

    let begun = Instant::now();
    let mut same = false;

    while !same && begun.elapsed() < LONGEST_WAIT {
        host.advance(A_FRAME);
        guest.advance(A_FRAME);
        std::thread::sleep(Duration::from_millis(1));

        let told = guest
            .world
            .query_filtered::<&Weather, With<Whole>>()
            .iter(&guest.world)
            .next()
            .cloned();
        let hosts = weather(&mut host);

        same = told.is_some_and(|told| {
            !hosts.is_turning()
                && told.rain.to_bits() == hosts.rain.to_bits()
                && are_the_same(&told, &hosts)
        });
    }

    assert!(same, "{:?}", weather(&mut host));
}
