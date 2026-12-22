use std::time::Duration;

use glam::Vec3;
use laurus_input::{Input, Now};
use laurus_physics::{Driving, Rolling, Walking};
use laurus_platform::{Key, Press};
use laurus_scene::{Clock, Place, Scene, Sprite, Standing};

use super::{
    DRIVING, STEER, THROTTLE, seat_of,
    tests::{A_SIXTIETH, MOST_STEPS_OF_A_FRAME, STEPS_TAPED, entity, place, played, press, tap},
};
use crate::{
    behind::ViewsBehind,
    game::{Bound, Game, Taped},
    stage::watched,
};

const SOMEONE_BESIDE: &str = r#"
[entities.someone]
place.at = [-1.2, 0.0, 0.4]
walker = {}
person.is_played = true
sprite = { high = 1.8, pivot_up = 0.0 }
heads = {}

[entities.eyes]
parent = "someone"
place.at = [0.0, 1.6, 0.0]
view = {}
"#;

const A_ROAD: &str = r#"
laurus = "scene"
version = 1
flat = {}

[entities.road]
place.at = [0.0, -0.5, 0.0]
solid.size = [400.0, 1.0, 1.0]

[entities.car]
place.at = [0.0, 0.6, 0.3]
solid.size = [3.6, 0.6, 1.0]
body.kilograms = 900.0
vehicle = {}
sprite = {}
heads = {}

[entities.seat]
parent = "car"
place.at = [-0.2, 0.1, 0.0]
seat.out = [-2.4, -0.5, 0.0]

[entities.front]
parent = "car"
place.at = [1.2, -0.25, 0.1]
wheel = { steers = true, drives = true }

[entities.back]
parent = "car"
place.at = [-1.2, -0.25, 0.1]
wheel = { drives = true, held_by_hand = true }
"#;

const A_POOL: &str = r#"
laurus = "scene"
version = 1
flat = {}

[entities.pool]
place.at = [0.0, -5.0, 0.0]
solid.size = [1000.0, 10.0, 1.0]
fluid = {}

[entities.boat]
place.at = [0.0, 0.23, 0.0]
solid.size = [4.8, 0.8, 1.8]
body.kilograms = 1500.0
boat = {}

[entities.screw]
parent = "boat"
place.at = [-2.0, -0.45, 0.0]
screw = {}
"#;

fn begun(scene: &str, also: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(&format!("{scene}{also}"), game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn at_the_wheel(craft: &str) -> String {
    let seat = if craft == "car" {
        String::new()
    } else {
        "[entities.seat]\nparent = \"boat\"\nplace.at = [0.0, 0.4, 0.0]\nseat = {}\n".to_owned()
    };

    format!(
        "{seat}[entities.someone]\nparent = \"seat\"\nwalker = {{}}\nperson.is_played = true\n\
         [entities.eyes]\nparent = \"someone\"\nplace.at = [0.0, 1.6, 0.0]\nview = {{}}\n"
    )
}

fn asked_of_a_step(step: u64) -> Input {
    let now = |by: f32| Now {
        held: by != 0.0,
        by: [by, 0.0],
        ..Now::default()
    };

    let (throttle, steer) = match step {
        0..150 => (0.0, 1.0),
        150..240 => (0.4, 0.0),
        _ => (0.0, -1.0),
    };

    Input::default()
        .with(THROTTLE, now(throttle))
        .with(STEER, now(steer))
}

fn taped_at(frames_a_second: u64, scene: &str, craft: &str) -> (Place, Driving, Vec<Rolling>) {
    let mut game = begun(scene, &at_the_wheel(craft));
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

    let turning: &[&str] = if craft == "car" {
        &["front", "back"]
    } else {
        &["screw"]
    };
    let rolling = turning
        .iter()
        .map(|id| {
            *game
                .world
                .get::<Rolling>(entity(&game, id))
                .expect("it turns")
        })
        .collect();

    let driving = *game
        .world
        .get::<Driving>(entity(&game, craft))
        .expect("it is driven");

    (place(&game, craft), driving, rolling)
}

#[test]
fn a_car_and_a_boat_go_in_a_plane_alike_at_thirty_sixty_and_two_hundred_and_forty_frames_a_second()
{
    for (scene, craft, far, deep) in [(A_ROAD, "car", 10.0, 0.3), (A_POOL, "boat", 2.0, 0.0)] {
        let [slow, plain, fast] = [30, 60, 240].map(|rate| taped_at(rate, scene, craft));

        assert!(slow.0.at[0] > far, "{craft} {:?}", slow.0);
        assert_eq!(slow.0.at[2], deep, "{craft} {:?}", slow.0);
        assert_eq!(slow, plain, "{craft}");
        assert_eq!(slow, fast, "{craft}");
    }
}

fn speed_of(game: &Game, craft: &str) -> f32 {
    game.world
        .get::<Driving>(entity(game, craft))
        .expect("it is driven")
        .speed
}

#[test]
fn a_person_drives_the_way_the_key_points_in_a_plane_with_the_wheels_turning_in_the_picture() {
    let mut game = begun(A_ROAD, SOMEONE_BESIDE);

    let someone = entity(&game, "someone");
    let front = entity(&game, "front");

    game.advance(A_SIXTIETH);
    tap(&mut game, Key::KeyE);

    let feet = |game: &Game| {
        let stands = |id: &str| {
            *game
                .world
                .get::<Standing>(entity(game, id))
                .expect("it stands")
        };

        stands("someone").at.distance(stands("seat").at)
    };

    assert_eq!(seat_of(&game.world, someone), Some(entity(&game, "seat")));
    assert!(game.world.resource::<Bound>().0.is_in(DRIVING));
    assert!(feet(&game) < 1e-6);

    let mut spun = 0.0;

    for (key, way) in [(Key::KeyD, 1.0), (Key::KeyA, -1.0)] {
        press(&mut game, key, Press::Pressed);
        played(&mut game, 360);
        press(&mut game, key, Press::Released);

        let speed = speed_of(&game, "car");
        let turned = game.world.get::<Standing>(front).expect("it stands").turned;
        let through = turned * Vec3::Z;
        let flips = ["car", "someone"].map(|id| {
            game.world
                .get::<Sprite>(entity(&game, id))
                .expect("a sprite")
                .flips_across
        });

        assert!(f64::from(speed) * way > 2.0, "{way} {speed}");
        assert!(through.distance(Vec3::Z) < 1e-4, "{through}");
        assert_eq!(flips, [way < 0.0; 2]);

        spun += (turned * Vec3::X).y.abs();
    }

    assert!(spun > 1e-3, "{spun}");

    game.world.resource_mut::<ViewsBehind>().0 = true;
    game.advance(A_SIXTIETH);

    let eyes = *game
        .world
        .get::<Standing>(entity(&game, "eyes"))
        .expect("eyes");
    let seen = watched(&game.world).expect("someone is watched");

    assert!(seen.position.distance(eyes.at) < 1e-6);

    press(&mut game, Key::Space, Press::Pressed);
    played(&mut game, 480);
    tap(&mut game, Key::KeyE);
    press(&mut game, Key::Space, Press::Released);
    played(&mut game, 60);

    let car = place(&game, "car").at;
    let stood = place(&game, "someone").at;

    assert_eq!(seat_of(&game.world, someone), None);
    assert!(
        game.world
            .get::<Walking>(someone)
            .is_some_and(|walking| walking.stands)
    );
    assert!(speed_of(&game, "car").abs() < 0.01, "{car:?}");
    assert!(stood[1].abs() < 0.05, "{stood:?}");
    assert!((car[0] - stood[0] - 2.4).abs() < 0.3, "{stood:?} {car:?}");
}
