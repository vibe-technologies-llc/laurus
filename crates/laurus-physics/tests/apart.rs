use glam::{DVec3, Vec3};
use laurus_physics::{Doing, WalkedApart, Walker, Walking, walks_alone};
use laurus_scene::Place;

use crate::yard::{Yard, at};

const WAY: [f32; 3] = [1.5, 0.0, -0.5];

#[test]
fn one_walked_apart_stands_until_they_are_walked_alone_and_then_goes_as_far_as_another() {
    let mut yard = Yard::with_ground();

    let other = yard.put((at([0.0; 3]), Walker::default()));
    let apart = yard.put((at([5.0, 0.0, 0.0]), Walker::default(), WalkedApart));

    yard.steps(2);

    for _ in 0..2 {
        walks_alone(&mut yard.world, apart);
    }

    let from = [yard.at(other), yard.at(apart)];

    for _ in 0..30 {
        for walker in [other, apart] {
            yard.world
                .get_mut::<Walking>(walker)
                .expect("it walks")
                .wanted = Vec3::from(WAY);
        }

        yard.steps(1);
    }

    let went = yard.at(other) - from[0];

    assert_eq!(yard.at(apart), from[1]);
    assert!(went.x > 0.6);

    for _ in 0..30 {
        walks_alone(&mut yard.world, apart);
    }

    assert_eq!(yard.at(other) - from[0], went);
    assert!((yard.at(apart) - from[1] - went).length() < 1e-9);
}

#[test]
fn a_walk_put_back_where_it_was_and_walked_again_ends_where_it_did() {
    let mut yard = Yard::with_ground();

    let someone = yard.put((at([0.0; 3]), Walker::default(), WalkedApart));

    yard.steps(1);

    for _ in 0..5 {
        walks_alone(&mut yard.world, someone);
    }

    let walks = |yard: &mut Yard, step: usize| {
        let mut walking = yard.world.get_mut::<Walking>(someone).expect("it walks");

        walking.wanted = Vec3::from(WAY);

        if step == 3 {
            walking.leaps = 3.0;
        }

        walks_alone(&mut yard.world, someone);
    };
    let mut then = None;

    for step in 0..20 {
        if step == 6 {
            let walking = *yard.world.get::<Walking>(someone).expect("it walks");

            assert_eq!(walking.does(), Doing::InTheAir);

            then = Some((yard.at(someone), walking));
        }

        walks(&mut yard, step);
    }

    let ended = yard.at(someone);
    let (was_at, was) = then.expect("the sixth step");

    let seems = was.seeming(Doing::Climbing, DVec3::X, Some(DVec3::Z));

    assert_eq!(seems.does(), Doing::Climbing);
    assert_eq!(seems.wall(), Some(DVec3::Z));

    yard.world.get_mut::<Place>(someone).expect("placed").at = was_at.to_array();
    yard.world
        .entity_mut(someone)
        .insert(seems.put_right(was.does(), was.goes()));

    for step in 6..20 {
        walks(&mut yard, step);
    }

    assert_eq!(yard.at(someone), ended);
}
