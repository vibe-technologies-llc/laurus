use std::time::Duration;

use bevy_ecs::entity::Entity;
use laurus_physics::{Measure, measure_of};
use laurus_scene::{Clock, Id, Place, Scene};
use laurus_script::{Faults, Scripts};

use super::tests::{A_SIXTIETH, entity, place};
use crate::{
    game::{Game, Taped},
    regions::with_the_regions,
    saves::{changes_in, comes_back_in, names_what_has_none, section_of},
};

const STEPS: u64 = 240;

const A_WORKSHOP: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [100.0, 1.0, 100.0]

[entities.lever]
place.at = [6.0, 2.0, 0.0]
hinge = { turns = 30.0, strength = 500.0, most = 60.0 }

[entities.handle]
parent = "lever"
place.at = [0.5, 0.0, 0.0]
solid.size = [1.0, 0.1, 0.1]
body = { gravity = 0.0 }

[entities.runner]
place.at = [-6.0, 2.0, 0.0]
place.roll = 90.0
rail = { rests_at = 0.3, pull = 500.0 }

[entities.drawer]
parent = "runner"
solid.size = [0.3, 0.3, 0.3]
body = { gravity = 0.0 }

[entities.post]
place.at = [3.0, 1.0, 3.0]
solid.size = [0.2, 2.0, 0.2]
body = { kept_from_turning = "xyz" }

[entities.car]
place.at = [0.0, 0.6, 0.0]
solid.size = [1.7, 0.5, 4.0]
body.kilograms = 1200.0
vehicle = {}
script.file = "tells.rhai"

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
"#;

const TELLS: &str = r#"
let steps = 0;

fn each_step(seconds) {
    steps += 1;

    drive(me, 0.5, 0.0, 0.0);

    let lever = joint_stands(find("lever"));

    if lever == () || lever.at < -0.1 || lever.at > 61.0 {
        throw "the lever stands nowhere it may";
    }

    if joint_stands(me) != () {
        throw "a car is no joint";
    }

    let wheels = wheels(me);

    if wheels.len() != 4 || wheels[0].wheel != find("front-left") {
        throw "the wheels are not told in their order";
    }

    for wheel in wheels {
        if wheel.touches && (wheel.on != find("floor") || wheel.load < 0.0) {
            throw "a wheel stands on " + wheel.on;
        }

        if !wheel.touches && wheel.keys().len() != 2 {
            throw "a wheel in the air says more than it may";
        }
    }

    if steps == 90 && (lever.speed - 30.0).abs() > 2.0 {
        throw "the lever goes at " + lever.speed;
    }

    if steps == 200 {
        if wheels_touching(me) != 4 {
            throw "not all wheels are down";
        }

        if (joint_stands(find("runner")).at - 0.3).abs() > 0.01 {
            throw "the drawer is not at its place";
        }
    }
}
"#;

fn begun() -> (Game, Scene) {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("tells.rhai", TELLS)
        .expect("a script");

    let scene = Scene::read(A_WORKSHOP, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");

    (game, scene)
}

fn measured(game: &Game, joint: &str) -> Measure {
    measure_of(&game.world, entity(game, joint)).expect("it is measured")
}

fn faults_of(game: &Game) -> Vec<String> {
    game.world
        .resource::<Faults>()
        .0
        .iter()
        .map(|(_, error)| error.to_string())
        .collect()
}

fn told_at(frames_a_second: u64) -> (Vec<Place>, Vec<Measure>) {
    let (mut game, _) = begun();
    let passed = Duration::from_nanos(1_000_000_000 / frames_a_second);

    while game.world.resource::<Clock>().steps < STEPS {
        game.replay(&Taped {
            passed,
            ..Taped::default()
        });
    }

    assert_eq!(game.world.resource::<Clock>().steps, STEPS);
    assert_eq!(faults_of(&game), Vec::<String>::new());

    (
        ["car", "handle", "drawer", "post"]
            .map(|of| place(&game, of))
            .into(),
        ["lever", "runner"].map(|of| measured(&game, of)).into(),
    )
}

#[test]
fn joints_wheels_and_what_is_kept_are_told_alike_at_thirty_and_at_a_hundred_and_forty_four_frames_a_second()
 {
    assert_eq!(told_at(30), told_at(144));
}

#[test]
fn a_lever_is_read_as_it_is_turned_and_as_it_was_after_a_save() {
    let (mut game, scene) = begun();

    for _ in 0..60 {
        game.advance(A_SIXTIETH);
    }

    let turned = measured(&game, "lever");

    assert!((turned.at - 30.0).abs() < 2.0, "{turned:?}");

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

    let loaded = measured(&back, "lever");

    assert!(
        (loaded.at - turned.at).abs() < 0.05,
        "{loaded:?} {turned:?}"
    );
    assert!(
        (loaded.speed - turned.speed).abs() < 0.5,
        "{loaded:?} {turned:?}"
    );

    back.advance(A_SIXTIETH);

    assert!((measured(&back, "lever").at - turned.at).abs() < 1.0);
}
