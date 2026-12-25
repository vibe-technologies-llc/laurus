use std::collections::BTreeMap;

use bevy_ecs::{entity::Entity, world::World};
use glam::{DVec3, Mat3, Vec3};
use laurus_scene::{Figure, Id, Standing};

use super::{LEVELS_IN_A_LAYER, METRES_A_LEVEL, Slabs, Stands, levels_of};
use crate::{
    figures::{CutOut, tests::person},
    sprites::METRES_A_LAYER,
};

const PIECES: usize = 15;
const EYE_STANDS_BACK: f64 = 1000.0;
const NEAR_PLANE: f32 = 0.05;

fn at(across: f64, forward: f64) -> Standing {
    Standing {
        at: DVec3::new(across, 0.0, forward),
        turned: Mat3::IDENTITY,
    }
}

fn stood(standing: &Standing, pieces: usize) -> Stands {
    Stands::of(
        [Vec3::new(-0.5, 0.0, 0.0), Vec3::new(0.5, 2.0, 0.0)],
        standing,
        standing.at.z,
        pieces,
    )
}

fn entities(many: usize) -> Vec<Entity> {
    let mut world = World::new();

    (0..many).map(|_| world.spawn_empty().id()).collect()
}

fn named<'a>(ids: &'a [(Entity, &str)]) -> impl Fn(Entity) -> Option<Id> + 'a {
    |asked| {
        ids.iter()
            .find(|(entity, _)| *entity == asked)
            .and_then(|(_, name)| Id::new(name))
    }
}

fn front(slabs: &Slabs, one: Entity, pieces: usize) -> f64 {
    f64::from(slabs.of(one).expect("a slab") + levels_of(pieces)) * METRES_A_LEVEL
}

fn back(slabs: &Slabs, one: Entity) -> f64 {
    f64::from(slabs.of(one).expect("a slab")) * METRES_A_LEVEL
}

#[test]
fn two_figures_over_one_another_stand_one_wholly_before_the_other_by_z_and_then_by_id() {
    let [nearer, farther, left, right] = entities(4).try_into().expect("four");

    let ids = [(left, "a"), (right, "b")];
    let mut slabs = Slabs::default();

    slabs.stands(nearer, stood(&at(0.0, 0.001), PIECES));
    slabs.stands(farther, stood(&at(0.2, 0.0), PIECES));
    slabs.stands(right, stood(&at(20.0, 0.0), PIECES));
    slabs.stands(left, stood(&at(20.0, 0.0), PIECES));
    slabs.part(named(&ids));

    assert!(front(&slabs, farther, PIECES) <= back(&slabs, nearer));
    assert!(front(&slabs, left, PIECES) <= back(&slabs, right));
}

#[test]
fn figures_that_stand_apart_or_a_layer_deep_from_one_another_are_given_no_slab() {
    let [one, other, deeper] = entities(3).try_into().expect("three");
    let mut slabs = Slabs::default();

    slabs.stands(one, stood(&at(0.0, 0.0), PIECES));
    slabs.stands(other, stood(&at(5.0, 0.0), PIECES));
    slabs.stands(deeper, stood(&at(0.0, METRES_A_LAYER), PIECES));

    assert_eq!(slabs.part(|_| None), []);
    assert_eq!([one, other, deeper].map(|one| slabs.of(one)), [None; 3]);
}

#[test]
fn a_slab_given_is_kept_as_other_figures_come_and_go() {
    let all = entities(6);
    let mut slabs = Slabs::default();
    let given = |slabs: &Slabs| -> BTreeMap<Entity, u32> {
        all.iter()
            .filter_map(|&one| Some((one, slabs.of(one)?)))
            .collect()
    };

    for (number, &one) in all.iter().enumerate().take(4) {
        slabs.stands(one, stood(&at(0.1 * number as f64, 0.0), 3));
    }

    slabs.part(|_| None);

    let begun = given(&slabs);

    slabs.forgets(all[0]);
    slabs.forgets(all[2]);

    assert_eq!(slabs.part(|_| None), []);
    assert_eq!(slabs.of(all[1]), begun.get(&all[1]).copied());
    assert_eq!(slabs.of(all[3]), begun.get(&all[3]).copied());

    slabs.stands(all[0], stood(&at(0.0, 0.0), 3));
    slabs.stands(all[2], stood(&at(0.2, 0.0), 3));
    slabs.part(|_| None);

    assert_eq!(given(&slabs), begun);
}

#[test]
fn past_as_many_figures_as_a_layer_parts_the_count_comes_round() {
    let held = (LEVELS_IN_A_LAYER / levels_of(PIECES)) as usize;
    let all = entities(held + 2);
    let mut slabs = Slabs::default();

    for &one in &all {
        slabs.stands(one, stood(&at(0.0, 0.0), PIECES));
    }

    slabs.part(|_| None);

    assert_eq!(held, 5);
    assert!(
        all[..held]
            .windows(2)
            .all(|pair| front(&slabs, pair[0], PIECES) <= back(&slabs, pair[1]))
    );
    assert_eq!(slabs.of(all[held]), Some(0));
    assert!(
        all.iter()
            .all(|&one| slabs.of(one) <= Some(LEVELS_IN_A_LAYER - levels_of(PIECES)))
    );
}

#[test]
fn every_piece_of_a_figure_behind_is_farther_as_the_card_keeps_it_than_every_piece_before() {
    let rig = person();
    let part = Figure {
        layer: 3,
        ..Figure::default()
    };
    let all = entities(12);
    let standing = at(0.0, 0.0);
    let mut slabs = Slabs::default();

    for &one in &all {
        slabs.stands(one, stood(&standing, rig.pieces.len()));
    }

    slabs.part(|_| None);

    let kept = all.iter().map(|&one| {
        let laid = CutOut {
            part: Some(&part),
            is_flat: true,
            slab: slabs.of(one),
            ..CutOut::default()
        }
        .laid(&rig, None, &standing)
        .expect("a figure");
        let depths: Vec<f32> = laid
            .rows
            .iter()
            .filter(|row| row[0][0] != 0.0)
            .map(|row| NEAR_PLANE / (EYE_STANDS_BACK - laid.moved.z - f64::from(row[2][3])) as f32)
            .collect();

        [
            depths.iter().copied().fold(f32::INFINITY, f32::min),
            depths.iter().copied().fold(f32::NEG_INFINITY, f32::max),
        ]
    });
    let kept: Vec<[f32; 2]> = kept.collect();

    for pair in kept.windows(2) {
        assert!(pair[0][1] < pair[1][0], "{pair:?}");
    }

    assert!(
        kept.iter().all(|[_, most]| {
            *most < NEAR_PLANE / (EYE_STANDS_BACK - 4.0 * METRES_A_LAYER) as f32
        })
    );
}
