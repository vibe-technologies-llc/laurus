use std::collections::BTreeMap;

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};

use super::{BeforeAndAfter, Led, Unled, led};
use crate::{
    Id, Known, Lamp, Place, Registry, Scene, Sky, Standing, Tilemap, Whole, Written, whole_is_led,
};

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn at(x: f64) -> Place {
    Place {
        at: [x, 0.0, 0.0],
        ..Place::default()
    }
}

fn hung(from: &str, x: f64) -> Written {
    Written {
        parent: Some(id(from)),
        ..Written::default().with(&at(x))
    }
}

fn scene(entities: &[(&str, Written)]) -> Scene {
    Scene {
        entities: entities
            .iter()
            .map(|(name, written)| (id(name), written.clone()))
            .collect(),
        ..Scene::default()
    }
}

fn played(scene: &Scene) -> World {
    let mut world = World::new();

    world.init_resource::<Known>();
    scene
        .spawned(&mut world, &Registry::default())
        .expect("a world");
    world
}

fn entity(world: &World, of: &str) -> Entity {
    world
        .resource::<Known>()
        .entity(&id(of))
        .expect("it is there")
}

fn is_led(world: &mut World, before: &Scene, after: &Scene) -> Led {
    let ids = before.entities.keys().chain(after.entities.keys());
    let changes: BTreeMap<Id, BeforeAndAfter> = ids
        .map(|id| {
            let sides = [before, after].map(|scene| scene.entities.get(id).cloned());

            (id.clone(), sides)
        })
        .collect();

    led(world, &Registry::default(), &changes, after).expect("it is led")
}

fn x(world: &World, of: &str) -> f64 {
    world
        .get::<Place>(entity(world, of))
        .expect("a place")
        .at
        .into_iter()
        .next()
        .expect("three numbers")
}

#[test]
fn a_field_that_is_changed_goes_to_the_world_and_the_others_stay_as_it_has_them() {
    let lamp = |x, lumens, kelvin| {
        Written::default().with(&at(x)).with(&Lamp {
            lumens,
            kelvin,
            ..Lamp::default()
        })
    };
    let before = scene(&[
        ("lamp", lamp(1.0, 100.0, 3000.0)),
        ("post", lamp(0.0, 1.0, 3000.0)),
    ]);
    let after = scene(&[
        ("lamp", lamp(1.0, 500.0, 3000.0)),
        ("post", lamp(0.0, 1.0, 3000.0)),
    ]);

    let mut world = played(&before);

    let lamp = entity(&world, "lamp");

    world.entity_mut(lamp).insert(at(7.0));
    world.get_mut::<Lamp>(lamp).expect("a lamp").kelvin = 9000.0;

    let led = is_led(&mut world, &before, &after);
    let now = world.get::<Lamp>(lamp).expect("a lamp");

    assert_eq!((now.lumens, now.kelvin), (500.0, 9000.0));
    assert_eq!(x(&world, "lamp"), 7.0);
    assert!(led.placed.is_empty() && led.unled.is_empty());
}

#[test]
fn what_hangs_from_the_nameless_goes_on_hanging_there_when_something_else_of_it_changes() {
    let before = scene(&[("lamp", Written::default().with(&at(1.0)))]);
    let named = Written {
        name: Some("A lamp".to_owned()),
        ..Written::default().with(&at(1.0))
    };

    let mut world = played(&before);

    let lamp = entity(&world, "lamp");
    let hand = world.spawn(at(3.0)).id();

    world.entity_mut(lamp).insert(ChildOf(hand));

    let led = is_led(&mut world, &before, &scene(&[("lamp", named)]));

    assert_eq!(world.get::<ChildOf>(lamp).map(ChildOf::parent), Some(hand));
    assert!(led.unled.is_empty());

    let moved = scene(&[("lamp", Written::default().with(&at(9.0)))]);
    let led = is_led(&mut world, &before, &moved);

    assert_eq!(led.unled, [Unled::HangsElsewhere { id: id("lamp") }]);
    assert_eq!(x(&world, "lamp"), 1.0);
}

#[test]
fn what_is_deleted_goes_with_what_the_game_hung_from_it_but_for_what_the_scene_still_has() {
    let before = scene(&[
        ("post", Written::default().with(&at(10.0))),
        ("lamp", hung("post", 1.0)),
        ("crate", Written::default().with(&at(2.0))),
    ]);
    let after = scene(&[("crate", Written::default().with(&at(2.0)))]);

    let mut world = played(&before);

    let lamp = entity(&world, "lamp");
    let spark = world.spawn((at(0.5), ChildOf(lamp))).id();
    let held = entity(&world, "crate");

    world.entity_mut(held).insert((at(2.0), ChildOf(lamp)));
    is_led(&mut world, &before, &after);

    assert!(world.get_entity(lamp).is_err() && world.get_entity(spark).is_err());
    assert!(world.get::<ChildOf>(held).is_none());
    assert_eq!(x(&world, "crate"), 13.0);
}

#[test]
fn what_the_game_took_away_stays_gone_and_what_is_made_or_comes_back_is_spawned() {
    let before = scene(&[("lamp", Written::default().with(&at(1.0)))]);
    let changed = scene(&[
        ("lamp", Written::default().with(&at(4.0))),
        ("bulb", hung("lamp", 1.0)),
        ("wall", Written::default().with(&at(5.0))),
    ]);

    let mut world = played(&before);

    let lamp = entity(&world, "lamp");

    world.despawn(lamp);

    let led = is_led(&mut world, &before, &changed);
    let is_there = |world: &World, of| world.resource::<Known>().entity(&id(of)).is_some();

    assert!(!is_there(&world, "lamp") && !is_there(&world, "bulb"));
    assert_eq!(x(&world, "wall"), 5.0);
    assert_eq!(led.unled, [Unled::LacksWhatItHangsFrom { id: id("bulb") }]);

    is_led(&mut world, &Scene::default(), &changed);

    assert_eq!((x(&world, "lamp"), x(&world, "bulb")), (4.0, 1.0));
}

#[test]
fn what_is_hung_elsewhere_follows_and_never_comes_to_hang_from_itself() {
    let loose = || Written::default().with(&at(1.0));
    let before = scene(&[
        ("a", loose()),
        ("b", hung("a", 1.0)),
        ("c", loose()),
        ("d", loose()),
    ]);
    let turned_round = scene(&[
        ("a", hung("b", 1.0)),
        ("b", loose()),
        ("c", hung("d", 1.0)),
        ("d", loose()),
    ]);

    let mut world = played(&before);

    let [a, b, c, d] = ["a", "b", "c", "d"].map(|of| entity(&world, of));

    world.entity_mut(d).insert(ChildOf(c));

    let led = is_led(&mut world, &before, &turned_round);

    assert_eq!(world.get::<ChildOf>(a).map(ChildOf::parent), Some(b));
    assert!(world.get::<ChildOf>(b).is_none() && world.get::<ChildOf>(c).is_none());
    assert_eq!(world.get::<ChildOf>(d).map(ChildOf::parent), Some(c));
    assert_eq!(led.unled, [Unled::WouldHangFromItself { id: id("c") }]);
}

#[test]
fn a_part_comes_and_goes_and_a_grid_is_laid_whole_beside_the_fields_that_stay() {
    let tilemap = |tiles: &str, metres| {
        Written::default().with(&at(0.0)).with(&Tilemap {
            tiles: tiles.into(),
            metres,
            ..Tilemap::default()
        })
    };
    let before = scene(&[
        ("ground", tilemap("1 2", 1.0)),
        ("lamp", Written::default()),
    ]);
    let after = scene(&[
        ("ground", tilemap("3 4", 1.0)),
        ("lamp", Written::default().with(&Lamp::default())),
    ]);

    let mut world = played(&before);

    let [ground, lamp] = ["ground", "lamp"].map(|of| entity(&world, of));

    world.get_mut::<Tilemap>(ground).expect("it").metres = 2.0;
    is_led(&mut world, &before, &after);

    let expected: Tilemap = tilemap("3 4", 2.0).part().expect("a tilemap");

    assert_eq!(world.get::<Tilemap>(ground), Some(&expected));
    assert!(world.get::<Lamp>(lamp).is_some());

    is_led(&mut world, &after, &before);

    assert!(world.get::<Lamp>(lamp).is_none());
}

#[test]
fn the_whole_of_a_scene_is_led_by_the_field_as_well() {
    let registry = Registry::default();
    let sky = |lux, haze| {
        Written::default().with(&Sky {
            lux,
            haze,
            ..Sky::default()
        })
    };
    let mut world = World::new();

    let whole = world
        .spawn((
            Whole,
            Standing::default(),
            Sky {
                lux: 5.0,
                haze: 9.0,
                ..Sky::default()
            },
        ))
        .id();

    whole_is_led(
        &mut world.entity_mut(whole),
        &registry,
        &sky(100.0, 3.0),
        &sky(200.0, 3.0),
    )
    .expect("it is led");

    let now = world.get::<Sky>(whole).expect("a sky");

    assert_eq!((now.lux, now.haze), (200.0, 9.0));
}

#[test]
fn what_is_hung_elsewhere_where_it_stands_stays_where_the_world_has_it() {
    let before = scene(&[
        ("post", Written::default().with(&at(10.0))),
        ("lamp", Written::default().with(&at(12.0))),
    ]);
    let after = scene(&[
        ("post", Written::default().with(&at(10.0))),
        ("lamp", hung("post", 2.0)),
    ]);

    let mut world = played(&before);

    let [post, lamp] = ["post", "lamp"].map(|of| entity(&world, of));

    world.entity_mut(lamp).insert(at(30.0));
    world.entity_mut(post).insert(at(11.0));

    let led = is_led(&mut world, &before, &after);

    assert_eq!(x(&world, "lamp"), 19.0);
    assert!(led.placed.is_empty());

    is_led(&mut world, &after, &before);

    assert_eq!(x(&world, "lamp"), 30.0);

    let mut still = played(&before);

    is_led(&mut still, &before, &after);

    assert_eq!(x(&still, "lamp"), 2.0);
}
