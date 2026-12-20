use std::time::Duration;

use bevy_ecs::entity::Entity;
use laurus_interface::Slider;
use laurus_physics::Rail;
use laurus_runtime::Game;
use laurus_scene::{Error, Id, Known, Place, Scene};

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);

const A_LIFT_AND_ITS_PANEL: &str = r#"
laurus = "scene"
version = 1

[entities.shaft]
rail = { least = 0.0, most = 3.0, goes = 2.0, strength = 1e5 }

[entities.lift]
parent = "shaft"
solid.size = [2.0, 0.2, 2.0]
body.kilograms = 200.0

[entities.panel]
panel = { wide = 400.0, high = 60.0 }
slider = { at = 1.0, most = 3.0, step = 0.5 }
button.tells = "floor"
"#;

fn played(text: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(text, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");

    game
}

fn goes_on(game: &mut Game, seconds: usize) {
    for _ in 0..seconds * 60 {
        game.advance(A_SIXTIETH);
    }
}

fn named(game: &Game, id: &str) -> Entity {
    Id::new(id)
        .and_then(|id| game.world.resource::<Known>().entity(&id))
        .expect("it is in the scene")
}

#[test]
fn a_rail_and_a_slider_are_played_in_one_scene() {
    let mut game = played(A_LIFT_AND_ITS_PANEL);

    let shaft = named(&game, "shaft");
    let lift = named(&game, "lift");
    let panel = named(&game, "panel");

    goes_on(&mut game, 3);

    let up = game.world.get::<Place>(lift).expect("a lift").at;

    assert!((up[1] - 3.0).abs() < 0.05, "{up:?}");
    assert!(game.world.get::<Rail>(shaft).is_some());
    assert!(game.world.get::<Slider>(panel).is_some());
    assert!(game.world.get::<Slider>(shaft).is_none());
}

#[test]
fn a_joint_written_as_a_slider_is_told_that_a_rail_is_meant() {
    let written = A_LIFT_AND_ITS_PANEL.replace("rail = ", "slider = ");
    let refused = Scene::read(&written, Game::default().registry());

    assert!(matches!(
        refused,
        Err(Error::SaidOfAnother {
            part: "slider",
            meant: "rail",
            ..
        })
    ));
}
