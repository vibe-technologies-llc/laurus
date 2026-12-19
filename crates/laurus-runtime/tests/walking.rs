use std::time::Duration;

use bevy_ecs::entity::Entity;
use laurus_physics::{Doing, Walker, Walking};
use laurus_runtime::{Bound, Event, Game, Key, Press};
use laurus_scene::{Id, Known, Place, Registry, Scene};
use laurus_script::{Faults, Scripts};

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const A_MINUTE: usize = 60 * 60;
const AT_THE_EYES: f64 = 1.6;

const A_COURSE: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, -4.0]
solid.size = [6.0, 1.0, 14.0]

[entities.passage]
place.at = [0.0, 1.7, -3.0]
solid.size = [6.0, 1.0, 2.0]

[entities.ladder]
place.at = [0.0, 1.5, -7.95]
solid = { size = [0.6, 3.0, 0.1], is_climbed = true }

[entities.ledge]
place.at = [0.0, 0.5, -11.0]
solid.size = [6.0, 5.0, 6.0]

[entities.bottom]
place.at = [0.0, -1.5, -18.0]
solid.size = [6.0, 1.0, 8.0]

[entities.pool]
place.at = [0.0, 0.85, -18.0]
solid.size = [6.0, 3.7, 8.0]
fluid = {}

[entities.shore]
place.at = [0.0, 0.5, -25.0]
solid.size = [6.0, 5.0, 6.0]

[entities.someone]
place.at = [0.0, 0.02, 0.0]
walker = {}
"#;

const PLAYED: &str = r#"
person.is_played = true

[entities.eyes]
parent = "someone"
place.at = [0.0, 1.6, 0.0]
view = {}
"#;

const LED: &str = r#"
script.file = "goes.rhai"
"#;

const GOES: &str = r#"
let did = [];

fn each_step(seconds) {
    let z = me.place.at.z;

    me.walker.crouches = z < -1 && z > -4.5;

    if did.is_empty() || did[did.len() - 1] != doing(me) { did.push(doing(me)); }

    walk(me, vec(0, 0, if z > -24 { -1.5 } else { 0 }));

    if z <= -24 && did != ["in the air", "on foot", "climbing", "on foot", "in the air", "swimming", "climbing", "on foot"] {
        throw "it did " + did;
    }
}
"#;

fn begun(who: &str) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("goes.rhai", GOES)
        .expect("a script");

    let scene = Scene::read(&format!("{A_COURSE}{who}"), game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn entity(game: &Game, of: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(of).expect("an id"))
        .expect("it is known")
}

fn at(game: &Game, of: &str) -> [f64; 3] {
    game.world
        .get::<Place>(entity(game, of))
        .expect("it is placed")
        .at
}

fn who_walks(game: &mut Game) -> (Doing, bool) {
    let mut walkers = game.world.query::<(&Walking, &Walker)>();

    let (walking, walker) = walkers.single(&game.world).expect("someone");

    (walking.does(), walker.is_low)
}

fn press(game: &mut Game, key: Key, press: Press) {
    game.world
        .resource_mut::<Bound>()
        .0
        .hear(&Event::Key { key, press });
}

#[test]
fn a_person_goes_the_whole_course_and_the_tape_of_it_ends_in_the_same_place() {
    let mut played = begun(PLAYED);
    let mut replayed = begun(PLAYED);

    let mut lowest = AT_THE_EYES;
    let mut did = Vec::new();

    played.record();
    played.advance(A_SIXTIETH);
    press(&mut played, Key::KeyW, Press::Pressed);
    press(&mut played, Key::KeyC, Press::Pressed);

    for frame in 0..A_MINUTE {
        let [_, _, z] = at(&played, "someone");

        if z < -2.5 {
            press(&mut played, Key::KeyC, Press::Released);
        }

        if z < -24.0 {
            break;
        }

        played.advance(Duration::from_micros(9_000 + 700 * (frame % 23) as u64));
        lowest = lowest.min(at(&played, "eyes")[1]);

        let (doing, _) = who_walks(&mut played);

        if did.last() != Some(&doing) {
            did.push(doing);
        }
    }

    let tape = played.recorded();

    for taped in &tape {
        replayed.replay(taped);
    }

    let ends = at(&played, "someone");

    assert!((ends[1] - 3.0).abs() < 0.03 && ends[2] < -24.0, "{ends:?}");
    assert!(did.contains(&Doing::Climbing) && did.contains(&Doing::Swimming));
    assert!((lowest - 0.9).abs() < 1e-3, "{lowest}");
    assert!((at(&played, "eyes")[1] - AT_THE_EYES).abs() < 1e-6);
    assert_eq!(ends, at(&replayed, "someone"));
    assert_eq!(at(&played, "eyes"), at(&replayed, "eyes"));
}

#[test]
fn a_script_leads_a_walker_through_all_of_it_and_is_told_what_it_does() {
    let mut game = begun(LED);

    for _ in 0..A_MINUTE {
        game.advance(A_SIXTIETH);
    }

    let faults = &game.world.resource::<Faults>().0;
    let ends = at(&game, "someone");

    assert!(faults.is_empty(), "{faults:?}");
    assert!((ends[1] - 3.0).abs() < 0.03 && ends[2] < -23.9, "{ends:?}");
}

#[test]
fn what_is_written_under_a_low_ceiling_begins_there_low_and_rises_where_there_is_room() {
    let mut game = begun(PLAYED);

    press(&mut game, Key::KeyW, Press::Pressed);
    press(&mut game, Key::KeyC, Press::Pressed);

    while at(&game, "someone")[2] > -3.0 {
        game.advance(A_SIXTIETH);
    }

    let registry = game
        .world
        .remove_resource::<Registry>()
        .expect("a registry");
    let halfway = Scene::of(&mut game.world, &registry);

    let mut again = Game::default();

    again.begin(&halfway).expect("it begins");

    for _ in 0..60 {
        again.advance(A_SIXTIETH);
    }

    let stays = at(&again, "someone");

    assert!(who_walks(&mut again).1);
    assert!((0.0..0.03).contains(&stays[1]), "{stays:?}");

    press(&mut again, Key::KeyW, Press::Pressed);

    for _ in 0..180 {
        again.advance(A_SIXTIETH);
    }

    assert!(!who_walks(&mut again).1);
    assert!((at(&again, "eyes")[1] - AT_THE_EYES).abs() < 1e-6);
}

#[test]
fn who_would_rather_press_once_stays_low_until_they_press_again() {
    let mut game = begun(&PLAYED.replace(
        "person.is_played = true",
        "person = { is_played = true, crouch_stays = true }",
    ));

    let taps = |game: &mut Game| {
        press(game, Key::KeyC, Press::Pressed);
        game.advance(A_SIXTIETH);
        press(game, Key::KeyC, Press::Released);

        for _ in 0..30 {
            game.advance(A_SIXTIETH);
        }

        who_walks(game).1
    };

    game.advance(A_SIXTIETH);

    assert!(taps(&mut game));
    assert!(!taps(&mut game));
}

#[test]
fn a_person_in_water_goes_the_way_they_look_and_rises_and_dives_by_keys() {
    let mut game = begun(&PLAYED.replace(
        "place.at = [0.0, 1.6, 0.0]",
        "place = { at = [0.0, 1.6, 0.0], pitch = -60.0 }",
    ));

    let someone = entity(&game, "someone");

    game.world
        .get_mut::<Place>(someone)
        .expect("it is placed")
        .at = [0.0, 1.17, -15.0];

    let mut sinks_with = |key: Option<Key>| {
        let before = at(&game, "someone")[1];

        if let Some(key) = key {
            press(&mut game, key, Press::Pressed);
        }

        for _ in 0..60 {
            game.advance(A_SIXTIETH);
        }

        if let Some(key) = key {
            press(&mut game, key, Press::Released);
        }

        assert_eq!(who_walks(&mut game), (Doing::Swimming, false));

        before - at(&game, "someone")[1]
    };

    assert!(sinks_with(None).abs() < 0.2);
    assert!(sinks_with(Some(Key::KeyW)) > 0.3);
    assert!(sinks_with(Some(Key::Space)) < -0.3);
    assert!(sinks_with(Some(Key::KeyC)) > 0.5);
}

#[test]
fn a_script_makes_one_jump_in_a_wind_and_it_is_blown_away_from_who_stands() {
    let wind = r#"
[entities.wind]
place.at = [0.0, 4.0, 0.0]
solid.size = [50.0, 8.0, 50.0]
fluid = { density = 1.2, speed = 20.0 }

[entities.other]
place.at = [2.0, 0.02, 0.0]
walker = {}
"#;
    let jumps = "fn each_step(seconds) { if doing(me) == \"on foot\" { leap(me, 0.5); } }";

    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("goes.rhai", jumps)
        .expect("a script");

    let scene = Scene::read(&format!("{A_COURSE}{LED}{wind}"), game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");

    for _ in 0..120 {
        game.advance(A_SIXTIETH);
    }

    let [jumped, stood] = ["someone", "other"].map(|of| at(&game, of)[2]);

    assert!(stood > -0.02, "{stood}");
    assert!(jumped < -0.5, "{jumped}");
}
