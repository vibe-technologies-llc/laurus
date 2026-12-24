use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_physics::{Blow, Laid, Limbs, Limp};
use laurus_platform::{Key as Pressed, Press};
use laurus_scene::{Id, Model, Scene, Written};

use super::{
    middle::FOUL,
    played::{Played, at, entity, floor, id, place, presses, someone},
    seeds::over_seeds,
};
use crate::{
    game::Game,
    motion::Rigs,
    ragdolls::{
        Ragdoll,
        tests::{figure, struck_at},
    },
};

const FIGURE: &str = "figure.glb";

fn body_of(parent: Option<&str>, stands: [f64; 3]) -> Written {
    Written {
        parent: parent.map(id),
        ..Written::default()
    }
    .with(&at(stands))
    .with(&Model {
        file: FIGURE.to_owned(),
        ..Model::default()
    })
    .with(&Ragdoll::default())
}

fn game_of(entities: impl IntoIterator<Item = (Id, Written)>) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Rigs>()
        .keep(FIGURE, &mut figure());
    game.begin(&Scene {
        entities: entities.into_iter().collect(),
        ..Scene::default()
    })
    .expect("a scene");
    game
}

fn two_with_bodies() -> Played {
    let entities = || {
        [floor()]
            .into_iter()
            .chain(someone(1, [0.0; 3]))
            .chain(someone(2, [3.0, 0.0, 0.0]))
            .chain([
                (id("guard"), body_of(None, [0.0, 0.0, -5.0])),
                (id("body-2"), body_of(Some("someone-2"), [0.0; 3])),
            ])
    };
    let mut played = Played::by(game_of(entities()), game_of(entities()), FOUL);

    played.is_seated();
    played
}

fn is_struck(game: &mut Game, name: &str) {
    let figure = entity(game, name).expect("a figure");

    struck_at(
        game,
        figure,
        Blow {
            at: DVec3::new(0.0, 1.4, 0.0),
            impulse: DVec3::new(30.0, 0.0, -160.0),
        },
    );
}

fn lies(game: &Game, name: &str) -> Option<Vec<Laid>> {
    let limbs = game.world.get::<Limbs>(entity(game, name)?)?;

    limbs.has_stepped().then(|| limbs.is.clone())
}

fn is_limp(game: &Game, entity: Entity) -> bool {
    game.world.get::<Limp>(entity).is_some()
}

fn furthest_apart(one: &[Laid], other: &[Laid]) -> f64 {
    one.iter()
        .zip(other)
        .map(|(one, other)| one.at.distance(other.at))
        .fold(0.0, f64::max)
}

#[test]
fn a_figure_struck_on_the_host_falls_evenly_and_lies_the_same_for_who_joined() {
    over_seeds(4, falls_evenly_and_lies_the_same);
}

fn falls_evenly_and_lies_the_same() {
    let mut played = two_with_bodies();

    is_struck(&mut played.host, "guard");

    assert!(played.until(|played| lies(&played.guest, "guard").is_some()));

    played.frames(15);

    let mut was = lies(&played.guest, "guard").expect("it lies");
    let mut furthest = 0.0_f64;

    for _ in 0..400 {
        played.frame();

        let is = lies(&played.guest, "guard").expect("it lies");

        furthest = furthest.max(furthest_apart(&was, &is));
        was = is;
    }

    let there = lies(&played.host, "guard").expect("it lies");

    assert!(there[0].at.distance(DVec3::new(0.0, 0.9, -5.0)) > 0.5);
    assert!(furthest < 0.3, "{furthest}");
    assert!(furthest_apart(&was, &there) < 5e-3);
}

#[test]
fn who_joined_lies_limp_where_the_host_has_them_and_rises_by_their_own_leap() {
    let mut played = two_with_bodies();

    let [here, there] =
        [&played.guest, &played.host].map(|game| entity(game, "someone-2").expect("someone"));

    is_struck(&mut played.host, "body-2");

    assert!(played.until(|played| is_limp(&played.guest, here)));

    played.frames(300);

    assert!(is_limp(&played.guest, here) && is_limp(&played.host, there));

    presses(&mut played.guest, Pressed::Space, Press::Pressed);
    played.frame();
    presses(&mut played.guest, Pressed::Space, Press::Released);

    assert!(played.until(|played| !is_limp(&played.host, there) && !is_limp(&played.guest, here)));

    let from = place(&played.guest, "someone-2");

    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
    played.frames(3);

    assert!(place(&played.guest, "someone-2") != from);

    presses(&mut played.guest, Pressed::KeyW, Press::Released);
    played.frames(120);

    let [here, there] = [&played.guest, &played.host].map(|game| place(game, "someone-2"));

    assert!((here - there).length() < 2e-3, "{here} {there}");
}
