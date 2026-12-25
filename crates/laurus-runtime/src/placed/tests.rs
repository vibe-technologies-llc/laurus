use std::collections::BTreeSet;

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    hierarchy::ChildOf,
    system::SystemState,
    world::World as Entities,
};
use laurus_physics::Body;
use laurus_render::Stillness;
use laurus_scene::{Sprite, Static};

use super::{Hanging, InThePlane, Placed};
use crate::motion::Posture;

#[test]
fn what_says_it_is_static_stands_still_unless_it_is_posed_or_hangs_from_a_body() {
    let mut entities = Entities::new();

    let pillar = entities.spawn(Static::default()).id();
    let crate_on_a_cart = entities.spawn(Body::default()).id();
    let plank = entities
        .spawn((Static::default(), ChildOf(crate_on_a_cart)))
        .id();
    let nail = entities.spawn((Static::default(), ChildOf(plank))).id();
    let lamp = entities.spawn_empty().id();
    let posture = Posture::default();
    let still = Static::default();

    let mut hanging = SystemState::<Hanging<'static, 'static>>::new(&mut entities);

    let hanging = hanging
        .get(&entities)
        .expect("a query that only reads a world");
    let mut placed = Placed::default();

    assert_eq!(
        placed.stillness_of(pillar, (None, Some(&still)), &hanging),
        Stillness::Still
    );
    assert_eq!(
        placed.stillness_of(pillar, (Some(&posture), Some(&still)), &hanging),
        Stillness::Moves
    );
    assert_eq!(
        placed.stillness_of(nail, (None, Some(&still)), &hanging),
        Stillness::Moves
    );
    assert_eq!(
        placed.stillness_of(lamp, (None, None), &hanging),
        Stillness::Stands
    );
    assert_eq!(
        placed.stillness_of(crate_on_a_cart, (None, None), &hanging),
        Stillness::Moves
    );
    assert!(placed.told_it_moves.contains(&nail) && placed.told_it_moves.contains(&pillar));
    assert!(!placed.told_it_moves.contains(&lamp));
}

#[test]
fn what_stands_otherwise_among_tiles_is_told_once_whether_it_came_moved_or_went() {
    let mut entities = Entities::new();
    let mut in_the_plane = InThePlane::<Sprite>::default();

    let [walker, tree, stranger] = [0, 1, 2].map(|_| entities.spawn_empty().id());

    for entity in [walker, tree] {
        in_the_plane.slots.insert(entity, Vec::new());
    }

    let told = |in_the_plane: &mut InThePlane<Sprite>, among: &[(Entity, f64)]| {
        in_the_plane
            .takes_what_stands_otherwise_among(&among.iter().copied().collect::<EntityHashMap<_>>())
            .into_iter()
            .collect::<BTreeSet<_>>()
    };

    let begun = told(
        &mut in_the_plane,
        &[(walker, 0.1), (tree, 0.2), (stranger, 0.3)],
    );
    let still = told(&mut in_the_plane, &[(walker, 0.1), (tree, 0.2)]);
    let walked = told(&mut in_the_plane, &[(walker, 0.3), (tree, 0.2)]);
    let left = told(&mut in_the_plane, &[(tree, 0.2)]);

    assert_eq!(begun, BTreeSet::from([walker, tree]));
    assert_eq!(still, BTreeSet::new());
    assert_eq!(walked, BTreeSet::from([walker]));
    assert_eq!(left, BTreeSet::from([walker]));
}
