use bevy_ecs::{entity::Entity, hierarchy::ChildOf};
use glam::DVec3;
use laurus_physics::{Body, Deck, Embodied, Physics};
use laurus_scene::Place;

use crate::yard::{Yard, at, slab};

fn led() -> Body {
    Body {
        moves: "led".to_owned(),
        ..Body::default()
    }
}

fn deck_of(yard: &Yard, lift: Entity) -> Deck {
    let embodied = yard.world.get::<Embodied>(lift).expect("it is a body");

    yard.world
        .resource::<Physics>()
        .deck_of(embodied)
        .expect("it has a floor")
}

#[test]
fn the_deck_of_a_slab_is_its_top_as_wide_as_it_is_turned() {
    let mut yard = Yard::with_ground();

    let lift = yard.put((
        Place {
            bearing: 30.0,
            ..at([1.0, 2.0, 0.0])
        },
        slab([2.0, 0.2, 3.0]),
        led(),
    ));

    yard.steps(1);

    let deck = deck_of(&yard, lift);
    let [across, along] = deck.sides;

    assert!(
        deck.middle.distance(DVec3::new(1.0, 2.1, 0.0)) < 1e-6,
        "{deck:?}"
    );
    assert!((across.length() - 1.0).abs() < 1e-6, "{deck:?}");
    assert!((along.length() - 1.5).abs() < 1e-6, "{deck:?}");
    assert!(across.dot(along).abs() < 1e-6, "{deck:?}");
}

#[test]
fn the_deck_of_a_cabin_is_its_floor_and_neither_what_it_is_built_on_nor_its_roof() {
    let mut yard = Yard::with_ground();

    let lift = yard.put((at([0.0, 1.0, 0.0]), slab([2.0, 0.1, 2.0]), led()));

    for height in [0.6, 2.3] {
        yard.put((at([0.0, height, 0.0]), slab([2.0, 0.1, 2.0]), ChildOf(lift)));
    }

    yard.steps(1);
    yard.world.get_mut::<Place>(lift).expect("a place").at = [0.0, 1.05, 0.0];
    yard.steps(1);

    let deck = deck_of(&yard, lift);

    assert!((deck.middle.y - 1.7).abs() < 1e-6, "{deck:?}");
    assert!((deck.velocity.y - 3.0).abs() < 1e-6, "{deck:?}");
}
