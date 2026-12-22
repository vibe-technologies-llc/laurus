use std::time::Duration;

use bevy_ecs::{entity::Entity, query::With};
use laurus_interface::Words;
use laurus_scene::{Lamp, Registry, Scene, Value, Whole, Wind};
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

const A_WORKSHOP: &str = r#"
[entities.wall]
tilemap.tiles = """
1 1 1
1 1 1
"""

[entities.flag]
sprite.columns = 4
flipbook = { clips = "waves 0-3 6\nstands 1 3", clip = "waves" }

[entities.guard]
place.at = [6.0, 0.0, 6.0]
walker = {}
mind.state = "rests"

[entities.rests]
parent = "guard"
intent = { name = "rests", begins = true }

[entities.watches]
parent = "guard"
intent.name = "watches"

[entities.alarmed]
parent = "guard"
intent.name = "alarmed"

[entities.is-told]
parent = "guard"
turn = { from = "rests", to = "alarmed", when = "alarm" }

[entities.sentry]
place.at = [-6.0, 0.0, 6.0]
walker = {}
mind.state = "sits"

[entities.sits]
parent = "sentry"
intent = { name = "sits", begins = true }

[entities.looks]
parent = "sentry"
intent.name = "looks"

[entities.runner]
place.at = [6.0, 0.0, -6.0]
walker = {}

[entities.speed]
parent = "figure"
value.name = "speed"

[entities.leaps]
parent = "figure"
value = { name = "leaps", is = "trigger" }

[entities.smile]
parent = "figure"
morph = { name = "smile", share = 0.4 }

[entities.fire]
particles.plays = true

[entities.screen]
video.plays = false

[entities.doll]
ragdoll = {}
"#;
const WORKS: &str = r#"
fn told(what, with_it) {
    paint_tiles(find("wall"), 0, 0, 2, 1, 5);
    play_frames(find("flag"), "stands");
    signal(find("guard"), "alarm");
    set_mind_state(find("sentry"), "looks");
    go_to(find("runner"), vec(9, 0, -9));
    set_value(find("figure"), "speed", 3.0);
    trigger(find("figure"), "leaps");
    set_morph(find("figure"), "smile", 0.5);
    burst(find("fire"), 7);
    stop_particles(find("fire"));
    play_video(find("screen"));
    go_limp(find("doll"));
}
"#;

fn begun() -> Game {
    begun_with(A_ROOM, KEEPS)
}

fn begun_with(scene: &str, script: &str) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("keeps.rhai", script)
        .expect("a script");

    let scene = Scene::read(scene, game.registry()).expect("a scene");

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

fn is_in(game: &Game, of: &str, part: &str, field: &str) -> Value {
    let registry = game.world.resource::<Registry>();
    let entity = game.world.entity(entity(game, of).expect("known"));

    registry
        .part(part)
        .expect("a part")
        .get(entity, field)
        .unwrap_or(Value::Nothing)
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
fn what_a_verb_changes_in_a_part_goes_back_as_what_a_script_writes_does() {
    const CHANGED: [(&str, &str, &str); 13] = [
        ("wall", "tilemap", "tiles"),
        ("flag", "flipbook", "clip"),
        ("guard", "mind", "state"),
        ("sentry", "mind", "state"),
        ("runner", "navigates", "to"),
        ("speed", "value", "number"),
        ("leaps", "value", "set"),
        ("smile", "morph", "weight"),
        ("smile", "morph", "share"),
        ("fire", "particles", "let_go"),
        ("fire", "particles", "plays"),
        ("screen", "video", "plays"),
        ("doll", "ragdoll", "is_limp"),
    ];

    for frames in [30, 60, 144] {
        let [host, guest] = [0, 1].map(|_| begun_with(&format!("{A_ROOM}{A_WORKSHOP}"), WORKS));

        let mut played = Played::by(host, guest, Weather::FAR_OFF).at_frames_a_second(frames);

        let all = |game: &Game| {
            CHANGED.map(|(of, part, field)| ((of, field), is_in(game, of, part, field)))
        };

        played.is_seated();

        let before = all(&played.guest);

        is_told(&mut played.guest, "work");
        played.milliseconds(400);

        for (was, is) in before.iter().zip(all(&played.guest)) {
            assert!(*was != is, "{is:?} at {frames}");
        }

        played.milliseconds(1100);

        assert_eq!(all(&played.guest), before);
        assert_eq!(all(&played.host), before);
    }
}

#[test]
fn what_a_verb_does_on_both_stays_from_the_first_though_the_host_tells_of_that_part_all_along() {
    for frames in [30, 60, 144] {
        let [host, guest] = [0, 1].map(|_| begun_with(&format!("{A_ROOM}{A_WORKSHOP}"), WORKS));

        let mut played = Played::by(host, guest, Weather::FAR_OFF).at_frames_a_second(frames);

        played.is_seated();
        is_told(&mut played.guest, "work");
        played.milliseconds(100);
        is_told(&mut played.host, "work");

        let ends = played.middle.now() + Duration::from_millis(1500);

        while played.middle.now() < ends {
            for (of, part, field, holds) in [
                ("flag", "flipbook", "clip", "stands"),
                ("guard", "mind", "state", "alarmed"),
                ("sentry", "mind", "state", "looks"),
            ] {
                assert_eq!(
                    is_in(&played.guest, of, part, field),
                    Value::Text(holds.to_owned()),
                    "{of} at {frames}"
                );
            }

            played.frame();
        }
    }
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
