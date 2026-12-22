use glam::DVec3;
use laurus_physics::{Blow, Body, Breaks, Shard, Solid};
use laurus_scene::{Id, Model, Scene, Written};

use super::{
    middle::Weather,
    played::{Played, at, entity, floor, id, shown, someone},
};
use crate::{
    breaking::{
        is_struck,
        tests::{begun, shards_of},
    },
    game::Game,
};

fn wall() -> (Id, Written) {
    (
        id("wall"),
        Written::default()
            .with(&at([0.0, 1.2, -5.0]))
            .with(&Model {
                file: "models/wall.glb".to_owned(),
                ..Model::default()
            })
            .with(&Solid {
                size: [4.0, 2.4, 0.24],
                ..Solid::default()
            })
            .with(&Breaks {
                holds_below: 0.4,
                goes_after: 14.0,
                ..Breaks::default()
            }),
    )
}

fn game() -> Game {
    let entities = [floor(), wall()]
        .into_iter()
        .chain(someone(1, [0.0; 3]))
        .chain(someone(2, [3.0, 0.0, 0.0]));

    begun(&Scene {
        entities: entities.collect(),
        ..Scene::default()
    })
}

fn is_broken(game: &Game) -> bool {
    let wall = entity(game, "wall").expect("a wall");

    game.world.get::<Breaks>(wall).expect("it breaks").is_broken
}

#[test]
fn a_wall_struck_on_the_host_breaks_for_who_joined_into_the_pieces_the_host_has() {
    let mut played = Played::by(game(), game(), Weather::FOUL);

    played.is_seated();

    let blow = Blow {
        at: DVec3::new(0.0, 1.8, -4.88),
        impulse: DVec3::Z * -500.0,
    };
    let [here, there] =
        [&played.guest, &played.host].map(|game| entity(game, "wall").expect("a wall"));

    is_struck(&mut played.guest.world, here, blow);
    played.frames(60);

    assert!(!is_broken(&played.guest) && !is_broken(&played.host));

    is_struck(&mut played.host.world, there, blow);

    assert!(played.until(|played| is_broken(&played.guest)));

    played.frames(720);

    let named = |game: &mut Game| -> Vec<(Id, Shard)> {
        let shards = shards_of(game, "wall");

        shards
            .into_iter()
            .map(|(entity, shard)| {
                let id = game.world.get::<Id>(entity).expect("it is named");

                (id.clone(), shard)
            })
            .collect()
    };
    let [here, there] = [&mut played.guest, &mut played.host].map(named);
    let loose: Vec<&Id> = there
        .iter()
        .filter(|(_, shard)| shard.loose_since.is_some())
        .map(|(id, _)| id)
        .collect();

    assert_eq!(here, there);
    assert!(there.len() > 10 && loose.len() > 2, "{}", loose.len());

    for id in &loose {
        let [here, there] = [&played.guest, &played.host].map(|game| shown(game, id.as_str()));

        assert!(here.distance(there) < 5e-3, "{here} {there}");
    }

    played.frames(400);

    let is_loose = |game: &mut Game| {
        game.world
            .query::<(&Shard, &Body)>()
            .iter(&game.world)
            .count()
    };

    assert_eq!(is_loose(&mut played.guest), 0);
}
