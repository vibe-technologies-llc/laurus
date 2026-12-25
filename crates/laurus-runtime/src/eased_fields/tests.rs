use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use bevy_ecs::{entity::Entity, query::With};
use laurus_net::Key;
use laurus_scene::{Clock, Day, Id, Known, Lamp, Place, Scene, Sky, Whole};
use laurus_script::{Faults, Scripts};

use super::FieldsEasing;
use crate::{
    game::{Game, STEP},
    net::{Net, Role},
};

const RATES: [u32; 3] = [30, 60, 144];
const A_FRAME: Duration = Duration::from_millis(16);
const LONGEST_WAIT: Duration = Duration::from_secs(20);
const SCENE: &str = r#"laurus = "scene"
version = 1

[sky]

[entities.box]
place = { at = [0, 0, 0] }
script = { file = "a.rhai" }

[entities.lamp]
lamp = { lumens = 100 }

[entities.plain]
place = { at = [1, 0, 0] }
"#;
const UNDER_A_LANE: &str = r#"
[entities.dusk]
cutscene = { plays = true, lasts = 2 }

[entities.sinks]
parent = "dusk"
lane = { sets = "sky.sun_height", keys = "0 40\n2 -5" }
"#;

fn id(id: &str) -> Id {
    Id::new(id).expect("an id")
}

fn begun_in(scene: &str, script: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.world
        .resource_mut::<Scripts>()
        .read("a.rhai", script)
        .expect("a script");
    game.begin(&scene).expect("it begins");

    game
}

fn begun(script: &str) -> Game {
    begun_in(SCENE, script)
}

fn runs(game: &mut Game, frames: u32, each: Duration) {
    for _ in 0..frames {
        game.advance(each);
    }

    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
}

fn entity(game: &Game, of: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&id(of))
        .expect("it is known")
}

fn lumens(game: &Game) -> f32 {
    game.world
        .get::<Lamp>(entity(game, "lamp"))
        .expect("a lamp")
        .lumens
}

fn sun_height(game: &mut Game) -> f32 {
    game.world
        .query_filtered::<&Sky, With<Whole>>()
        .iter(&game.world)
        .next()
        .expect("a sky")
        .sun_height
}

fn at_each_step(rate: u32, script: &str) -> BTreeMap<u64, f32> {
    let mut game = begun(script);

    (0..rate * 3)
        .map(|_| {
            runs(&mut game, 1, Duration::from_secs(1) / rate);

            (game.world.resource::<Clock>().steps, lumens(&game))
        })
        .collect()
}

#[test]
fn what_eases_is_the_same_at_every_step_at_any_frame_rate_and_ends_where_it_goes() {
    let script = r#"fn begins() { find("lamp").ease("lamp.lumens", 900.0, 2.0); }"#;

    let [slow, middle, fast] = RATES.map(|rate| at_each_step(rate, script));

    let shared: Vec<u64> = slow
        .keys()
        .copied()
        .filter(|step| middle.contains_key(step) && fast.contains_key(step))
        .collect();

    assert!(shared.len() > 60, "{}", shared.len());

    for step in shared {
        assert_eq!(slow[&step], middle[&step], "step {step}");
        assert_eq!(slow[&step], fast[&step], "step {step}");
    }

    assert!((middle[&60] - 500.0).abs() < 1e-3, "{}", middle[&60]);
    assert!((middle[&30] - 150.0).abs() < 1e-3, "{}", middle[&30]);
    assert_eq!(middle[&130], 900.0);
}

#[test]
fn what_eases_stands_still_while_the_game_is_paused() {
    let mut game = begun(r#"fn begins() { find("lamp").ease("lamp.lumens", 900.0, 2.0); }"#);

    runs(&mut game, 30, STEP);

    let before = lumens(&game);

    game.world.resource_mut::<Clock>().is_paused = true;
    runs(&mut game, 60, STEP);

    assert_eq!(lumens(&game), before);

    game.world.resource_mut::<Clock>().is_paused = false;
    runs(&mut game, 30, STEP);

    assert!(lumens(&game) > before);
}

#[test]
fn another_ease_takes_over_from_where_it_is_and_only_the_last_is_heard_of() {
    let script = r#"let heard = 0;

fn begins() {
    find("lamp").ease("lamp.lumens", 900.0, 2.0, "linear");
    after(1.0, "turn");
}

fn told(what, with_it) {
    if what == "turn" {
        find("lamp").ease("lamp.lumens", 0.0, 1.0, "linear");
    } else {
        heard += 1;
        me.place.at = vec(heard, find("lamp").lamp.lumens, 0);
    }
}
"#;
    let mut game = begun(script);

    runs(&mut game, 62, STEP);

    let turned = lumens(&game);

    assert!(turned > 450.0 && turned < 520.0, "{turned}");

    runs(&mut game, 120, STEP);

    let heard = game
        .world
        .get::<Place>(entity(&game, "box"))
        .expect("placed");

    assert_eq!(lumens(&game), 0.0);
    assert_eq!(heard.at, [1.0, 0.0, 0.0]);
    assert!(game.world.resource::<FieldsEasing>().all().is_empty());
}

#[test]
fn an_ease_of_no_seconds_sets_at_once_and_is_heard_of_and_stops_what_was_going() {
    let script = r#"let heard = "";

fn begins() {
    let lamp = find("lamp");

    lamp.ease("lamp.lumens", 900.0, 5.0);
    lamp.ease("lamp.lumens", 300.0, 0.0);

    if lamp.lamp.lumens != 300.0 { throw "not at once"; }
}

fn told(what, with_it) {
    if what != "eased" || with_it.of != find("lamp") || with_it.field != "lamp.lumens" {
        throw "told otherwise";
    }

    me.place.at = vec(7, 0, 0);
}
"#;
    let mut game = begun(script);

    runs(&mut game, 90, STEP);

    let at = game
        .world
        .get::<Place>(entity(&game, "box"))
        .expect("placed")
        .at;

    assert_eq!(lumens(&game), 300.0);
    assert_eq!(at, [7.0, 0.0, 0.0]);
}

#[test]
fn what_a_script_sets_meanwhile_is_written_over_at_the_next_step_until_it_is_stopped() {
    let script = r#"fn begins() {
    find("lamp").ease("lamp.lumens", 900.0, 2.0, "linear");
    after(0.5, "set");
    after(1.0, "stop");
}

fn told(what, with_it) {
    let lamp = find("lamp");

    if what == "set" {
        lamp.lamp.lumens = 5.0;
    } else if what == "stop" {
        if !lamp.stop_easing("lamp.lumens") { throw "nothing eased"; }
        if lamp.stop_easing("lamp.lumens") { throw "still eased"; }

        lamp.lamp.lumens = 5.0;
    } else {
        throw "heard of what was stopped";
    }
}
"#;
    let mut game = begun(script);

    runs(&mut game, 31, STEP);
    runs(&mut game, 1, STEP);

    assert!(lumens(&game) > 300.0, "{}", lumens(&game));

    runs(&mut game, 120, STEP);

    assert_eq!(lumens(&game), 5.0);
}

#[test]
fn a_place_and_a_colour_ease_as_vectors_and_an_entity_gone_takes_its_ease_along() {
    let script = r#"fn begins() {
    let lamp = find("lamp");

    me.ease("place.at", vec(0, 10, 0), 1.0, "linear");
    lamp.ease("lamp.tint", vec(0, 0.5, 1), 1.0, "linear");
    find("plain").ease("place.at", vec(9, 9, 9), 1.0);
    after(0.25, "gone");
}

fn told(what, with_it) {
    if what == "gone" {
        remove(find("plain"));
    } else if with_it.of != me && with_it.of != find("lamp") {
        throw "the gone one was told of";
    }
}
"#;
    let mut game = begun(script);

    runs(&mut game, 30, STEP);

    let at = game
        .world
        .get::<Place>(entity(&game, "box"))
        .expect("placed")
        .at;

    assert!(at[1] > 4.0 && at[1] < 6.0, "{at:?}");

    runs(&mut game, 90, STEP);

    let at = game
        .world
        .get::<Place>(entity(&game, "box"))
        .expect("placed")
        .at;
    let tint = game
        .world
        .get::<Lamp>(entity(&game, "lamp"))
        .expect("a lamp")
        .tint;

    assert_eq!(at, [0.0, 10.0, 0.0]);
    assert_eq!(tint, [0.0, 0.5, 1.0]);
    assert!(game.world.resource::<FieldsEasing>().all().is_empty());
}

#[test]
fn what_cannot_be_eased_is_refused_as_setting_it_is() {
    let script = r#"fn refuses(of, field, to, seconds, curve) {
    let refused = false;

    try { of.ease(field, to, seconds, curve); } catch { refused = true; }

    if !refused { throw "taken: " + field; }
}

fn begins() {
    let lamp = find("lamp");

    refuses(lamp, "lamp.lumens", -1.0, 1.0, "out");
    refuses(lamp, "lamp.lumens", "much", 1.0, "out");
    refuses(lamp, "lamp.lumens", vec(1, 1, 1), 1.0, "out");
    refuses(lamp, "lamp.lumens", (), 1.0, "out");
    refuses(lamp, "lamp.profile", "a.ies", 1.0, "out");
    refuses(lamp, "lamp.nothing", 1.0, 1.0, "out");
    refuses(lamp, "nothing.lumens", 1.0, 1.0, "out");
    refuses(lamp, "lumens", 1.0, 1.0, "out");
    refuses(lamp, "model.nits", 1.0, 1.0, "out");
    refuses(lamp, "lamp.lumens", 1.0, 1.0, "bounce");
    refuses(find("guard"), "known_as.names", 1.0, 1.0, "out");
}
"#;
    let mut game = begun(script);

    runs(&mut game, 2, STEP);

    assert_eq!(lumens(&game), 100.0);
    assert!(
        game.world
            .get_resource::<FieldsEasing>()
            .is_none_or(|easing| easing.all().is_empty())
    );
}

#[test]
fn a_lane_over_a_field_has_the_last_word_over_an_ease_of_it_and_the_ease_goes_on_after() {
    let script = r#"fn begins() { scene().ease("sky.sun_height", 80.0, 4.0, "linear"); }"#;
    let mut game = begun_in(&format!("{SCENE}{UNDER_A_LANE}"), script);

    runs(&mut game, 60, STEP);

    let during = sun_height(&mut game);

    assert!((during - 17.5).abs() < 1.0, "{during}");

    runs(&mut game, 240, STEP);

    assert_eq!(sun_height(&mut game), 80.0);
}

#[test]
fn who_joined_sees_what_the_host_eases_and_eases_nothing_itself() {
    let key = || Key::new().expect("a key");
    let script = r#"fn begins() { find("lamp").ease("lamp.lumens", 900.0, 30.0, "linear"); }"#;
    let mut host = begun(script);
    let mut guest = begun_in("laurus = \"scene\"\nversion = 1\n", "");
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

    let began = Instant::now();
    let mut told = 0.0;

    while told <= 100.0 && began.elapsed() < LONGEST_WAIT {
        host.advance(A_FRAME);
        guest.advance(A_FRAME);
        std::thread::sleep(Duration::from_millis(1));

        told = guest
            .world
            .resource::<Known>()
            .entity(&id("lamp"))
            .and_then(|lamp| guest.world.get::<Lamp>(lamp))
            .map_or(0.0, |lamp| lamp.lumens);
    }

    assert!(told > 100.0 && told <= lumens(&host), "{told}");
    assert!(
        guest
            .world
            .get_resource::<FieldsEasing>()
            .is_none_or(|easing| easing.all().is_empty())
    );
}

#[test]
fn an_ease_of_the_hour_is_over_the_clock_of_the_day_until_it_ends() {
    let scene = "laurus = \"scene\"\nversion = 1\n\n[sky]\n\n[day]\nhour = 12\nminutes_a_day = 1\n\n[entities.box]\nscript = { file = \"a.rhai\" }\n";
    let script = r#"fn begins() { scene().ease("day.hour", 20.0, 1.0, "linear"); }"#;

    let mut game = begun_in(scene, script);

    let hour = |game: &mut Game| {
        game.world
            .query_filtered::<&Day, With<Whole>>()
            .iter(&game.world)
            .next()
            .expect("a day")
            .hour
    };

    runs(&mut game, 30, STEP);

    let midway = hour(&mut game);

    assert!((midway - 16.0).abs() < 0.1, "{midway}");

    runs(&mut game, 90, STEP);

    let gone_on = hour(&mut game);

    assert!(gone_on > 20.0 && gone_on < 21.0, "{gone_on}");
}
