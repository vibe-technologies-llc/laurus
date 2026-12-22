use std::fs;

use laurus_scene::Name;

use super::{
    Scratch,
    middle::Weather,
    played::{Played, entity},
};
use crate::{game::Game, net::Net, scenario::Scenario};

const A_YARD: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [400.0, 1.0, 400.0]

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

[entities.shed]
from = "shed.toml"

[entities.door]
place.at = [0.0, 0.0, -8.0]
script.file = "door.rhai"
"#;
const A_SHED: &str = r#"
laurus = "scene"
version = 1

[entities.beam]
place.at = [0.0, 3.0, -8.0]
"#;

fn a_yard(at: &Scratch, door: &str) -> Game {
    for (file, text) in [
        ("yard.toml", A_YARD),
        ("shed.toml", A_SHED),
        ("door.rhai", door),
    ] {
        fs::write(at.0.join(file), text).expect("a file");
    }

    Scenario::open(&at.0.join("yard.toml"), &at.folders(), Game::default())
        .expect("a scene")
        .game
}

fn differs(game: &Game) -> Vec<String> {
    game.world
        .resource::<Net>()
        .differs()
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn one_whose_script_is_an_older_one_joins_and_both_are_told_which_file_differs() {
    let [here, there] = ["older-here", "older-there"].map(Scratch::new);

    let host = a_yard(
        &here,
        "fn each_frame(seconds) { for what in differs() { me.name = what; } }",
    );
    let guest = a_yard(&there, "fn begins() { me.name = \"stays shut\"; }");

    let mut played = Played::by(host, guest, Weather::FOUL);

    played.is_seated();

    let wanted = ["the script door.rhai is not the same there as here"];
    let is_told = |played: &Played| {
        [&played.host, &played.guest]
            .iter()
            .all(|game| differs(game) == wanted)
    };

    assert!(played.until(is_told));

    played.frame();

    assert!(played.guest.world.resource::<Net>().is_joined());
    assert!(entity(&played.guest, "shed/beam").is_some());

    let door = entity(&played.host, "door").expect("the door");

    assert_eq!(
        played.host.world.get::<Name>(door),
        Some(&Name(wanted[0].to_owned()))
    );
}

#[test]
fn two_who_play_the_same_files_are_told_that_nothing_differs() {
    let [here, there] = ["same-here", "same-there"].map(Scratch::new);
    let door = "fn begins() { me.name = \"opens\"; }";

    let mut played = Played::by(a_yard(&here, door), a_yard(&there, door), Weather::FAIR);

    played.is_seated();
    played.frames(30);

    assert!(differs(&played.host).is_empty());
    assert!(differs(&played.guest).is_empty());
}
