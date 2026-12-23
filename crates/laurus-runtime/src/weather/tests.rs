use std::time::{Duration, Instant};

use bevy_ecs::{query::With, world::Mut};
use glam::{DVec3, Vec3};
use laurus_net::Key;
use laurus_physics::{Track, Tracks, Walking};
use laurus_scene::{Clock, Id, Known, Place, Registry, Scene, Tide, Weather, Whole};
use laurus_script::{Faults, Scripts};

use super::{
    Blown,
    lightning::{Stormed, thunder_at},
};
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
const BLOWS_HARDER: &str = r#"laurus = "scene"
version = 1

[wind]
toward = 90
speed = 2

[weather]
wind = 12
turns_to_rain = 1
turns_within = 2
"#;
const WALKED_THROUGH: &str = r#"laurus = "scene"
version = 1

[weather]
lies = 0.1

[entities.floor]
static = {}
place = { at = [0, -0.5, 0] }
solid = { size = [40, 1, 40] }

[entities.crate]
place = { at = [0, 0.5, 3] }
body = {}
solid = { size = [1, 1, 1] }

[entities.person]
walker = {}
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

const A_STORM: &str = r#"laurus = "scene"
version = 1

[weather]
rain = 1
turns_to_rain = 1
flashes = 60
"#;
const DRIVES: &str = "fn each_step(seconds) { drive(me, 0.6, 0.0, 0.0); }";
const DRIVEN_THROUGH: &str = r#"laurus = "scene"
version = 1

[weather]
lies = 0.1

[entities.floor]
place.at = [0.0, -0.5, -100.0]
solid.size = [200.0, 1.0, 400.0]

[entities.car]
place.at = [0.0, 0.6, 0.0]
solid.size = [1.7, 0.5, 4.0]
body.kilograms = 1200.0
vehicle = {}
script.file = "drives.rhai"

[entities.front-left]
parent = "car"
place.at = [-0.8, -0.25, -1.3]
wheel = { drives = true }

[entities.front-right]
parent = "car"
place.at = [0.8, -0.25, -1.3]
wheel = { drives = true }

[entities.back-left]
parent = "car"
place.at = [-1.2, -0.25, 1.3]
wheel = {}

[entities.back-right]
parent = "car"
place.at = [1.2, -0.25, 1.3]
wheel = {}
"#;

fn begun(text: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(text, game.registry()).expect("a scene");

    game.world
        .resource_mut::<Scripts>()
        .read("turns.rhai", TURNS)
        .expect("a script");
    game.world
        .resource_mut::<Scripts>()
        .read("drives.rhai", DRIVES)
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

#[test]
fn what_falls_has_been_blown_as_far_at_any_frame_rate_while_the_wind_rises() {
    let blown = RATES.map(|rate| {
        let mut game = begun(BLOWS_HARDER);

        for _ in 0..rate * 3 {
            game.advance(Duration::from_secs(1) / rate);
        }

        let clock = *game.world.resource::<Clock>();

        game.world.resource::<Blown>().shown(&clock)
    });

    assert!(blown[1].x > 2.0 * 3.0 + 5.0, "{blown:?}");
    assert!(blown[1].x < 12.0 * 3.0 && blown[1].y.abs() < 1e-3);
    assert!(
        blown
            .iter()
            .all(|blown_at| blown_at.distance(blown[1]) < 0.25),
        "{blown:?}"
    );
}

#[test]
fn a_flat_scene_has_no_weather_go_on_in_it() {
    let mut flat = begun(&BLOWS_HARDER.replace("[wind]", "[flat]\n\n[wind]"));

    for _ in 0..180 {
        flat.advance(A_FRAME);
    }

    let left = weather(&mut flat);

    assert!(left.is_none() && left.is_turning(), "{left:?}");
    assert_eq!(flat.world.resource::<Blown>(), &Blown::default());
}

fn trodden_after(seconds: u32, rate: u32) -> Vec<Track> {
    let mut game = begun(WALKED_THROUGH);
    let goes = |game: &mut Game, seconds: u32| {
        for _ in 0..rate * seconds {
            game.advance(Duration::from_secs(1) / rate);
        }
    };

    goes(&mut game, 1);
    game.world
        .query::<&mut Walking>()
        .iter_mut(&mut game.world)
        .for_each(|mut walking| walking.wanted = Vec3::X * 1.4);
    goes(&mut game, seconds);

    game.world.resource::<Tracks>().all().copied().collect()
}

#[test]
fn who_walks_through_snow_treads_the_same_steps_at_any_frame_rate_and_a_crate_lies_in_it() {
    let [slow, usual, fast] = RATES.map(|rate| trodden_after(4, rate));
    let feet = |tracks: &[Track]| {
        let (under_the_crate, feet): (Vec<Track>, Vec<Track>) =
            tracks.iter().partition(|track| track.from.z > 2.0);

        assert_eq!(under_the_crate.len(), 1, "{tracks:?}");

        feet
    };

    let steps = feet(&usual);

    assert!((6..=9).contains(&steps.len()), "{steps:?}");
    assert!(steps.iter().all(|foot| foot.from.y.abs() < 0.05));
    assert!(
        steps
            .windows(2)
            .all(|two| two[1].from.x > two[0].from.x + 0.5)
    );

    for other in [slow, fast] {
        assert!(
            feet(&other)
                .iter()
                .zip(&steps)
                .all(|(one, other)| one.from.distance(other.from) < 0.05)
        );
    }
}

#[test]
fn the_wheels_of_a_car_leave_four_ruts_behind_it_with_no_gap_and_alike_at_any_frame_rate() {
    let ruts_at = |rate: u32| -> [Vec<Track>; 4] {
        let mut game = begun(DRIVEN_THROUGH);

        for _ in 0..rate * 4 {
            game.advance(Duration::from_secs(1) / rate);
        }

        let all: Vec<Track> = game.world.resource::<Tracks>().all().copied().collect();
        let car = game
            .world
            .resource::<Known>()
            .entity(&Id::new("car").expect("an id"))
            .and_then(|car| game.world.get::<Place>(car))
            .expect("a car")
            .at;

        assert!(car[2] < -5.0, "{car:?}");
        assert!(
            all.iter()
                .all(|track| track.to.z > car[2] - 1.5 && track.to.z.is_finite())
        );

        [-1.2, -0.8, 0.8, 1.2].map(|across| {
            all.iter()
                .filter(|track| (track.to.x - across).abs() < 0.1)
                .copied()
                .collect()
        })
    };

    let [slow, usual, fast] = RATES.map(ruts_at);

    for rut in &usual {
        assert!(rut.len() >= 2, "{rut:?}");
        assert!(rut.windows(2).all(|two| two[0].to == two[1].from));
        assert!(rut.iter().all(|track| (track.radius - 0.11).abs() < 1e-6));
        assert!(rut.iter().all(|track| track.to.y.abs() < 0.05));
        assert!(rut[0].from.z - rut.last().expect("a rut").to.z > 5.0);
    }

    for other in [slow, fast] {
        for (one, rut) in other.iter().zip(&usual) {
            let [goes, went] = [one, rut].map(|rut| rut.last().expect("a rut").to);

            assert!(goes.distance(went) < 0.4, "{goes} {went}");
        }
    }
}

#[test]
fn the_thunder_of_a_storm_is_heard_out_after_it_ended_alike_at_any_frame_rate() {
    let heard_at = |rate: u32| -> Vec<u64> {
        let mut game = begun(A_STORM);
        let a_frame = Duration::from_secs(1) / rate;

        for _ in 0..rate * 8 {
            game.advance(a_frame);
        }

        game.world
            .query::<&mut Weather>()
            .iter_mut(&mut game.world)
            .for_each(|mut weather| weather.turns_to(0.0, 0.0, 0.0));

        let mut heard = Vec::new();

        for _ in 0..rate * 25 {
            game.advance(a_frame);

            let weather = weather(&mut game);
            let stormed = game.world.resource::<Stormed>();
            let now = game.world.resource::<Tide>().shown;

            assert_eq!(weather.rain, 0.0);

            if let Some(thunder) = thunder_at((&weather, stormed), now, DVec3::ZERO)
                && heard.last() != Some(&thunder.chance)
            {
                heard.push(thunder.chance);
            }
        }

        heard
    };

    let [slow, usual, fast] = RATES.map(heard_at);

    assert!(usual.len() > 1, "{usual:?}");
    assert!(usual.iter().all(|chance| *chance <= 4), "{usual:?}");
    assert_eq!(slow, usual);
    assert_eq!(fast, usual);
}
