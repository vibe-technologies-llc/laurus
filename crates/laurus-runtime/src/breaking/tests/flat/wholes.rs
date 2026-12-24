use std::time::Duration;

use laurus_physics::Moving;
use laurus_scene::{Clock, Place, Scene};
use laurus_script::Scripts;
use toml::Table;

use super::{A_SIXTIETH, FAST, RATES, back_from, entity, plays_until, scene, section};
use crate::{
    breaking::tests::no_script_failed,
    game::{Game, Taped},
};

const TURNED_AND_BALANCED: &str = r#"
laurus = "scene"
version = 1

[flat]
high = 9.0

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [60.0, 1.0, 1.0]

[entities.barrel]
place = { at = [-6.0, 0.6, 0.4], pitch = 90.0 }
solid = { shape = "cylinder", size = [1.2, 1.5, 1.2] }

[entities.plank]
place = { at = [-6.0, 1.3, -0.3], roll = 4.0 }
solid.size = [1.4, 0.1, 0.5]
body = {}

[entities.crate]
place = { at = [0.0, 2.0, 1.0], bearing = 35.0, pitch = 25.0, roll = 20.0 }
solid.size = [1.0, 0.7, 0.5]
body = {}

[entities.turning]
place = { at = [1.0, 0.2, 0.0] }
solid.size = [3.0, 0.4, 0.2]
body.moves = "led"
script.file = "turns.rhai"

[entities.water]
place.at = [10.0, -1.5, 0.0]
solid.size = [6.0, 2.0, 1.0]
fluid = {}
script.file = "rises.rhai"

[entities.raft]
place = { at = [9.0, 0.2, 0.0], bearing = 90.0 }
solid = { size = [0.5, 0.4, 1.2], density = 300.0 }
body = {}

[entities.stone]
place.at = [11.0, 0.3, 0.0]
solid = { shape = "ball", size = [0.6, 0.6, 0.6], density = 2400.0 }
body = {}
"#;

const TURNS: &str = "fn each_step(seconds) {\n\
                         let on = me.place.bearing + 60.0 * seconds;\n\
                         me.place.bearing = if on > 180.0 { on - 360.0 } else { on };\n\
                     }";
const RISES: &str = "let waited = 0.0;\n\
                     fn each_step(seconds) {\n\
                         waited += seconds;\n\
                         if waited > 1.5 && me.place.at.y < 0.9 {\n\
                             me.place.at.y += 0.8 * seconds;\n\
                         }\n\
                     }";
const LOOSE: [&str; 4] = ["plank", "crate", "raft", "stone"];
const WHILE_THE_WATER_RISES: u64 = 180;
const ONCE_IT_STANDS: u64 = 1500;

fn begun(scene: &Scene) -> Game {
    let mut game = Game::default();

    knows_its_scripts(&mut game);
    game.begin(scene).expect("it begins");
    game
}

fn knows_its_scripts(game: &mut Game) {
    let mut scripts = game.world.resource_mut::<Scripts>();

    for (file, text) in [("turns.rhai", TURNS), ("rises.rhai", RISES)] {
        scripts.read(file, text).expect("a script");
    }
}

fn stands(game: &Game) -> Vec<Place> {
    LOOSE
        .into_iter()
        .chain(["turning", "water"])
        .map(|name| {
            game.world
                .get::<Place>(entity(game, name))
                .expect("it stands")
                .clone()
        })
        .collect()
}

fn played(scene: &Scene, frame: Duration, steps: u64) -> Vec<Place> {
    let mut game = begun(scene);

    plays_until(&mut game, frame, steps);
    no_script_failed(&game);
    stands(&game)
}

#[test]
fn what_is_turned_balanced_and_lifted_in_a_plane_goes_the_same_to_the_bit_at_every_rate_and_on_a_tape()
 {
    let scene = scene(TURNED_AND_BALANCED);
    let [slowest, sixtieth, fast] = RATES.map(|frame| played(&scene, frame, ONCE_IT_STANDS));

    let mut game = begun(&scene);
    let mut again = begun(&scene);

    game.record();
    plays_until(&mut game, FAST, WHILE_THE_WATER_RISES);

    let tape: Vec<Taped> = game.recorded();

    for taped in &tape {
        again.replay(taped);
    }

    let raft = &sixtieth[2];

    assert!(
        (raft.at[1] - (1.9 - 0.5 * 0.3 + 0.1)).abs() < 0.3,
        "{raft:?}"
    );
    assert_eq!(slowest, sixtieth);
    assert_eq!(sixtieth, fast);
    assert_eq!(stands(&game), stands(&again));
}

#[test]
fn what_is_turned_balanced_and_lifted_in_a_plane_comes_back_from_a_save_and_comes_to_rest() {
    let scene = scene(TURNED_AND_BALANCED);
    let mut game = begun(&scene);

    plays_until(&mut game, A_SIXTIETH, WHILE_THE_WATER_RISES);

    let section = section(&mut game, &scene);
    let read: Table = section.to_string().parse().expect("toml");
    let [once, again] = [A_SIXTIETH, FAST].map(|frame| {
        let mut back = back_from(&read, &scene, WHILE_THE_WATER_RISES);

        knows_its_scripts(&mut back);

        back.advance(Duration::ZERO);

        let there = stands(&back);

        plays_until(&mut back, frame, ONCE_IT_STANDS);
        (there, back)
    });

    assert_eq!(once.0, stands(&game));
    assert_eq!(stands(&once.1), stands(&again.1));

    for name in ["plank", "raft", "stone"] {
        let moving = once.1.world.get::<Moving>(entity(&once.1, name));

        assert_eq!(moving, Some(&Moving::default()), "{name}");
    }

    assert_eq!(once.1.world.resource::<Clock>().steps, ONCE_IT_STANDS);
}
