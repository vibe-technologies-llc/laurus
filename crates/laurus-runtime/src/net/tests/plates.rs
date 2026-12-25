use std::path::Path;

use glam::DVec3;
use laurus_interface::Words;
use laurus_net::Conditions;
use laurus_platform::{Key as Pressed, Press};
use laurus_scene::Name;

use super::{
    Scratch,
    played::{A_FRAME, Played, entity, place, presses},
    seeds::over_seeds,
};
use crate::{game::Game, scenario::Scenario};

#[derive(Clone, Copy)]
enum Whose {
    Host,
    Guest,
}

fn plates(scratch: &Scratch) -> Game {
    let scene = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/plates.toml");

    Scenario::open(&scene, &scratch.folders(), Game::default())
        .expect("the sample opens")
        .game
}

fn walks_alone(game: &mut Game, key: Pressed, until: impl Fn(DVec3) -> bool) {
    presses(game, key, Press::Pressed);

    for _ in 0..600 {
        if until(place(game, "someone-1")) {
            break;
        }

        game.advance(A_FRAME);
    }

    assert!(
        until(place(game, "someone-1")),
        "stands at {}",
        place(game, "someone-1")
    );

    presses(game, key, Press::Released);

    for _ in 0..30 {
        game.advance(A_FRAME);
    }
}

fn name_of(game: &Game, id: &str) -> String {
    let entity = entity(game, id).expect("known");

    game.world.get::<Name>(entity).expect("named").0.clone()
}

fn says(game: &Game, id: &str) -> String {
    let entity = entity(game, id).expect("known");

    game.world.get::<Words>(entity).expect("words").says.clone()
}

fn walks(played: &mut Played, who: Whose, key: Pressed, until: impl Fn(DVec3) -> bool) {
    let person = match who {
        Whose::Host => "someone-1",
        Whose::Guest => "someone-2",
    };
    let presses_it = |played: &mut Played, press| {
        let game = match who {
            Whose::Host => &mut played.host,
            Whose::Guest => &mut played.guest,
        };

        presses(game, key, press);
    };

    presses_it(played, Press::Pressed);

    assert!(
        played.until(|played| until(place(&played.host, person))),
        "{person} stands at {}",
        place(&played.host, person)
    );

    presses_it(played, Press::Released);
    played.milliseconds(500);
}

fn is_open(played: &Played) -> bool {
    place(&played.host, "gate").y > 2.9 && place(&played.guest, "gate").y > 2.9
}

fn both_go_through(network: Conditions) {
    let scratch = Scratch::new("plates");
    let mut played = Played::by(plates(&scratch), plates(&scratch), network);

    played.is_seated();

    assert!(place(&played.host, "gate").y < 1.1);

    walks(&mut played, Whose::Guest, Pressed::KeyW, |at| at.z < 2.2);
    walks(&mut played, Whose::Guest, Pressed::KeyA, |at| at.x < -2.3);

    assert!(played.until(is_open));

    walks(&mut played, Whose::Host, Pressed::KeyA, |at| at.x < 0.05);
    walks(&mut played, Whose::Host, Pressed::KeyW, |at| at.z < -2.0);

    assert!(played.until(|played| name_of(&played.guest, "tally") == "1"));

    walks(&mut played, Whose::Host, Pressed::KeyA, |at| at.x < -2.3);

    assert!(played.until(is_open));

    walks(&mut played, Whose::Guest, Pressed::KeyD, |at| at.x > -0.05);
    walks(&mut played, Whose::Guest, Pressed::KeyW, |at| at.z < -1.5);

    assert!(played.until(|played| {
        [&played.host, &played.guest]
            .iter()
            .all(|game| says(game, "sign") == "Through: 2 of 2")
    }));

    assert!(says(&played.host, "notice").starts_with("You host."));
    assert!(says(&played.guest, "notice").starts_with("You joined."));
}

#[test]
fn the_gate_of_the_sample_for_several_is_passed_by_both_on_a_good_network() {
    over_seeds(2, || both_go_through(Conditions::GOOD));
}

#[test]
fn the_gate_of_the_sample_for_several_is_passed_by_both_on_a_poor_network() {
    over_seeds(2, || both_go_through(Conditions::POOR));
}

#[test]
fn whoever_plays_the_sample_for_several_alone_holds_the_gate_with_the_crate() {
    let scratch = Scratch::new("plates-alone");
    let mut game = plates(&scratch);

    walks_alone(&mut game, Pressed::KeyS, |at| at.z > 5.6);
    walks_alone(&mut game, Pressed::KeyA, |at| at.x < -2.45);
    walks_alone(&mut game, Pressed::KeyW, |at| at.z < 3.1);

    assert!(place(&game, "crate").z < 2.6, "{}", place(&game, "crate"));

    walks_alone(&mut game, Pressed::KeyD, |at| at.x > 0.0);
    walks_alone(&mut game, Pressed::KeyW, |at| at.z < -1.5);

    assert!(place(&game, "gate").y > 2.9);
    assert_eq!(says(&game, "sign"), "Through: 1 of 2");
    assert!(says(&game, "notice").starts_with("A plate holds the gate."));
}
