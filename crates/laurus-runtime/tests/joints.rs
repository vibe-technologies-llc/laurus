use std::time::Duration;

use bevy_ecs::{entity::Entity, world::Mut};
use laurus_interface::Slider;
use laurus_physics::{Hinge, Rail, Socket};
use laurus_runtime::Game;
use laurus_scene::{Error, Id, Known, Place, Registry, Scene};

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

const A_DOOR_AND_A_LAMP: &str = r#"
laurus = "scene"
version = 1

[entities.jamb]
place.at = [4.0, 1.1, 0.0]
hinge = { least = -10.0, most = 100.0, rests_at = 0.0, pull = 30.0, slowed = 0.6 }

[entities.door]
parent = "jamb"
place = { at = [0.0, 0.0, 0.5], bearing = 90.0 }
solid.size = [1.0, 2.0, 0.05]
body.kilograms = 30.0

[entities.hook]
place = { at = [0.0, 3.0, 0.0], pitch = 90.0 }
socket = { leans = 60.0, twists = 10.0 }

[entities.lamp]
parent = "hook"
place.at = [0.0, 0.5, 0.0]
solid.size = [0.1, 1.0, 0.1]
body.kilograms = 2.0
"#;

fn played(text: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(text, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");

    game
}

fn goes_on_for(game: &mut Game, seconds: usize) {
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

    goes_on_for(&mut game, 3);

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

#[test]
fn a_door_and_a_lamp_written_as_they_swing_come_to_rest_where_they_would_have() {
    let stands = |game: &Game, id| {
        game.world
            .get::<Place>(named(game, id))
            .expect("it stands")
            .clone()
    };
    let mut goes_on = played(A_DOOR_AND_A_LAMP);

    goes_on.advance(A_SIXTIETH * 12);

    let half_way = stands(&goes_on, "door");
    let written = goes_on
        .world
        .resource_scope(|world, registry: Mut<'_, Registry>| {
            Scene::of(world, &registry).written(&registry)
        });
    let mut comes_back = played(&written);

    assert!(
        half_way.bearing > 10.0 && half_way.bearing < 89.0,
        "{half_way:?}"
    );

    for game in [&mut goes_on, &mut comes_back] {
        goes_on_for(game, 20);

        let door = stands(game, "door");
        let lamp = stands(game, "lamp");
        let leans = lamp.turned().y_axis.y.acos().to_degrees();

        assert!(door.bearing.abs() < 0.2, "{door:?}");
        assert!((leans - 60.0).abs() < 0.2, "{leans}");
    }

    let [one, other] = [&goes_on, &comes_back].map(|game| {
        (
            game.world.get::<Hinge>(named(game, "jamb")).cloned(),
            game.world.get::<Socket>(named(game, "hook")).cloned(),
        )
    });

    assert!(one.0.is_some() && one.1.is_some());
    assert_eq!(one, other);
}
