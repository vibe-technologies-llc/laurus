use std::collections::BTreeMap;

use bevy_ecs::{hierarchy::ChildOf, query::With};
use glam::DVec3;
use laurus_physics::{Blow, Body, Breaks, Fluid, LaidForm, Shard, Solid};
use laurus_scene::{
    Decal, Flat, FlatShape, Id, Lamp, Model, Part, Place, Scene, Sprite, Standing, Water, Written,
};

use super::{
    middle::FOUL,
    played::{Played, at, entity, floor, id, shown, someone},
};
use crate::{
    breaking::{
        is_struck,
        tests::{begun, begun_numbered_after, flat::cards::knows_its_pictures, shards_of},
    },
    game::Game,
};

const BESIDE_WHO_WALKS_THERE: f64 = -20.0;
const FRAMES_THE_HOST_IS_AHEAD_AT_MOST: usize = 20;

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

fn cards() -> [(Id, Written); 2] {
    let card = |x: f64| {
        Written::default()
            .with(&at([x, 1.0, 0.0]))
            .with(&Solid {
                size: [2.0, 2.0, 0.1],
                ..Solid::default()
            })
            .with(&Breaks {
                holds_below: 0.4,
                goes_after: 0.0,
                ..Breaks::default()
            })
    };

    [
        (
            id("shape"),
            card(-20.0).with(&FlatShape {
                wide: 2.0,
                high: 2.0,
                round: 0.3,
                ..FlatShape::default()
            }),
        ),
        (
            id("sprite"),
            card(-30.0).with(&Sprite {
                picture: "sign.png".to_owned(),
                high: Some(2.0),
                ..Sprite::default()
            }),
        ),
    ]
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

fn a_scene_of_cards() -> Game {
    let mut scene = Scene {
        entities: [floor()]
            .into_iter()
            .chain(cards())
            .chain(someone(1, [0.0; 3]))
            .chain(someone(2, [3.0, 0.0, 0.0]))
            .collect(),
        ..Scene::default()
    };

    scene
        .whole
        .insert(Flat::NAME.to_owned(), Flat::default().written());

    let mut game = begun(&scene);

    knows_its_pictures(&mut game, &scene, |shares| shares.x + shares.y < 1.6);
    game
}

#[test]
fn flat_things_struck_on_the_host_break_for_who_joined_into_the_pieces_the_host_has() {
    let mut played = Played::by(a_scene_of_cards(), a_scene_of_cards(), FOUL);

    played.is_seated();

    for (name, x) in [("shape", -20.0), ("sprite", -30.0)] {
        let whole = entity(&played.host, name).expect("a card");
        let blow = Blow {
            at: DVec3::new(x, 1.6, 0.0),
            impulse: DVec3::X * 200.0,
        };

        is_struck(&mut played.host.world, whole, blow);
    }

    played.frames(720);

    for name in ["shape", "sprite"] {
        let pieces = |game: &mut Game| -> Vec<(Id, Shard, bool, DVec3)> {
            shards_of(game, name)
                .into_iter()
                .map(|(entity, shard)| {
                    let id = game.world.get::<Id>(entity).expect("it is named").clone();
                    let is_formed = game
                        .world
                        .get::<LaidForm>(entity)
                        .is_some_and(|laid| laid.0.is_some());
                    let stands = shown(game, id.as_str());

                    (id, shard, is_formed, stands)
                })
                .collect()
        };
        let [here, there] = [&mut played.guest, &mut played.host].map(pieces);

        assert!(there.len() > 10, "{name}: {}", there.len());
        assert_eq!(here.len(), there.len());

        for (here, there) in here.iter().zip(&there) {
            assert_eq!((&here.0, &here.1), (&there.0, &there.1));
            assert!(here.2 && there.2, "{name}: {:?} is solid", here.0);
            assert!(here.3.distance(there.3) < 5e-3, "{} {}", here.3, there.3);
        }
    }
}

#[test]
fn a_wall_struck_on_the_host_breaks_for_who_joined_into_the_pieces_the_host_has() {
    breaks_alike_on_both(false, DVec3::Z * -500.0);
}

#[test]
fn a_wall_of_a_flat_scene_breaks_for_who_joined_into_the_pieces_the_host_has() {
    breaks_alike_on_both(true, DVec3::X * 500.0);
}

fn a_crate_overhead(breaks: Breaks, numbered_after: usize) -> Game {
    let crate_ = Written::default()
        .with(&at([-20.0, 6.0, 0.0]))
        .with(&Model {
            file: "models/crate.glb".to_owned(),
            ..Model::default()
        })
        .with(&Solid {
            density: 180.0,
            ..Solid::default()
        })
        .with(&Body::default())
        .with(&breaks);

    let entities = [floor(), (id("crate"), crate_)]
        .into_iter()
        .chain(someone(1, [0.0; 3]))
        .chain(someone(2, [3.0, 0.0, 0.0]));

    begun_numbered_after(
        numbered_after,
        &Scene {
            entities: entities.collect(),
            ..Scene::default()
        },
    )
}

fn pieces_as_shown(game: &mut Game) -> Vec<(Id, Shard, DVec3)> {
    shards_of(game, "crate")
        .into_iter()
        .map(|(entity, shard)| {
            let id = game.world.get::<Id>(entity).expect("it is named").clone();
            let stands = shown(game, id.as_str());

            (id, shard, stands)
        })
        .collect()
}

#[test]
fn pieces_that_broke_again_on_the_host_are_the_same_smaller_ones_for_who_joined() {
    let breaks = Breaks {
        struck_over: 250.0,
        pieces: 12,
        goes_after: 0.0,
        further: 2,
        further_into: 4,
        further_over: 15.0,
        ..Breaks::default()
    };

    for numbered_after in [0, 1, 5, 11] {
        let [host, guest] = [(), ()].map(|()| a_crate_overhead(breaks.clone(), numbered_after));

        let mut played = Played::by(host, guest, FOUL);

        played.is_seated();
        played.frames(720);

        let lately: Vec<_> = (0..FRAMES_THE_HOST_IS_AHEAD_AT_MOST)
            .map(|_| {
                played.frames(1);
                pieces_as_shown(&mut played.host)
            })
            .collect();
        let here = pieces_as_shown(&mut played.guest);
        let there = lately.last().expect("a frame");

        assert!(
            there
                .iter()
                .filter(|(_, shard, _)| shard.number >= 12)
                .count()
                > 3
        );
        assert_eq!(here.len(), there.len());

        for (piece, here) in here.iter().enumerate() {
            let there = &there[piece];
            let away = lately
                .iter()
                .map(|there| here.2.distance(there[piece].2))
                .fold(f64::INFINITY, f64::min);

            assert_eq!((&here.0, &here.1), (&there.0, &there.1));
            assert!(
                away < 5e-3,
                "{} {} numbered after {numbered_after}",
                here.2,
                there.2
            );
        }
    }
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
    let mut played = Played::by(game(false), game(false), FOUL);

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
    let mut played = Played::by(game(is_flat), game(is_flat), FOUL);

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

fn hung_from(parent: &str, place: [f64; 3]) -> Written {
    Written {
        parent: Some(id(parent)),
        ..Written::default()
    }
    .with(&at(place))
}

fn a_lit_tank_over_a_pond() -> Game {
    let tank = Written::default()
        .with(&at([-20.0, 1.0, 0.0]))
        .with(&Model {
            file: "models/crate.glb".to_owned(),
            ..Model::default()
        })
        .with(&Solid {
            density: 500.0,
            ..Solid::default()
        })
        .with(&Breaks {
            pieces: 12,
            goes_after: 0.0,
            what_hangs: "goes_out".to_owned(),
            ..Breaks::default()
        });
    let filled = |size: [f64; 3]| Solid {
        size,
        ..Solid::default()
    };

    let entities = [
        floor(),
        (id("tank"), tank),
        (
            id("lamp"),
            hung_from("tank", [0.3, 0.3, 0.55]).with(&Lamp::default()),
        ),
        (
            id("water"),
            hung_from("tank", [0.0, 0.4, 0.0]).with(&Water {
                wide: 0.9,
                long: 0.9,
                ..Water::default()
            }),
        ),
        (
            id("depth"),
            hung_from("water", [0.0, -0.4, 0.0])
                .with(&filled([0.9, 0.8, 0.9]))
                .with(&Fluid::default()),
        ),
        (
            id("pond"),
            Written::default()
                .with(&at([-20.0, 0.5, 0.0]))
                .with(&filled([12.0, 1.0, 12.0]))
                .with(&Fluid::default()),
        ),
    ]
    .into_iter()
    .chain(someone(1, [0.0; 3]))
    .chain(someone(2, [3.0, 0.0, 0.0]));

    begun(&Scene {
        entities: entities.collect(),
        ..Scene::default()
    })
}

#[test]
fn for_who_joined_a_lamp_goes_out_a_tank_drains_and_pieces_float_as_on_the_host() {
    let mut played = Played::by(a_lit_tank_over_a_pond(), a_lit_tank_over_a_pond(), FOUL);

    played.is_seated();

    let tank = entity(&played.host, "tank").expect("a tank");

    is_struck(
        &mut played.host.world,
        tank,
        Blow {
            at: DVec3::new(-20.0, 1.0, 0.4),
            impulse: DVec3::NEG_Z * 100.0,
        },
    );
    played.frames(720);

    for game in [&played.guest, &played.host] {
        let named = |name: &str| game.world.entity(entity(game, name).expect("it is there"));

        assert_eq!(named("lamp").get::<Lamp>().expect("a lamp").lumens, 0.0);
        assert!(!named("water").contains::<Water>());
        assert!(!named("depth").contains::<Fluid>());
        assert!(!named("depth").contains::<Solid>());
        assert!(named("pond").contains::<Fluid>());
    }

    let afloat = |game: &mut Game| -> Vec<DVec3> {
        shards_of(game, "tank")
            .into_iter()
            .map(|(piece, _)| game.world.get::<Id>(piece).expect("it is named").clone())
            .collect::<Vec<_>>()
            .into_iter()
            .map(|piece| shown(game, piece.as_str()))
            .collect()
    };
    let [here, there] = [&mut played.guest, &mut played.host].map(afloat);

    assert_eq!(there.len(), 12);
    assert_eq!(here.len(), there.len());

    for (here, there) in here.iter().zip(&there) {
        assert!((0.4..1.3).contains(&there.y), "{there}");
        assert!(here.distance(*there) < 0.02, "{here} {there}");
    }
}
