use bevy_ecs::{entity::Entity, query::With};
use laurus_interface::Words;
use laurus_scene::{Lamp, Scene, Whole, Wind};
use laurus_script::{Error, Faults, Said, Scripts, Telling, Told, WhatScriptsWrote};

use super::{
    leaves,
    middle::Weather,
    played::{Played, entity},
};
use crate::{game::Game, motion::Motion};

const A_ROOM: &str = r#"
laurus = "scene"
version = 1

[wind]
toward = 10.0
speed = 2.0

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.someone-1]
place = {}
walker = {}
person.is_played = true

[entities.eyes-1]
parent = "someone-1"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.someone-2]
place.at = [3.0, 0.0, 0.0]
walker = {}
person.player = 2

[entities.eyes-2]
parent = "someone-2"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.lamp]
lamp = { lumens = 100.0, radius = 0.1 }

[entities.candle]
lamp.lumens = 12.0

[entities.dark]
place = {}

[entities.figure]
motion = { state = "rests", seconds = 0.0 }

[entities.flicker]
lamp.lumens = 30.0

[entities.score]
words.says = "none"

[entities.keeper]
script.file = "keeps.rhai"
"#;
const KEEPS: &str = r#"
let flickers = false;

fn told(what, with_it) {
    let lamp = find("lamp");

    if what == "both" {
        lamp.lamp.lumens = 250.0;

        return;
    }

    let candle = find("candle");
    let dark = find("dark");
    let figure = find("figure");
    let score = find("score");
    let whole = scene();

    lamp.lamp.lumens = 500.0;
    candle.lamp = ();
    dark.lamp = #{ lumens: 7.0 };
    figure.motion.state = "goes";
    score.words.says = "mine";
    whole.wind.speed = 30.0;
    flickers = true;
}

fn each_frame(seconds) {
    if flickers {
        let flicker = find("flicker");

        flicker.lamp.lumens = 31.0;
    }
}
"#;

fn begun() -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("keeps.rhai", KEEPS)
        .expect("a script");

    let scene = Scene::read(A_ROOM, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn is_told(game: &mut Game, what: &str) {
    let to = entity(game, "keeper").expect("known");

    game.world.resource_mut::<Told>().0.push(Telling {
        to,
        what: what.to_owned(),
        with_it: Said::Nothing,
    });
}

fn lumens(game: &Game, of: &str) -> Option<f32> {
    game.world
        .get::<Lamp>(entity(game, of).expect("known"))
        .map(|lamp| lamp.lumens)
}

fn state(game: &Game) -> String {
    game.world
        .get::<Motion>(entity(game, "figure").expect("known"))
        .expect("it moves")
        .state
        .clone()
}

fn says(game: &Game) -> String {
    game.world
        .get::<Words>(entity(game, "score").expect("known"))
        .expect("words")
        .says
        .clone()
}

fn wind(game: &mut Game) -> f32 {
    let mut winds = game.world.query_filtered::<&Wind, With<Whole>>();

    winds.single(&game.world).expect("a wind").speed
}

fn faults(game: &Game) -> &[(Entity, Error)] {
    &game.world.resource::<Faults>().0
}

#[test]
fn what_a_script_of_who_joined_writes_alone_goes_back_to_what_the_host_has() {
    let mut played = Played::by(begun(), begun(), Weather::FAR_OFF);

    played.is_seated();
    is_told(&mut played.guest, "alone");
    played.frames(20);

    let guest = &mut played.guest;

    assert!(faults(guest).is_empty(), "{:?}", faults(guest));
    assert_eq!(lumens(guest, "lamp"), Some(500.0));
    assert_eq!(lumens(guest, "candle"), None);
    assert_eq!(lumens(guest, "dark"), Some(7.0));
    assert_eq!(state(guest), "goes");
    assert_eq!(wind(guest), 30.0);

    played.frames(60);

    let guest = &mut played.guest;

    assert_eq!(lumens(guest, "lamp"), Some(100.0));
    assert_eq!(lumens(guest, "candle"), Some(12.0));
    assert_eq!(lumens(guest, "dark"), None);
    assert_eq!(state(guest), "rests");
    assert_eq!(wind(guest), 2.0);
    assert_eq!(lumens(guest, "flicker"), Some(31.0));
    assert_eq!(says(guest), "mine");
}

#[test]
fn what_a_script_writes_on_both_is_seen_at_once_and_stays() {
    let mut played = Played::by(begun(), begun(), Weather::FAR_OFF);

    played.is_seated();
    is_told(&mut played.guest, "both");
    played.frames(6);
    is_told(&mut played.host, "both");

    for _ in 0..120 {
        assert_eq!(lumens(&played.guest, "lamp"), Some(250.0));

        played.frame();
    }

    assert_eq!(lumens(&played.host, "lamp"), Some(250.0));
}

#[test]
fn what_scripts_write_is_noted_only_while_a_host_has_the_last_word() {
    let mut played = Played::by(begun(), begun(), Weather::FAR_OFF);

    played.is_seated();

    assert!(played.guest.world.contains_resource::<WhatScriptsWrote>());
    assert!(!played.host.world.contains_resource::<WhatScriptsWrote>());

    leaves(&mut played.host);
    played.frames(700);
    is_told(&mut played.guest, "alone");
    played.frames(90);

    assert!(!played.guest.world.contains_resource::<WhatScriptsWrote>());
    assert_eq!(lumens(&played.guest, "lamp"), Some(500.0));
}
