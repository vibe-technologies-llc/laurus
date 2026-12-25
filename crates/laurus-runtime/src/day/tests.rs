use std::time::{Duration, Instant};

use bevy_ecs::{entity::Entity, query::With, world::Mut};
use laurus_net::Key;
use laurus_scene::{Day, Registry, Scene, Sky, Whole};
use laurus_script::{Faults, Scripts};

use super::{SkySetByLanes, led_sky};
use crate::{
    game::{Game, STEP},
    net::{Net, Role},
};

const A_FRAME: Duration = Duration::from_millis(16);
const LONGEST_WAIT: Duration = Duration::from_secs(20);
const RATES: [u32; 2] = [30, 240];
const PASSING: &str = r#"laurus = "scene"
version = 1

[sky]
sun_height = 30
sun_bearing = 10

[day]
hour = 6
date = 100
latitude = 45
minutes_a_day = 0.25
moon_age = 5
"#;
const STILL: &str = r#"laurus = "scene"
version = 1

[sky]

[day]
hour = 15
"#;
const ADDED_TO: &str = r#"
fn begins() {
    let world = scene();

    world.day.hour += 20.0;
}
"#;
const OVER_THE_SUN: &str = r#"laurus = "scene"
version = 1

[sky]
sun_height = 30

[day]
hour = 12
latitude = 0

[entities.dusk]
cutscene = { plays = true, lasts = 2 }

[entities.sinks]
parent = "dusk"
lane = { sets = "sky.sun_height", keys = "0 40\n2 -5" }
"#;
const OVER_THE_HOUR: &str = r#"laurus = "scene"
version = 1

[sky]

[day]
hour = 12
minutes_a_day = 1

[entities.night]
cutscene = { plays = true, lasts = 2 }

[entities.sets]
parent = "night"
lane = { sets = "day.hour", keys = "0 20\n2 22" }
"#;

fn begun(text: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(text, game.registry()).expect("a scene");

    game.world
        .resource_mut::<Scripts>()
        .read("added.rhai", ADDED_TO)
        .expect("a script");
    game.begin(&scene).expect("it begins");

    game
}

fn whole(game: &mut Game) -> Entity {
    game.world
        .query_filtered::<Entity, With<Whole>>()
        .iter(&game.world)
        .next()
        .expect("the whole")
}

fn day(game: &mut Game) -> Day {
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");

    let whole = whole(game);

    game.world.get::<Day>(whole).expect("a day").clone()
}

fn shown(game: &mut Game) -> Sky {
    let whole = whole(game);
    let there = game.world.entity(whole);

    led_sky(
        there.get::<Sky>().expect("a sky"),
        there.get::<Day>(),
        there.get::<SkySetByLanes>(),
    )
}

fn runs(game: &mut Game, frames: u32, each: Duration) {
    for _ in 0..frames {
        game.advance(each);
    }
}

#[test]
fn a_day_goes_by_the_clock_alike_at_any_frame_rate_and_comes_back_after_one() {
    let [slow, fast] = RATES.map(|rate| {
        let mut game = begun(PASSING);

        runs(&mut game, rate * 15, Duration::from_secs(1) / rate);

        day(&mut game)
    });

    assert!((slow.hour - 6.0).abs() < 0.05, "{slow:?}");
    assert_eq!((slow.date, fast.date), (101, 101));
    assert!((slow.hour - fast.hour).abs() < 0.05, "{slow:?} {fast:?}");

    let ages = [slow.moon_age, fast.moon_age].map(|age| age.expect("an age"));

    assert!((ages[0] - 6.0).abs() < 0.01 && (ages[0] - ages[1]).abs() < 0.01);
}

#[test]
fn a_day_standing_still_writes_nothing_each_step() {
    let mut game = begun(STILL);

    runs(&mut game, 2, STEP);

    let whole = whole(&mut game);
    let changed = game
        .world
        .entity(whole)
        .get_change_ticks::<Day>()
        .expect("ticks")
        .changed;

    runs(&mut game, 120, STEP);

    let later = game
        .world
        .entity(whole)
        .get_change_ticks::<Day>()
        .expect("ticks")
        .changed;

    assert_eq!(changed, later);
}

#[test]
fn a_script_that_adds_to_the_hour_past_midnight_goes_on_into_the_next_day() {
    let text = format!("{STILL}\n[entities.caller]\nscript = {{ file = \"added.rhai\" }}\n");
    let mut game = begun(&text);

    runs(&mut game, 3, STEP);

    let day = day(&mut game);

    assert!((day.hour - 11.0).abs() < 1e-9, "{day:?}");
    assert_eq!(day.date, 81);
}

#[test]
fn a_still_sky_is_as_the_day_says_and_the_written_one_is_left_alone() {
    let mut game = begun(STILL);

    let led = shown(&mut game);
    let whole = whole(&mut game);
    let written = game.world.get::<Sky>(whole).expect("a sky").clone();

    assert!(led.sun_height > 0.0 && led.sun_height < 60.0 && led.sun_bearing > 180.0);
    assert_eq!(written, Sky::default());

    game.world.get_mut::<Day>(whole).expect("a day").hour = 0.0;

    assert!(shown(&mut game).sun_height < 0.0);
}

#[test]
fn a_save_made_midway_goes_on_where_it_was() {
    let mut game = begun(PASSING);

    runs(&mut game, 400, STEP);

    let saved = game
        .world
        .resource_scope(|world, registry: Mut<'_, Registry>| Scene::of(world, &registry))
        .written(game.registry());
    let mut loaded = begun(&saved);

    assert_eq!(day(&mut loaded), day(&mut game));

    runs(&mut game, 500, STEP);
    runs(&mut loaded, 500, STEP);

    assert_eq!(day(&mut loaded), day(&mut game));
}

#[test]
fn a_lane_over_the_height_of_the_sun_has_the_last_word_until_it_is_over() {
    let mut game = begun(OVER_THE_SUN);

    runs(&mut game, 60, STEP);

    let during = shown(&mut game);

    assert!((during.sun_height - 17.5).abs() < 1.0, "{during:?}");

    runs(&mut game, 90, STEP);

    let after = shown(&mut game);

    assert!(after.sun_height > 85.0, "{after:?}");
}

#[test]
fn a_lane_over_the_hour_has_the_last_word_over_the_clock() {
    let mut game = begun(OVER_THE_HOUR);

    runs(&mut game, 60, STEP);

    let hour = day(&mut game).hour;

    assert!((hour - 21.0).abs() < 0.05, "{hour}");

    runs(&mut game, 90, STEP);

    let gone_on = day(&mut game).hour;

    assert!(gone_on > 22.0 && gone_on < 23.0, "{gone_on}");
}

#[test]
fn who_joined_has_the_day_of_the_host_and_does_not_lead_its_own() {
    let key = || Key::new().expect("a key");
    let mut host = begun(PASSING);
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

    let begun = Instant::now();
    let mut told = None;

    while told.is_none() && begun.elapsed() < LONGEST_WAIT {
        host.advance(A_FRAME);
        guest.advance(A_FRAME);
        std::thread::sleep(Duration::from_millis(1));

        told = guest
            .world
            .query_filtered::<&Day, With<Whole>>()
            .iter(&guest.world)
            .next()
            .cloned();
    }

    let told = told.expect("a day");

    assert_eq!(told.date, 100);
    assert!(told.hour >= 6.0 && told.hour < day(&mut host).hour + 1e-9);

    runs(&mut guest, 120, STEP);

    assert!((day(&mut guest).hour - told.hour).abs() < 2.0);
}
