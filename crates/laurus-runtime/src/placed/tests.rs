use bevy_ecs::{hierarchy::ChildOf, system::SystemState, world::World as Entities};
use laurus_physics::Body;
use laurus_render::Stillness;
use laurus_scene::Static;

use super::{Hanging, Placed};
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
