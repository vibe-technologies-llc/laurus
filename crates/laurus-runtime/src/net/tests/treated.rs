use laurus_scene::{Id, Known, Scene};
use laurus_script::Scripts;

use super::{A_FRAME, all_until, game_of, hosted, joins};
use crate::{game::Game, sound::treatments::Treats};

const A_CALL: &str = r#"
laurus = "scene"
version = 1

[entities.line]
treats = { group = "voices", share = 0.4, over = 0.2, keeps_from = 300.0, keeps_to = 3400.0, driven = 12.0 }
script.file = "call.rhai"
"#;
const GOES_BAD: &str = r#"
let seconds_gone = 0.0;

fn each_step(seconds) {
    seconds_gone += seconds;

    if seconds_gone > 2.0 {
        let line = find("line");

        line.treats.share = 1.0;
        line.treats.keeps_to = 1800.0;
    }
}
"#;

fn treats_of(game: &Game) -> Option<Treats> {
    let line = game
        .world
        .resource::<Known>()
        .entity(&Id::new("line").expect("an id"))?;

    game.world.get::<Treats>(line).cloned()
}

#[test]
fn who_joined_hears_a_group_treated_as_the_host_does_and_as_it_changes() {
    let mut host = Game::default();
    let mut client = game_of(Vec::new());

    host.world
        .resource_mut::<Scripts>()
        .read("call.rhai", GOES_BAD)
        .expect("a script");

    let scene = Scene::read(A_CALL, host.registry()).expect("a scene");
    let at = {
        host.begin(&scene).expect("it begins");
        hosted(&mut host)
    };

    host.advance(A_FRAME);
    joins(&mut client, at);

    let comes_treated = all_until(&mut [&mut host, &mut client], |games| {
        treats_of(games[1]).is_some_and(|treats| treats.share == 0.4 && treats.driven == 12.0)
    });
    let goes_bad = all_until(&mut [&mut host, &mut client], |games| {
        treats_of(games[1]).is_some_and(|treats| treats.share == 1.0)
    });

    assert!(comes_treated && goes_bad, "{:?}", treats_of(&client));
    assert_eq!(treats_of(&client), treats_of(&host));
}
