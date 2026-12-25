use bevy_ecs::component::Component;
use laurus_physics::{Body, Embodied, Solid};
use laurus_platform::{Key as Pressed, Press};
use laurus_scene::{Hidden, Id, Lamp, Resting, Written, is_out_of_play};

use super::{
    middle::FAIR,
    played::{Played, at, begun, entity, floor, id, place, presses, someone},
};
use crate::{game::Game, hidden::is_in_sight};

fn a_yard() -> Vec<(Id, Written)> {
    let on_the_shelf = Written {
        parent: Some(id("shelf")),
        ..Written::default()
    };

    [
        floor(),
        (id("shelf"), Written::default().with(&at([0.0, 5.0, -8.0]))),
        (
            id("crate"),
            on_the_shelf
                .with(&at([0.0; 3]))
                .with(&Solid::default())
                .with(&Body::default()),
        ),
        (
            id("lamp"),
            Written::default()
                .with(&at([1.0, 2.0, 0.0]))
                .with(&Lamp::default()),
        ),
    ]
    .into_iter()
    .chain(someone(1, [-3.0, 0.0, 0.0]))
    .chain(someone(2, [3.0, 0.0, 0.0]))
    .collect()
}

fn put(game: &mut Game, on: &str, part: impl Component) {
    let entity = entity(game, on).expect("known");

    game.world.entity_mut(entity).insert(part);
}

fn rests(game: &Game, of: &str) -> bool {
    let entity = entity(game, of).expect("known");

    is_out_of_play(&game.world, entity)
}

fn is_seen(game: &Game, of: &str) -> bool {
    is_in_sight(&game.world, entity(game, of).expect("known"))
}

#[test]
fn who_joins_finds_at_rest_and_hidden_what_the_host_has_so_and_sees_it_wake() {
    let mut host = begun(a_yard(), "");

    put(&mut host, "shelf", Resting::default());
    put(&mut host, "lamp", Hidden::default());

    for _ in 0..30 {
        host.advance(super::A_FRAME);
    }

    let mut played = Played::by(host, begun(a_yard(), ""), FAIR);

    played.is_seated();

    let seen = [&played.host, &played.guest].map(|game| {
        let is_held =
            entity(game, "crate").is_some_and(|it| game.world.get::<Embodied>(it).is_some());

        (
            rests(game, "crate"),
            is_held,
            is_seen(game, "crate"),
            is_seen(game, "lamp"),
        )
    });
    let lay_at = place(&played.guest, "crate");

    put(&mut played.host, "shelf", Resting { rests: false });
    put(&mut played.host, "lamp", Hidden { is_hidden: false });

    let is_told =
        played.until(|played| !rests(&played.guest, "crate") && is_seen(&played.guest, "lamp"));

    played.milliseconds(3000);

    let fell_to = [&played.host, &played.guest].map(|game| place(game, "crate").y);

    put(&mut played.host, "shelf", Resting::default());

    let rests_again = played.until(|played| rests(&played.guest, "crate"));

    assert_eq!(seen, [(true, false, false, false); 2]);
    assert_eq!(lay_at.y, 0.0);
    assert!(is_told);
    assert!(fell_to[0] < -4.0, "{fell_to:?}");
    assert!((fell_to[0] - fell_to[1]).abs() < 0.02, "{fell_to:?}");
    assert!(rests_again);
}

#[test]
fn who_joined_goes_nowhere_while_the_host_has_them_at_rest_and_walks_on_once_woken() {
    let mut played = Played::by(begun(a_yard(), ""), begun(a_yard(), ""), FAIR);

    played.is_seated();
    put(&mut played.host, "someone-2", Resting::default());

    let is_told = played.until(|played| rests(&played.guest, "someone-2"));
    let rested_at = place(&played.guest, "someone-2");

    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
    played.milliseconds(1000);

    let still_at = [&played.host, &played.guest].map(|game| place(game, "someone-2"));

    put(&mut played.host, "someone-2", Resting { rests: false });
    played.milliseconds(500);
    presses(&mut played.guest, Pressed::KeyW, Press::Released);
    played.frames(2);
    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
    played.milliseconds(1500);
    presses(&mut played.guest, Pressed::KeyW, Press::Released);
    played.milliseconds(1000);

    let went_to = [&played.host, &played.guest].map(|game| place(game, "someone-2"));

    assert!(is_told);
    assert_eq!(still_at, [rested_at; 2]);
    assert!(went_to[0].z < rested_at.z - 0.5, "{went_to:?}");
    assert!(went_to[0].distance(went_to[1]) < 0.01, "{went_to:?}");
}
