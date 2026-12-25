use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_physics::{Body, Moving, Shove, shove};
use laurus_scene::{Flat, Place, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

fn kept(moving: &str, turning: &str) -> Body {
    Body {
        kilograms: Some(10.0),
        kept_from_moving: moving.to_owned(),
        kept_from_turning: turning.to_owned(),
        ..Body::default()
    }
}

fn thing(yard: &mut Yard, stands: [f64; 3], size: [f64; 3], body: Body) -> Entity {
    yard.put((at(stands), slab(size), body))
}

fn set_off(yard: &mut Yard, entity: Entity, velocity: Vec3, spin: Vec3) {
    let mut moving = yard.world.get_mut::<Moving>(entity).expect("moving");

    moving.velocity = velocity;
    moving.spin = spin;
}

fn stands(yard: &Yard, entity: Entity) -> Place {
    yard.place(entity).clone()
}

fn is_upright(place: &Place) -> bool {
    place.pitch.abs() < 1e-3 && place.roll.abs() < 1e-3
}

#[test]
fn a_post_kept_from_turning_slides_to_a_stop_and_never_leans() {
    let mut yard = Yard::with_ground();

    let post = thing(
        &mut yard,
        [0.0, 1.0, 0.0],
        [0.2, 2.0, 0.2],
        kept("none", "xyz"),
    );

    yard.steps(2);
    set_off(
        &mut yard,
        post,
        Vec3::new(4.0, 0.0, 0.0),
        Vec3::new(3.0, 2.0, 1.0),
    );
    yard.steps(A_SECOND * 3);

    let there = stands(&yard, post);

    assert!(
        is_upright(&there) && there.bearing.abs() < 1e-3,
        "{there:?}"
    );
    assert!(there.at[0] > 0.5 && there.at[0] < 3.0, "{there:?}");
    assert!((there.at[1] - 1.0).abs() < 0.02, "{there:?}");
    assert!(
        yard.world
            .get::<Moving>(post)
            .expect("moving")
            .velocity
            .length()
            < 0.01
    );
}

#[test]
fn what_is_kept_from_moving_along_an_axis_slides_to_a_stop_along_the_others() {
    for turning in ["none", "xyz"] {
        let mut yard = Yard::with_ground();

        let crate_ = thing(&mut yard, [0.0, 0.25, 0.0], [0.5; 3], kept("x", turning));

        yard.steps(2);
        set_off(&mut yard, crate_, Vec3::new(3.0, 0.0, 3.0), Vec3::ZERO);
        yard.steps(A_SECOND * 3);

        let there = stands(&yard, crate_);

        assert!(there.at[0].abs() < 1e-3, "{turning}: {there:?}");
        assert!(
            there.at[2] > 0.2 && there.at[2] < 2.0,
            "{turning}: {there:?}"
        );
    }
}

#[test]
fn what_is_kept_from_moving_is_not_moved_by_a_heavy_thing_thrown_at_it() {
    let mut yard = Yard::with_ground();

    let post = thing(
        &mut yard,
        [2.0, 0.5, 0.0],
        [0.3, 1.0, 0.3],
        kept("xyz", "xyz"),
    );
    let heavy = yard.put((
        at([0.0, 0.5, 0.0]),
        slab([1.0; 3]),
        Body {
            kilograms: Some(500.0),
            ..Body::default()
        },
    ));

    yard.steps(2);
    set_off(&mut yard, heavy, Vec3::new(8.0, 0.0, 0.0), Vec3::ZERO);
    yard.steps(A_SECOND * 2);

    let there = stands(&yard, post);

    assert!(
        (DVec3::from(there.at) - DVec3::new(2.0, 0.5, 0.0)).length() < 0.05,
        "{there:?}"
    );
    assert!(yard.at(heavy).x < 1.5, "{}", yard.at(heavy));
}

#[test]
fn what_is_kept_from_falling_hangs_where_it_is_until_it_is_let_go() {
    let mut yard = Yard::with_ground();

    let hung = thing(&mut yard, [0.0, 4.0, 0.0], [0.5; 3], kept("y", "none"));

    yard.steps(A_SECOND);

    assert!((yard.at(hung).y - 4.0).abs() < 1e-3, "{}", yard.at(hung));

    shove(
        &mut yard.world,
        hung,
        Shove::Push(Vec3::new(0.0, 500.0, 20.0)),
    );
    yard.steps(A_SECOND / 4);

    assert!((yard.at(hung).y - 4.0).abs() < 1e-3, "{}", yard.at(hung));
    assert!(yard.at(hung).z > 0.2, "{}", yard.at(hung));

    yard.world
        .get_mut::<Body>(hung)
        .expect("a body")
        .kept_from_moving = "none".to_owned();
    yard.steps(A_SECOND / 2);

    assert!(yard.at(hung).y < 3.0, "{}", yard.at(hung));
}

#[test]
fn what_is_put_elsewhere_is_kept_where_it_was_put() {
    let mut yard = Yard::with_ground();

    let hung = thing(&mut yard, [0.0, 4.0, 0.0], [0.5; 3], kept("xyz", "xyz"));

    yard.steps(A_SECOND / 2);
    yard.world.get_mut::<Place>(hung).expect("placed").at = [3.0, 2.0, 1.0];
    yard.steps(A_SECOND / 2);

    assert!(
        (yard.at(hung) - DVec3::new(3.0, 2.0, 1.0)).length() < 1e-3,
        "{}",
        yard.at(hung)
    );
}

#[test]
fn what_a_flat_scene_holds_stays_held_whatever_is_written() {
    let mut yard = Yard::with_ground();

    yard.put((
        Flat {
            falls: true,
            ..Flat::default()
        },
        Whole,
    ));

    let free = thing(&mut yard, [0.0, 3.0, 0.0], [0.5; 3], kept("none", "none"));
    let held = thing(&mut yard, [3.0, 3.0, 0.0], [0.5; 3], kept("z", "none"));
    let stays = thing(&mut yard, [6.0, 3.0, 0.0], [0.5; 3], kept("y", "z"));

    for entity in [free, held, stays] {
        yard.steps(1);
        set_off(
            &mut yard,
            entity,
            Vec3::new(1.0, 0.0, 5.0),
            Vec3::new(4.0, 4.0, 2.0),
        );
    }

    yard.steps(A_SECOND * 2);

    for entity in [free, held, stays] {
        let there = stands(&yard, entity);

        assert!(there.at[2].abs() < 1e-6, "{there:?}");
        assert!(
            there.pitch.abs() < 1e-3 && there.bearing.abs() < 1e-3,
            "{there:?}"
        );
    }

    let there = stands(&yard, stays);

    assert!(
        (there.at[1] - 3.0).abs() < 1e-3 && there.at[0] > 7.0,
        "{there:?}"
    );
    assert!(there.roll.abs() < 1e-3, "{there:?}");

    let there = stands(&yard, held);

    assert!(there.at[1] < 0.5, "{there:?}");
}
