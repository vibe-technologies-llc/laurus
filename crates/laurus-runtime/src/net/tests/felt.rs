use laurus_platform::{Key as Pressed, Press};
use laurus_scene::Scene;
use laurus_script::{Said, Scripts, script_keeps_the};

use super::{
    middle::FAIR,
    played::{Played, entity, presses},
};
use crate::game::Game;

const YARD: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [400.0, 1.0, 400.0]

[entities.someone-1]
place.at = [30.0, 0.0, 0.0]
walker = {}
person.is_played = true

[entities.eyes-1]
parent = "someone-1"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.someone-2]
place = {}
walker = {}
person.player = 2

[entities.eyes-2]
parent = "someone-2"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.gate]
place.at = [0.0, 1.0, -3.0]
solid = { size = [2.0, 2.0, 2.0], lets_through = true }
script.file = "feels.rhai"

[entities.crate]
place.at = [5.0, 8.0, 0.0]
solid.size = [1.0, 1.0, 1.0]
body.kilograms = 5.0
script.file = "feels.rhai"

[entities.idle]
place.at = [5.2, 1.5, 0.0]
solid = { size = [3.0, 1.0, 3.0], lets_through = true }
script.file = "feels.rhai"
"#;
const FEELS: &str = r#"
let heard = [];
let now = [];

fn touches(other, blow) {
    blow.other = other.id;
    heard.push(blow);
}

fn each_frame(seconds) {
    now = [];

    for thing in touching(me) { now.push(thing.id); }
}
"#;

fn begun() -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("feels.rhai", FEELS)
        .expect("a script");

    let scene = Scene::read(YARD, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn kept(game: &Game, of: &str, variable: &str) -> Vec<Said> {
    match script_keeps_the(&game.world, entity(game, of).expect("known"), variable) {
        Some(Said::List(all)) => all,
        other => panic!("{other:?}"),
    }
}

#[test]
fn who_joined_feels_what_their_own_machine_moves_and_of_a_led_crate_only_what_it_passes_through() {
    let mut played = Played::by(begun(), begun(), FAIR);

    played.is_seated();
    played.milliseconds(2000);
    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
    played.milliseconds(2000);
    presses(&mut played.guest, Pressed::KeyW, Press::Released);
    played.milliseconds(1000);

    let texts = |all: &[&str]| -> Vec<Said> {
        all.iter()
            .map(|text| Said::Text((*text).to_owned()))
            .collect()
    };
    let met = |game: &Game, who: &str| -> Vec<Said> {
        kept(game, who, "heard")
            .into_iter()
            .map(|blow| match blow {
                Said::Table(blow) => blow["other"].clone(),
                other => panic!("{other:?}"),
            })
            .collect()
    };

    for game in [&played.host, &played.guest] {
        assert_eq!(met(game, "gate"), texts(&["floor", "someone-2"]));
        assert_eq!(kept(game, "gate", "now"), texts(&["floor", "someone-2"]));
        assert_eq!(met(game, "idle"), texts(&["crate"]));
    }

    assert_eq!(met(&played.host, "crate"), texts(&["idle", "floor"]));
    assert_eq!(kept(&played.host, "crate", "now"), texts(&["floor"]));
    assert_eq!(met(&played.guest, "crate"), texts(&["idle"]));
    assert_eq!(kept(&played.guest, "crate", "now"), []);
}
