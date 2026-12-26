use std::{path::Path, time::Duration};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf};
use laurus_input::{Input, Now};
use laurus_physics::{Driving, Rolling, Walking};
use laurus_platform::{Event, Key, PadButton, PadId, Press, Side};
use laurus_scene::{Clock, Id, Known, Place, Scene, Standing};
use laurus_script::{Faults, Scripts};

use super::{DRIVING, HANDBRAKE, STEER, THROTTLE, seat_of};
use crate::{
    game::{Bound, Game, Taped},
    person::ON_FOOT,
    prefabs::PrefabFiles,
    regions::with_the_regions,
    roots::Roots,
    saves::{changes_in, comes_back_in, names_what_has_none, section_of},
};

pub(super) const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
pub(super) const STEPS_TAPED: u64 = 360;
pub(super) const MOST_STEPS_OF_A_FRAME: usize = 8;

const A_YARD: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, -100.0]
solid.size = [200.0, 1.0, 400.0]

[entities.car]
place.at = [0.0, 0.6, 0.0]
solid.size = [1.7, 0.5, 4.0]
body.kilograms = 1200.0
vehicle = {}

[entities.seat]
parent = "car"
place.at = [-0.4, 0.6, 0.3]
seat = {}

[entities.front-left]
parent = "car"
place.at = [-0.8, -0.25, -1.3]
wheel = { steers = true, drives = true }

[entities.front-right]
parent = "car"
place.at = [0.8, -0.25, -1.3]
wheel = { steers = true, drives = true }

[entities.back-left]
parent = "car"
place.at = [-0.8, -0.25, 1.3]
wheel = { held_by_hand = true }

[entities.back-right]
parent = "car"
place.at = [0.8, -0.25, 1.3]
wheel = { held_by_hand = true }

[entities.tyre]
parent = "front-left"
place.at = [0.0, 0.0, 0.0]
"#;

pub(super) const BESIDE_IT: &str = r#"
[entities.someone]
place.at = [-2.0, 0.02, 0.0]
walker = {}
person.is_played = true

[entities.eyes]
parent = "someone"
place.at = [0.0, 1.6, 0.0]
view = {}
"#;

pub(super) const IN_IT: &str = r#"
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
[entities.car.script]
file = "drives.rhai"
"#;

const DRIVES: &str = r#"
let wheels = 0;

fn each_step(seconds) {
    drive(me, 1.0, 0.25, 0.0);
    wheels = wheels_touching(me);

    if speed(me) > 1.0 && gear(me) < 1 {
        throw "it went ahead in gear " + gear(me);
    }

    if driver(me) != () {
        throw "nobody sits in it";
    }
}
"#;

pub(super) fn begun(also: &str) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("drives.rhai", DRIVES)
        .expect("a script");

    let scene = Scene::read(&format!("{A_YARD}{also}"), game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

pub(super) fn entity(game: &Game, of: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(of).expect("an id"))
        .expect("it is known")
}

pub(super) fn place(game: &Game, of: &str) -> Place {
    game.world
        .get::<Place>(entity(game, of))
        .expect("it is placed")
        .clone()
}

fn driving(game: &Game) -> Driving {
    game.world
        .get::<Driving>(entity(game, "car"))
        .copied()
        .unwrap_or_default()
}

pub(super) fn press(game: &mut Game, key: Key, press: Press) {
    game.world
        .resource_mut::<Bound>()
        .0
        .hear(&Event::Key { key, press });
}

pub(super) fn tap(game: &mut Game, key: Key) {
    press(game, key, Press::Pressed);
    game.advance(A_SIXTIETH);
    press(game, key, Press::Released);
    game.advance(A_SIXTIETH);
}

pub(super) fn played(game: &mut Game, frames: usize) {
    for _ in 0..frames {
        game.advance(A_SIXTIETH);
    }
}

pub(super) fn asked_of_a_step(step: u64) -> Input {
    let now = |by: f32| Now {
        held: by != 0.0,
        by: [by, 0.0],
        ..Now::default()
    };

    let throttle = match step {
        0..150 => 1.0,
        150..240 => 0.3,
        _ => -1.0,
    };
    let steer = if (90..270).contains(&step) { 0.6 } else { 0.0 };

    Input::default()
        .with(THROTTLE, now(throttle))
        .with(STEER, now(steer))
        .with(HANDBRAKE, now(f32::from(u8::from(step >= 330))))
}

fn taped_at(frames_a_second: u64) -> (Place, Driving, Vec<Rolling>) {
    let mut game = begun(IN_IT);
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

    let mut wheels = game.world.query::<(&Id, &Rolling)>();

    let mut rolling: Vec<(Id, Rolling)> = wheels
        .iter(&game.world)
        .map(|(id, rolling)| (id.clone(), *rolling))
        .collect();

    rolling.sort_by(|(one, _), (other, _)| one.cmp(other));

    assert_eq!(game.world.resource::<Clock>().steps, STEPS_TAPED);

    (
        place(&game, "car"),
        driving(&game),
        rolling.into_iter().map(|(_, rolling)| rolling).collect(),
    )
}

#[test]
fn a_car_driven_from_a_tape_ends_alike_at_thirty_and_at_a_hundred_and_forty_four_frames_a_second() {
    let slow = taped_at(30);
    let fast = taped_at(144);

    assert!(slow.0.at[0].hypot(slow.0.at[2]) > 15.0, "{:?}", slow.0);
    assert!(slow.0.bearing.abs() > 10.0, "{:?}", slow.0);
    assert_eq!(slow.2.len(), 4);
    assert_eq!(slow, fast);
}

#[test]
fn a_person_gets_in_drives_away_and_gets_out_beside_the_car_left_with_its_handbrake_on() {
    let mut game = begun(BESIDE_IT);

    let someone = entity(&game, "someone");
    let seat = entity(&game, "seat");

    game.advance(A_SIXTIETH);
    tap(&mut game, Key::KeyE);

    assert_eq!(seat_of(&game.world, someone), Some(seat));
    assert!(game.world.resource::<Bound>().0.is_in(DRIVING));
    assert!(!game.world.resource::<Bound>().0.is_in(ON_FOOT));

    press(&mut game, Key::KeyW, Press::Pressed);
    played(&mut game, 420);
    press(&mut game, Key::KeyW, Press::Released);

    let gone = place(&game, "car").at;
    let fastest = driving(&game).speed;

    assert!(gone[2] < -20.0, "{gone:?}");
    assert!(driving(&game).gear >= 2, "{:?}", driving(&game));

    press(&mut game, Key::KeyS, Press::Pressed);

    for _ in 0..600 {
        if driving(&game).speed < 0.3 {
            break;
        }

        game.advance(A_SIXTIETH);
    }

    press(&mut game, Key::KeyS, Press::Released);
    press(&mut game, Key::Space, Press::Pressed);
    played(&mut game, 30);

    assert!(
        driving(&game).speed.abs() < 0.3,
        "{fastest} {:?}",
        driving(&game)
    );

    tap(&mut game, Key::KeyE);
    press(&mut game, Key::Space, Press::Released);
    played(&mut game, 120);

    let car = place(&game, "car").at;
    let stood = place(&game, "someone").at;
    let walking = game
        .world
        .get::<Walking>(someone)
        .copied()
        .unwrap_or_default();

    assert_eq!(seat_of(&game.world, someone), None);
    assert!(game.world.get::<ChildOf>(someone).is_none());
    assert!(game.world.resource::<Bound>().0.is_in(ON_FOOT));
    assert!(driving(&game).handbrake);
    assert!(walking.stands, "{walking:?}");
    assert!(stood[1].abs() < 0.05, "{stood:?}");
    assert!(
        (1.0..2.5).contains(&(stood[0] - car[0]).hypot(stood[2] - car[2])),
        "{stood:?} {car:?}"
    );
}

const A_FRIEND_BESIDE_IT: &str = r#"
[entities.first]
place.at = [30.0, 0.02, 0.0]
walker = {}
person.is_played = true

[entities.eyes]
parent = "first"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.friend]
place.at = [-2.0, 0.02, 0.0]
walker = {}
person.player = 2
"#;

#[test]
fn a_second_player_gets_in_with_the_only_pad_and_drives_while_the_first_walks() {
    let mut game = begun(A_FRIEND_BESIDE_IT);
    let pad = PadId(1);

    let friend = entity(&game, "friend");
    let seat = entity(&game, "seat");

    let hears = |game: &mut Game, event: &Event| {
        game.world.resource_mut::<Bound>().0.hear(event);
        game.advance(A_SIXTIETH);
    };
    let taps = |game: &mut Game, button: PadButton| {
        for press in [Press::Pressed, Press::Released] {
            hears(game, &Event::PadButton { pad, button, press });
        }
    };

    game.world
        .resource_mut::<Bound>()
        .0
        .first_keeps_to_the_keyboard(true);
    taps(&mut game, PadButton::Back);
    taps(&mut game, PadButton::West);

    assert_eq!(seat_of(&game.world, friend), Some(seat));

    press(&mut game, Key::KeyW, Press::Pressed);
    hears(
        &mut game,
        &Event::PadTrigger {
            pad,
            side: Side::Right,
            to: 1.0,
        },
    );
    played(&mut game, 240);

    assert!(place(&game, "car").at[2] < -8.0);
    assert!(place(&game, "first").at[2] < -5.0);
}

#[test]
fn a_script_drives_a_car_and_hears_its_gear_speed_and_wheels() {
    let mut game = begun(DRIVEN);

    played(&mut game, 240);

    let faults = &game.world.resource::<Faults>().0;
    let car = place(&game, "car");

    assert!(faults.is_empty(), "{faults:?}");
    assert!(car.at[0].hypot(car.at[2]) > 15.0, "{car:?}");
    assert!(car.bearing.abs() > 10.0, "{car:?}");
    assert_eq!(driving(&game).touching, 4);
}

#[test]
fn a_save_keeps_the_gear_and_the_engine_turning_as_they_were() {
    let text = format!("{A_YARD}{DRIVEN}");
    let mut game = begun(DRIVEN);

    let scene = Scene::read(&text, game.registry()).expect("a scene");

    played(&mut game, 150);

    with_the_regions(&mut game.world, |regions, world| {
        names_what_has_none(world, regions);
    });

    let everyone: Vec<Entity> = game
        .world
        .query::<(Entity, &Id)>()
        .iter(&game.world)
        .map(|(entity, _)| entity)
        .collect();
    let section = section_of(&mut game.world, &scene, &everyone);

    let mut back = Game::default();

    let changed = changes_in(&section, back.registry())
        .and_then(|changes| changes.made_to(scene.clone()))
        .expect("a scene");

    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, &section);

    let [was, is] = [driving(&game), driving(&back)];

    assert!(section.contains_key("driving"), "{section}");
    assert!(was.gear >= 1 && was.rpm > 1000.0, "{was:?}");
    assert_eq!((is.gear, is.rpm), (was.gear, was.rpm));
    assert_eq!(
        (is.throttle, is.steer, is.handbrake),
        (was.throttle, was.steer, was.handbrake)
    );
}

#[test]
fn a_wheel_is_shown_turned_steered_and_sunk_while_its_hub_stays_where_it_was_put() {
    let mut game = begun(DRIVEN);

    let wheel = entity(&game, "front-left");
    let tyre = entity(&game, "tyre");

    played(&mut game, 60);

    let hub = place(&game, "front-left");
    let car = *game
        .world
        .get::<Standing>(entity(&game, "car"))
        .expect("the car stands");
    let [shown, under] =
        [wheel, tyre].map(|entity| *game.world.get::<Standing>(entity).expect("it stands"));
    let rolling = *game.world.get::<Rolling>(wheel).expect("it rolls");

    let unturned = car.with(&hub);

    assert_eq!(hub.at, [-0.8, -0.25, -1.3]);
    assert!(rolling.touches && rolling.sunk > 0.01, "{rolling:?}");
    assert!(rolling.steered.abs() > 0.01, "{rolling:?}");
    assert!(
        shown.at[1] > unturned.at[1] + 0.01,
        "{shown:?} {unturned:?}"
    );
    assert!(!shown.turned.abs_diff_eq(unturned.turned, 1e-3));
    assert_eq!(shown, under);
}

#[test]
fn the_sample_scene_stands_its_cars_on_their_wheels_and_drives_one_round_and_one_away() {
    let scenes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes");
    let path = scenes.join("drive.toml");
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
        .expect("the scene and its cars");

    game.world.insert_resource(prefabs);
    game.begin(&scene).expect("it begins");
    played(&mut game, 120);

    let touching = |game: &Game, car: &str| {
        game.world
            .get::<Driving>(entity(game, car))
            .copied()
            .unwrap_or_default()
    };
    let circles = touching(&game, "circler/car");

    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert_eq!(touching(&game, "mine/car").touching, 4);
    assert_eq!(circles.touching, 4);
    assert!(circles.speed > 3.0, "{circles:?}");

    tap(&mut game, Key::KeyE);

    assert_eq!(
        seat_of(&game.world, entity(&game, "someone")),
        Some(entity(&game, "mine/seat"))
    );

    press(&mut game, Key::KeyW, Press::Pressed);
    played(&mut game, 360);

    let gone = place(&game, "mine/car").at;

    assert!(gone[2] < -40.0, "{gone:?}");
}

const OPENS: &str = r#"
fn begins() { asks("open", "KeyE, PadWest"); }
fn each_frame(seconds) {
    if pressed("open") { me.place.at.y += 1.0; }
}
"#;

const A_DOOR: &str = r#"
[entities.door]
place.at = [40.0, 0.0, 0.0]
script.file = "opens.rhai"
"#;

const FAR_FROM_IT: &str = r#"
[entities.someone]
place.at = [30.0, 0.02, 0.0]
walker = {}
person.is_played = true

[entities.eyes]
parent = "someone"
place.at = [0.0, 1.6, 0.0]
view = {}
"#;

const SOMEONE_AT_ITS_WHEEL: &str = r#"
[entities.driver]
parent = "seat"
place.at = [0.0, -1.6, 0.0]
walker = {}
person = {}
"#;

fn begun_beside_a_door(also: &str) -> Game {
    let mut game = Game::default();

    let mut scripts = game.world.resource_mut::<Scripts>();

    scripts.read("drives.rhai", DRIVES).expect("a script");
    scripts.read("opens.rhai", OPENS).expect("a script");

    let scene = Scene::read(&format!("{A_YARD}{A_DOOR}{also}"), game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game.advance(A_SIXTIETH);
    game
}

fn opened(game: &Game) -> f64 {
    place(game, "door").at[1]
}

fn taps_west(game: &mut Game) {
    for press in [Press::Pressed, Press::Released] {
        game.world
            .resource_mut::<Bound>()
            .0
            .hear(&Event::PadButton {
                pad: PadId(1),
                button: PadButton::West,
                press,
            });
        game.advance(A_SIXTIETH);
    }
}

#[test]
fn a_script_hears_the_keys_that_get_in_from_someone_who_walks_with_no_car_near() {
    let mut game = begun_beside_a_door(FAR_FROM_IT);

    tap(&mut game, Key::KeyE);
    taps_west(&mut game);

    assert_eq!(opened(&game), 2.0);
}

#[test]
fn beside_a_free_seat_the_keys_that_get_in_get_in_and_no_script_hears_them() {
    for by_pad in [false, true] {
        let mut game = begun_beside_a_door(BESIDE_IT);

        let someone = entity(&game, "someone");
        let seat = entity(&game, "seat");

        if by_pad {
            taps_west(&mut game);
        } else {
            press(&mut game, Key::KeyE, Press::Pressed);
            played(&mut game, 5);
        }

        assert_eq!(seat_of(&game.world, someone), Some(seat));
        assert_eq!(opened(&game), 0.0);
    }
}

#[test]
fn a_script_hears_them_again_beside_a_car_whose_seats_are_all_taken() {
    let mut game = begun_beside_a_door(&format!("{BESIDE_IT}{SOMEONE_AT_ITS_WHEEL}"));

    let someone = entity(&game, "someone");

    tap(&mut game, Key::KeyE);
    taps_west(&mut game);

    assert_eq!(seat_of(&game.world, someone), None);
    assert_eq!(opened(&game), 2.0);
}
