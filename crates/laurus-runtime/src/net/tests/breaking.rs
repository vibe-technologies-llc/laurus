use std::collections::BTreeMap;

use bevy_ecs::{hierarchy::ChildOf, query::With};
use glam::DVec3;
use laurus_physics::{Blow, Body, Breaks, Shard, Solid};
use laurus_scene::{Decal, Flat, Id, Model, Part, Place, Scene, Standing, Written};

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

const BESIDE_WHO_WALKS_THERE: f64 = -20.0;

fn wall(x: f64) -> (Id, Written) {
    (
        id("wall"),
        Written::default()
            .with(&at([x, 1.2, -5.0]))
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

fn stands_at(is_flat: bool) -> f64 {
    if is_flat { BESIDE_WHO_WALKS_THERE } else { 0.0 }
}

fn game(is_flat: bool) -> Game {
    let entities = [floor(), wall(stands_at(is_flat))]
        .into_iter()
        .chain(someone(1, [0.0; 3]))
        .chain(someone(2, [3.0, 0.0, 0.0]));

    let mut scene = Scene {
        entities: entities.collect(),
        ..Scene::default()
    };

    if is_flat {
        scene
            .whole
            .insert(Flat::NAME.to_owned(), Flat::default().written());
    }

    begun(&scene)
}

fn is_broken(game: &Game) -> bool {
    let wall = entity(game, "wall").expect("a wall");

    game.world.get::<Breaks>(wall).expect("it breaks").is_broken
}

#[test]
fn a_wall_struck_on_the_host_breaks_for_who_joined_into_the_pieces_the_host_has() {
    breaks_alike_on_both(false, DVec3::Z * -500.0);
}

#[test]
fn a_wall_of_a_flat_scene_breaks_for_who_joined_into_the_pieces_the_host_has() {
    breaks_alike_on_both(true, DVec3::X * 500.0);
}

fn leaves_a_mark_on_the_wall(game: &mut Game, number: u32, at: [f64; 3]) {
    let wall = entity(game, "wall").expect("a wall");
    let place = Place {
        at,
        ..Place::default()
    };
    let decal = Decal {
        laid: number,
        ..Decal::default()
    };

    let id = id(&format!("mark-{number}"));

    game.world
        .spawn((id, decal, place, Standing::default(), ChildOf(wall)));
}

fn marks_hang_from(game: &mut Game) -> BTreeMap<Id, Id> {
    let mut marks = game.world.query_filtered::<(&Id, &ChildOf), With<Decal>>();

    marks
        .iter(&game.world)
        .map(|(mark, above)| {
            let above = game.world.get::<Id>(above.parent());

            (mark.clone(), above.expect("it is named").clone())
        })
        .collect()
}

#[test]
fn a_mark_on_a_wall_that_breaks_hangs_from_the_same_piece_for_who_joined() {
    let mut played = Played::by(game(false), game(false), Weather::FOUL);

    played.is_seated();

    for (number, across) in [(1, -1.6), (2, -0.6), (3, 0.0), (4, 0.7), (5, 1.7)] {
        leaves_a_mark_on_the_wall(&mut played.host, number, [across, 0.6, 0.12]);
    }

    played.frames(60);

    let whole = marks_hang_from(&mut played.guest);

    assert_eq!(whole.len(), 5);
    assert!(whole.values().all(|above| *above == id("wall")));

    let blow = Blow {
        at: DVec3::new(0.0, 1.8, -4.88),
        impulse: DVec3::Z * -500.0,
    };
    let there = entity(&played.host, "wall").expect("a wall");

    is_struck(&mut played.host.world, there, blow);

    assert!(played.until(|played| is_broken(&played.guest)));

    played.frames(120);

    let [here, there] = [&mut played.guest, &mut played.host].map(marks_hang_from);

    assert_eq!(here, there);
    assert_eq!(there.len(), 5);
    assert!(there.values().all(|above| *above != id("wall")));

    played.frames(600);

    for mark in there.keys() {
        let [here, there] = [&played.guest, &played.host].map(|game| shown(game, mark.as_str()));

        assert!(here.distance(there) < 5e-3, "{mark} {here} {there}");
    }
}

fn breaks_alike_on_both(is_flat: bool, impulse: DVec3) {
    let mut played = Played::by(game(is_flat), game(is_flat), Weather::FOUL);

    played.is_seated();

    let blow = Blow {
        at: DVec3::new(stands_at(is_flat), 1.8, -4.88),
        impulse,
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
    assert!(
        there
            .iter()
            .all(|(_, shard)| shard.through.is_some() == is_flat)
    );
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
