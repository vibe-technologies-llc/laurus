use std::{collections::BTreeMap, sync::Arc, time::Duration};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf};
use glam::DVec3;
use laurus_asset::Ground;
use laurus_input::{Input, Now};
use laurus_physics::{Body, Driving, Moving, Solid, Walking};
use laurus_scene::{Clock, Id, Known, Place, Scene};
use laurus_script::{Faults, Scripts};

use super::Boxes;
use crate::{
    game::{Game, Taped},
    motion::Rigs,
    navigation::what_stands_still_is_placed,
    ragdolls::tests::figure,
};

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const FRAMES: usize = 240;
const STEPS_OF_A_GAME_LOADED: u64 = 600;
const FRAME_ANOTHER_COMES: usize = 90;

const A_YARD: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [200.0, 1.0, 200.0]

[entities.table]
place = { at = [2.0, 0.6, 1.0], bearing = 25.0 }
solid.size = [1.5, 1.2, 1.5]

[entities.pillar]
place.at = [-3.0, 1.0, -1.0]
solid = { shape = "cylinder", size = [1.0, 2.0, 1.0] }

[entities.meadow]
place.at = [0.0, 1.5, 0.0]
strewn = { model = "tuft.glb", size = [12.0, 3.0, 12.0] }
"#;

const WHO_MOVES: &str = r#"
[entities.stroller]
place.at = [-20.0, 0.0, 0.0]
walker = {}
script.file = "strolls.rhai"

[entities.someone]
place.at = [0.0, 0.0, 30.0]
walker = {}
person.is_played = true

[entities.eyes]
parent = "someone"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.ball]
place.at = [1.0, 2.6, 2.0]
solid = { shape = "ball", size = [0.4, 0.4, 0.4], bounce = 0.6 }
body = {}
script.file = "is-thrown.rhai"

[entities.lift]
place.at = [30.0, 0.5, 0.0]
solid.size = [4.0, 1.0, 4.0]
body.moves = "led"
script.file = "rises.rhai"

[entities.on-the-lift]
place.at = [30.0, 1.5, 0.0]
solid = {}
body = {}

[entities.hinge]
place.at = [40.0, 1.5, 0.0]
hinge = {}

[entities.door]
parent = "hinge"
place.at = [0.5, 0.0, 0.0]
solid.size = [1.0, 2.0, 0.1]
body.kilograms = 20.0
script.file = "is-thrown.rhai"

[entities.car]
place.at = [60.0, 0.6, 0.0]
solid.size = [1.7, 0.5, 4.0]
body.kilograms = 1200.0
vehicle = {}
script.file = "drives.rhai"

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
wheel = {}

[entities.back-right]
parent = "car"
place.at = [0.8, -0.25, 1.3]
wheel = {}

[entities.pool]
place.at = [-60.0, 2.0, 0.0]
solid.size = [40.0, 4.0, 40.0]
fluid = {}

[entities.boat]
place.at = [-60.0, 4.2, 0.0]
solid.size = [1.8, 0.8, 4.8]
body.kilograms = 1500.0
boat = {}
script.file = "drives.rhai"

[entities.screw]
parent = "boat"
place.at = [0.0, -0.45, 2.0]
screw = {}

[entities.who-falls]
place.at = [0.0, 0.0, -30.0]
walker = {}
model.file = "figure.glb"
motion = { clip = "stand", plays = false }
ragdoll = {}
script.file = "is-struck.rhai"

[entities.gate]
place.at = [-20.0, 1.2, 0.0]
solid = { size = [3.0, 2.0, 3.0], lets_through = true }
script.file = "hears.rhai"

[entities.tally]
place.at = [0.0, 0.0, 0.0]
"#;

const SCRIPTS: [(&str, &str); 6] = [
    (
        "strolls.rhai",
        "fn each_step(seconds) { walk(me, vec(0.0, 0.0, 1.4)); }",
    ),
    (
        "is-thrown.rhai",
        "fn begins() { set_velocity(me, vec(1.5, 2.0, -1.0)); }",
    ),
    (
        "rises.rhai",
        "fn each_step(seconds) { me.place.at += vec(0.0, seconds * 0.5, 0.0); }",
    ),
    (
        "drives.rhai",
        "fn each_step(seconds) { drive(me, 0.8, 0.3, 0.0); }",
    ),
    (
        "is-struck.rhai",
        r#"
let steps = 0;

fn each_step(seconds) {
    steps += 1;

    if steps == 20 {
        strike(me, stands_at(me) + vec(0.1, 1.3, 0.1), vec(20.0, 0.0, -140.0));
    }
}
"#,
    ),
    (
        "hears.rhai",
        r#"
fn touches(other) { let tally = find("tally"); tally.place.at += vec(1.0, 0.0, 0.0); }
fn lets_go(other) { let tally = find("tally"); tally.place.at += vec(0.0, 1.0, 0.0); }
"#,
    ),
];

type AsItGoes = (Place, Option<Moving>, Option<Walking>, Option<Driving>);

fn made() -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Rigs>()
        .keep("figure.glb", &mut figure());

    let mut scripts = game.world.resource_mut::<Scripts>();

    for (file, text) in SCRIPTS {
        scripts.read(file, text).expect("a script");
    }

    game
}

fn scene(game: &Game) -> Scene {
    Scene::read(&format!("{A_YARD}{WHO_MOVES}"), game.registry()).expect("a scene")
}

fn begun() -> Game {
    let mut game = made();

    let scene = scene(&game);

    game.begin(&scene).expect("it begins");
    game
}

fn entity(game: &Game, id: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it is known")
}

fn ground_of(boxes: &Boxes, game: &Game) -> Arc<Ground> {
    let ground = boxes.ground_of(entity(game, "meadow"));

    Arc::clone(ground.expect("something bears"))
}

fn walks_on(game: &mut Game) {
    let ahead = Now {
        held: true,
        by: [0.0, 1.0],
        ..Now::default()
    };

    game.replay(&Taped {
        passed: A_SIXTIETH,
        steps: vec![Input::default().with("walk", ahead); 4],
        ..Taped::default()
    });
}

fn another_comes(game: &mut Game) {
    let beside = Place {
        at: [-1.0, 3.0, 3.0],
        ..Place::default()
    };

    game.world.spawn((
        Id::new("another").expect("an id"),
        beside,
        Solid::default(),
        Body::default(),
    ));
}

fn as_all_goes(game: &mut Game) -> BTreeMap<Id, String> {
    let mut bodies = game.world.query::<(
        &Id,
        &Place,
        Option<&Moving>,
        Option<&Walking>,
        Option<&Driving>,
    )>();

    bodies
        .iter(&game.world)
        .map(|(id, place, moving, walking, driving)| {
            let goes: AsItGoes = (
                place.clone(),
                moving.copied(),
                walking.cloned(),
                driving.copied(),
            );

            (id.clone(), format!("{goes:?}"))
        })
        .collect()
}

fn came(game: &Game, id: &str, from: [f64; 3]) -> f64 {
    let place = game.world.get::<Place>(entity(game, id)).expect("a place");

    DVec3::from(place.at).distance(DVec3::from(from))
}

#[test]
fn whoever_moves_in_a_scene_whose_plants_are_sown_in_a_box_goes_as_in_one_without_to_the_bit() {
    let [mut sown, mut bare] = [begun(), begun()];
    let mut boxes = Boxes::default();

    assert_eq!(as_all_goes(&mut sown), as_all_goes(&mut bare));

    for waits in [true, false, false] {
        boxes.follow(&mut sown.world, false, waits);

        assert_eq!(as_all_goes(&mut sown), as_all_goes(&mut bare));
    }

    for frame in 0..FRAMES {
        for game in [&mut sown, &mut bare] {
            if frame == FRAME_ANOTHER_COMES {
                another_comes(game);
            }

            walks_on(game);
        }

        boxes.follow(&mut sown.world, false, false);

        assert_eq!(as_all_goes(&mut sown), as_all_goes(&mut bare), "{frame}");
    }

    let faults = &sown.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");

    for (id, from, metres) in [
        ("stroller", [-20.0, 0.0, 0.0], 4.0),
        ("someone", [0.0, 0.0, 30.0], 4.0),
        ("ball", [1.0, 2.6, 2.0], 2.0),
        ("lift", [30.0, 0.5, 0.0], 1.5),
        ("on-the-lift", [30.0, 1.5, 0.0], 1.5),
        ("door", [0.5, 0.0, 0.0], 0.2),
        ("car", [60.0, 0.6, 0.0], 5.0),
        ("boat", [-60.0, 4.2, 0.0], 2.0),
        ("who-falls", [0.0, 0.0, -30.0], 0.2),
    ] {
        assert!(
            came(&sown, id, from) > metres,
            "{id} {}",
            came(&sown, id, from)
        );
    }

    let tally = sown.world.get::<Place>(entity(&sown, "tally"));

    assert_eq!(tally.expect("a place").at, [1.0, 1.0, 0.0]);
}

#[test]
fn what_is_sown_over_is_the_same_to_the_bit_in_a_game_just_loaded_a_step_later_and_in_a_world_that_stands_still()
 {
    let mut game = begun();
    let mut boxes = Boxes::default();

    game.world.resource_mut::<Clock>().steps = STEPS_OF_A_GAME_LOADED;
    boxes.follow(&mut game.world, false, true);

    let before_a_step = ground_of(&boxes, &game);

    walks_on(&mut game);
    boxes.follow(&mut game.world, false, true);

    let after_it = ground_of(&boxes, &game);

    let mut still = made();

    let scene = scene(&still);
    let mut boxes = Boxes::default();

    still.fill(&scene).expect("it is filled");
    still.stand();
    boxes.follow(&mut still.world, true, true);

    let in_the_editor = ground_of(&boxes, &still);

    assert!(Arc::ptr_eq(&before_a_step, &after_it));
    assert!(before_a_step.is_sounded_as(&in_the_editor));
}

#[test]
fn a_world_that_stands_still_is_placed_and_every_body_in_it_left_as_it_was_found() {
    let mut game = begun();

    let thrown = entity(&game, "ball");
    let car = entity(&game, "car");
    let nowhere = game
        .world
        .spawn((Body::default(), Solid::default(), ChildOf(car)))
        .id();
    let before = as_all_goes(&mut game);
    let moving = game.world.get::<Moving>(thrown).copied();

    for _ in 0..3 {
        what_stands_still_is_placed(&mut game.world);

        assert_eq!(as_all_goes(&mut game), before);
        assert_eq!(game.world.get::<Moving>(thrown).copied(), moving);
        assert!(!game.world.entity(nowhere).contains::<Place>());
        assert!(!game.world.entity(nowhere).contains::<Moving>());
    }

    assert!(moving.is_some());
}
