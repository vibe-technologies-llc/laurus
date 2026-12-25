use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_physics::{Past, Physics};

use crate::yard::{Yard, at, slab};

fn block(yard: &mut Yard, at_x: f64, size: [f64; 3]) -> Entity {
    yard.put((at([at_x, 1.0, 0.0]), slab(size)))
}

fn entities(yard: &Yard, past: Past<'_>) -> Vec<Entity> {
    yard.world
        .resource::<Physics>()
        .ray_all(DVec3::new(0.0, 1.0, 0.0), Vec3::X, 100.0, past)
        .into_iter()
        .map(|met| met.entity)
        .collect()
}

#[test]
fn a_ray_that_goes_on_gives_every_entity_once_and_nearest_first() {
    let mut yard = Yard::empty();

    let far = block(&mut yard, 9.0, [1.0; 3]);
    let near = block(&mut yard, 3.0, [1.0; 3]);
    let middle = block(&mut yard, 6.0, [1.0; 3]);

    yard.put_in(middle, (at([1.0, 0.0, 0.0]), slab([0.5; 3])));
    yard.steps(1);

    let all = entities(&yard, Past::default());

    assert_eq!(all.len(), 4, "{all:?}");
    assert_eq!(all[0], near);
    assert_eq!(all[1], middle);
    assert_eq!(all[3], far);
}

#[test]
fn an_entity_of_two_solids_is_met_once_where_it_is_met_first() {
    let mut yard = Yard::empty();

    let whole = yard.put((at([0.0; 3]), laurus_physics::Body::default()));

    yard.put_in(whole, (at([3.0, 1.0, 0.0]), slab([1.0; 3])));
    yard.put_in(whole, (at([6.0, 1.0, 0.0]), slab([1.0; 3])));
    yard.steps(1);

    let met = yard.world.resource::<Physics>().ray_all(
        DVec3::new(0.0, 1.0, 0.0),
        Vec3::X,
        100.0,
        Past::default(),
    );

    assert!(!met.is_empty());

    let mut seen: Vec<Entity> = met.iter().map(|met| met.entity).collect();

    seen.sort();
    seen.dedup();

    assert_eq!(seen.len(), met.len(), "{met:?}");
}

#[test]
fn a_listed_entity_is_passed_over() {
    let mut yard = Yard::empty();

    let near = block(&mut yard, 3.0, [1.0; 3]);
    let middle = block(&mut yard, 6.0, [1.0; 3]);
    let far = block(&mut yard, 9.0, [1.0; 3]);

    yard.steps(1);

    let past = Past {
        others: &[near, middle],
        ..Past::default()
    };
    let met = yard
        .world
        .resource::<Physics>()
        .ray(DVec3::new(0.0, 1.0, 0.0), Vec3::X, 100.0, past);

    assert_eq!(met.map(|met| met.entity), Some(far));
    assert_eq!(entities(&yard, past), [far]);
}

#[test]
fn a_box_goes_through_a_gap_or_not_as_its_turn_says() {
    let mut yard = Yard::empty();

    for z in [-1.5, 1.5] {
        yard.put((at([5.0, 1.0, z]), slab([0.5, 2.0, 2.0])));
    }

    yard.steps(1);

    let swept = |bearing: f64| {
        yard.world.resource::<Physics>().sweep_box(
            DVec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.4, 0.4, 2.0),
            bearing,
            Vec3::X,
            20.0,
            Past::default(),
        )
    };

    assert!(swept(0.0).is_some());
    assert_eq!(swept(90.0), None);
}

#[test]
fn a_capsule_stands_in_the_way_where_a_ball_of_its_width_would_pass() {
    let mut yard = Yard::empty();

    let beam = yard.put((at([5.0, 2.0, 0.0]), slab([0.5, 0.4, 4.0])));

    yard.steps(1);

    let physics = yard.world.resource::<Physics>();
    let from = DVec3::new(0.0, 1.0, 0.0);

    let ball = physics.sweep(from, Vec3::X, 20.0, 0.5, Past::default());
    let capsule = physics.sweep_capsule(from, [2.0, 0.5], Vec3::X, 20.0, Past::default());

    assert_eq!(ball, None);
    assert_eq!(capsule.map(|met| met.entity), Some(beam));
}
