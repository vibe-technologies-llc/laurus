use std::{path::Path, time::Duration};

use bevy_ecs::entity::Entity;
use laurus_input::{Input, Now};
use laurus_physics::{Doing, Driving, Moving, Rolling, Walking};
use laurus_platform::{Key, Press};
use laurus_scene::{Clock, Id, Place, Scene, Standing};
use laurus_script::{Faults, Scripts};
use toml::{Table, Value};

use super::{
    DRIVING, HANDBRAKE, STEER, THROTTLE, seat_of,
    tests::{A_SIXTIETH, MOST_STEPS_OF_A_FRAME, STEPS_TAPED, entity, place, played, press, tap},
};
use crate::{
    game::{Bound, Game, Taped},
    prefabs::PrefabFiles,
    regions::with_the_regions,
    roots::Roots,
    saves::{changes_in, comes_back_in, names_what_has_none, section_of},
};

const A_LAKE: &str = r#"
laurus = "scene"
version = 1

[entities.lake]
place.at = [0.0, 0.0, 0.0]

[entities.fills]
parent = "lake"
place.at = [0.0, -5.0, 0.0]
solid.size = [1000.0, 10.0, 1000.0]
fluid = {}

[entities.boat]
place.at = [0.0, 0.23, 0.0]
solid.size = [1.8, 0.8, 4.8]
body.kilograms = 1500.0
boat = {}

[entities.seat]
parent = "boat"
place.at = [0.0, 1.0, 0.5]
seat.out = [-2.2, -0.5, 0.0]

[entities.screw]
parent = "boat"
place.at = [0.0, -0.45, 2.0]
screw = {}

[entities.rudder]
parent = "boat"
place.at = [0.0, -0.45, 2.5]
rudder = {}

[entities.someone]
parent = "seat"
place.at = [0.0, -1.6, 0.0]
walker = {}
person.is_played = true

[entities.eyes]
parent = "someone"
place.at = [0.0, 1.6, 0.0]
view = {}
"#;

const DRIVEN: &str = r#"
[entities.boat.script]
file = "drives.rhai"
"#;

const WAVES: &str = r#"
[wind]
toward = 40.0
speed = 9.0

[entities.lake.water]
wide = 1000.0
long = 1000.0
"#;

const SHALLOWS: &str = r#"
[wind]
toward = 40.0
speed = 9.0

[entities.lake.water]
wide = 200.0
long = 200.0

[entities.bed]
place = { at = [0.0, -3.4, 0.0], roll = 2.0 }
solid.size = [300.0, 2.0, 300.0]
"#;

const RAPIDS: &str = r#"
[entities.river.river]
wide = 40.0
speed = 3.0

[entities.springs]
parent = "river"
place.at = [0.0, 3.0, 80.0]
point.rank = 0

[entities.turns]
parent = "river"
place.at = [4.0, 1.5, 0.0]
point.rank = 1

[entities.ends]
parent = "river"
place.at = [-20.0, -0.2, -90.0]
point.rank = 2
"#;

const DRIVES: &str = r#"
fn each_step(seconds) {
    drive(me, 0.8, 0.5, 0.0);

    if speed(me) > 1.0 && (gear(me) != 1 || rpm(me) < 100.0) {
        throw "it went ahead in gear " + gear(me);
    }

    if speed(me) > 1.0 && screws_under_water(me) != 1 {
        throw "its screw is out of the water";
    }

    if driver(me) == () {
        throw "someone sits in it";
    }
}
"#;

fn begun(also: &str) -> (Game, Scene) {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("drives.rhai", DRIVES)
        .expect("a script");

    let scene = Scene::read(&format!("{A_LAKE}{also}"), game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    (game, scene)
}

fn sailing(game: &Game, boat: &str) -> Driving {
    game.world
        .get::<Driving>(entity(game, boat))
        .copied()
        .unwrap_or_default()
}

fn asked_of_a_step(step: u64) -> Input {
    let now = |by: f32| Now {
        held: by != 0.0,
        by: [by, 0.0],
        ..Now::default()
    };

    let throttle = match step {
        0..200 => 1.0,
        200..280 => 0.3,
        _ => -1.0,
    };
    let steer = if (60..300).contains(&step) { 0.7 } else { 0.0 };

    Input::default()
        .with(THROTTLE, now(throttle))
        .with(STEER, now(steer))
        .with(HANDBRAKE, now(0.0))
}

fn taped_at(also: &str, frames_a_second: u64) -> (Place, Driving, [Rolling; 2]) {
    let (mut game, _) = begun(also);
    let passed = Duration::from_nanos(1_000_000_000 / frames_a_second);

    while game.world.resource::<Clock>().steps < STEPS_TAPED {
        let taken = game.world.resource::<Clock>().steps;

        game.replay(&Taped {
            passed,
            steps: (taken..taken + MOST_STEPS_OF_A_FRAME as u64)
                .map(asked_of_a_step)
                .collect(),
            ..Taped::default()
        });
    }

    assert_eq!(game.world.resource::<Clock>().steps, STEPS_TAPED);

    (
        place(&game, "boat"),
        sailing(&game, "boat"),
        ["screw", "rudder"].map(|part| {
            *game
                .world
                .get::<Rolling>(entity(&game, part))
                .expect("it turns")
        }),
    )
}

fn section(game: &mut Game, scene: &Scene) -> Table {
    with_the_regions(&mut game.world, |regions, world| {
        names_what_has_none(world, regions);
    });

    let everyone: Vec<Entity> = game
        .world
        .query::<(Entity, &Id)>()
        .iter(&game.world)
        .map(|(entity, _)| entity)
        .collect();

    section_of(&mut game.world, scene, &everyone)
}

fn back_from(section: &Table, scene: &Scene) -> Game {
    let mut back = Game::default();

    let changed = changes_in(section, back.registry())
        .and_then(|changes| changes.made_to(scene.clone()))
        .expect("a scene");

    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, section);
    back
}

#[test]
fn a_boat_driven_from_a_tape_ends_alike_at_thirty_and_at_a_hundred_and_forty_four_frames_a_second()
{
    let slow = taped_at("", 30);
    let fast = taped_at("", 144);

    assert!(slow.0.at[0].hypot(slow.0.at[2]) > 8.0, "{:?}", slow.0);
    assert!(slow.0.bearing.abs() > 20.0, "{:?}", slow.0);
    assert_eq!(slow.1.gear, -1, "{:?}", slow.1);
    assert_eq!(slow, fast);
}

#[test]
fn a_boat_driven_over_waves_from_a_tape_ends_alike_however_many_frames_there_are_a_second() {
    let flat = taped_at("", 60);
    let [slow, usual, fast] = [30, 60, 144].map(|rate| taped_at(WAVES, rate));

    let leans = |(place, ..): &(Place, Driving, [Rolling; 2])| place.pitch.hypot(place.roll);

    assert!(leans(&usual) > leans(&flat) + 1.0, "{usual:?} {flat:?}");
    assert_eq!(slow, usual);
    assert_eq!(fast, usual);
}

#[test]
fn a_boat_driven_through_the_surf_ends_alike_however_many_frames_there_are_a_second() {
    let deep = taped_at(WAVES, 60);
    let [slow, usual, fast] = [30, 60, 144].map(|rate| taped_at(SHALLOWS, rate));

    assert_ne!(deep.0, usual.0);
    assert_eq!(slow, usual);
    assert_eq!(fast, usual);
}

#[test]
fn a_boat_driven_down_a_river_ends_alike_however_many_frames_there_are_a_second() {
    let still = taped_at("", 60);
    let [slow, usual, fast] = [30, 60, 144].map(|rate| taped_at(RAPIDS, rate));

    assert!(usual.0.at[2] < still.0.at[2] - 5.0, "{usual:?} {still:?}");
    assert_eq!(slow, usual);
    assert_eq!(fast, usual);
}

#[test]
fn a_person_at_the_wheel_of_a_boat_steers_it_and_swims_where_they_get_out_over_water() {
    let (mut game, _) = begun("");

    let someone = entity(&game, "someone");

    game.advance(A_SIXTIETH);

    assert!(game.world.resource::<Bound>().0.is_in(DRIVING));

    press(&mut game, Key::KeyW, Press::Pressed);
    press(&mut game, Key::KeyD, Press::Pressed);
    played(&mut game, 240);

    let [screw, rudder] = ["screw", "rudder"].map(|part| {
        *game
            .world
            .get::<Standing>(entity(&game, part))
            .expect("it stands")
    });
    let boat = place(&game, "boat");

    press(&mut game, Key::KeyD, Press::Released);
    press(&mut game, Key::KeyW, Press::Released);

    assert!(sailing(&game, "boat").speed > 2.0);
    assert!(boat.bearing > 30.0, "{boat:?}");
    assert!(!screw.turned.abs_diff_eq(rudder.turned, 1e-2));

    tap(&mut game, Key::KeyE);
    played(&mut game, 240);

    let does = game.world.get::<Walking>(someone).map(Walking::does);
    let stands = place(&game, "someone").at;

    assert_eq!(seat_of(&game.world, someone), None);
    assert_eq!(does, Some(Doing::Swimming));
    assert!((-1.8..-0.8).contains(&stands[1]), "{stands:?}");
    assert_eq!(sailing(&game, "boat").rpm.to_bits(), 0.0_f32.to_bits());
}

#[test]
fn a_script_drives_a_boat_and_hears_its_speed_its_engine_and_its_screws() {
    let (mut game, _) = begun(DRIVEN);

    played(&mut game, 300);

    let faults = &game.world.resource::<Faults>().0;
    let boat = place(&game, "boat");

    assert!(faults.is_empty(), "{faults:?}");
    assert!(boat.at[0].hypot(boat.at[2]) > 8.0, "{boat:?}");
    assert!(boat.bearing > 20.0, "{boat:?}");
}

#[test]
fn a_boat_saved_under_way_comes_back_under_way_with_its_rudder_as_it_was() {
    comes_back_under_way(DRIVEN);
}

#[test]
fn a_boat_saved_on_a_wave_comes_back_on_that_wave() {
    comes_back_under_way(&format!("{DRIVEN}{WAVES}"));
}

#[test]
fn a_boat_saved_in_the_surf_comes_back_on_the_wave_it_was_on() {
    comes_back_under_way(&format!("{DRIVEN}{SHALLOWS}"));
}

#[test]
fn a_boat_saved_on_a_river_comes_back_on_that_river() {
    comes_back_under_way(&format!("{DRIVEN}{RAPIDS}"));
}

fn comes_back_under_way(also: &str) {
    let (mut game, scene) = begun(also);

    played(&mut game, 200);

    let section = section(&mut game, &scene);
    let mut back = back_from(&section, &scene);

    back.world.resource_mut::<Clock>().steps = game.world.resource::<Clock>().steps;
    back.world
        .resource_mut::<Scripts>()
        .read("drives.rhai", DRIVES)
        .expect("a script");

    let [was, is] = [&game, &back].map(|game| sailing(game, "boat"));

    assert!(was.rpm > 1000.0 && was.steered() > 0.4, "{was:?}");
    assert_eq!(
        (is.gear, is.rpm, is.throttle),
        (was.gear, was.rpm, was.throttle)
    );
    assert_eq!(is.steered().to_bits(), was.steered().to_bits());

    played(&mut game, 60);
    played(&mut back, 60);

    let [went_on, came_back] = [&game, &back].map(|game| {
        (
            place(game, "boat"),
            *game
                .world
                .get::<Moving>(entity(game, "boat"))
                .expect("it moves"),
        )
    });

    let apart = (0..3)
        .map(|way| (went_on.0.at[way] - came_back.0.at[way]).abs())
        .fold(0.0, f64::max);

    assert!(apart < 0.05, "{went_on:?} {came_back:?}");
    assert!((went_on.1.velocity - came_back.1.velocity).length() < 0.05);
}

#[test]
fn a_save_from_before_a_rudder_was_kept_comes_back_with_it_straight() {
    let (mut game, scene) = begun(DRIVEN);

    played(&mut game, 200);

    let mut section = section(&mut game, &scene);

    let kept = section
        .get_mut("driving")
        .and_then(Value::as_table_mut)
        .and_then(|driving| driving.get_mut("boat"))
        .and_then(Value::as_table_mut)
        .and_then(|boat| boat.remove("steered"));

    assert!(kept.is_some());

    let [was, is] = [&game, &back_from(&section, &scene)].map(|game| sailing(game, "boat"));

    assert_eq!((is.rpm, is.steer), (was.rpm, was.steer));
    assert_eq!(is.steered().to_bits(), 0.0_f64.to_bits());
}

#[test]
fn the_sample_basin_floats_its_boats_level_and_one_is_driven_round_and_one_away() {
    let scenes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes");
    let path = scenes.join("basin.toml");
    let mut game = Game::default();

    let mut prefabs = PrefabFiles::within(Roots::of(&path, None, &scenes));

    game.world
        .resource_mut::<Scripts>()
        .read(
            "scripts/circles.rhai",
            include_str!("../../../../scenes/scripts/circles.rhai"),
        )
        .expect("a script");

    let scene = prefabs
        .opened(&path, game.registry())
        .expect("the scene and its boats");

    game.world.insert_resource(prefabs);
    game.begin(&scene).expect("it begins");

    let began = place(&game, "circler/boat").at;
    let mut headings = [false; 4];
    let mut farthest: f64 = 0.0;

    for _ in 0..1800 {
        game.advance(A_SIXTIETH);

        let circler = place(&game, "circler/boat");
        let quarter = (circler.bearing.rem_euclid(360.0) / 90.0) as usize;

        headings[quarter.min(3)] = true;
        farthest = farthest.max((circler.at[0] - began[0]).hypot(circler.at[2] - began[2]));
    }

    let faults = &game.world.resource::<Faults>().0;
    let floats = place(&game, "mine/boat");

    assert!(faults.is_empty(), "{faults:?}");
    assert_eq!(headings, [true; 4]);
    assert!((10.0..60.0).contains(&farthest), "{farthest}");
    assert!(
        floats.roll.abs() < 1.0 && floats.pitch.abs() < 1.0,
        "{floats:?}"
    );
    assert!((floats.at[1] - 0.07).abs() < 0.02, "{floats:?}");

    tap(&mut game, Key::KeyE);

    assert_eq!(
        seat_of(&game.world, entity(&game, "someone")),
        Some(entity(&game, "mine/seat"))
    );

    press(&mut game, Key::KeyW, Press::Pressed);
    played(&mut game, 360);

    let gone = place(&game, "mine/boat").at;

    assert!(gone[2] < -15.0, "{gone:?}");
}
