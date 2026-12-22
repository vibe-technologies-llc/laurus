use std::sync::Arc;

use bevy_ecs::entity::Entity;
use glam::{Affine3A, DVec3, Mat3, Vec3};
use laurus_scene::Standing;

use super::{Drawn, Hearing};
use crate::{
    barriers::{Barrier, Barriers, Leaf, Traced},
    physics::Physics,
    sounds::Sounds,
};

fn number(of: u32) -> Entity {
    Entity::from_raw_u32(of).expect("an entity")
}

fn sheet_of(sounds: Sounds, side: f32, z: f32) -> Traced {
    let half = side / 2.0;
    let corners = [[-half, -half], [half, -half], [half, half], [-half, half]]
        .map(|[x, y]| Vec3::new(x, y, z));

    Traced::all_of(sounds, corners.to_vec(), vec![[0, 1, 2], [0, 2, 3]])
}

fn screen(side: f32) -> Arc<Barrier> {
    let sheet = sheet_of(Sounds::Stone, side, 0.0);

    Arc::new(Barrier::of(sheet, Vec::new()).expect("a barrier"))
}

fn joined(sheets: &[Traced]) -> Traced {
    sheets.iter().fold(Traced::default(), |mut all, sheet| {
        let first = all.points.len() as u32;

        all.points.extend(&sheet.points);
        all.sounds.extend(&sheet.sounds);
        all.triangles.extend(
            sheet
                .triangles
                .iter()
                .map(|triangle| triangle.map(|corner| corner + first)),
        );
        all
    })
}

fn standing_at(z: f64) -> Standing {
    Standing {
        at: DVec3::Z * z,
        ..Standing::default()
    }
}

fn met_on_the_way(barriers: &Barriers, is_felt: &(dyn Fn(Entity) -> bool + Sync)) -> Vec<f64> {
    let physics = Physics::default();
    let hearing = Hearing {
        physics: &physics,
        drawn: Some(Drawn { barriers, is_felt }),
        of: Some(number(9)),
    };

    let crossed: Vec<f64> = hearing
        .crossed(DVec3::ZERO, DVec3::Z, 100.0, 8)
        .iter()
        .map(|stopped| stopped.met.distance)
        .collect();
    let first = hearing
        .first_met(DVec3::ZERO, DVec3::Z, 100.0)
        .map(|stopped| stopped.met.distance);

    assert_eq!(first, crossed.first().copied());

    crossed
}

#[test]
fn a_model_is_met_where_it_stands_until_it_is_moved_or_goes() {
    let mut barriers = Barriers::default();

    for (of, z) in [(1, 10.0), (2, 20.0), (3, 30.0), (9, 5.0)] {
        barriers.stands(number(of), &screen(4.0), &standing_at(z));
    }

    barriers.settles();

    let all = met_on_the_way(&barriers, &|_| false);
    let but_the_felt = met_on_the_way(&barriers, &|of| of == number(1));

    barriers.stands(number(1), &screen(4.0), &standing_at(25.0));
    barriers.goes(number(2));
    barriers.settles();

    let as_they_moved = met_on_the_way(&barriers, &|_| false);

    assert_eq!(all, [10.0, 20.0, 30.0]);
    assert_eq!(but_the_felt, [20.0, 30.0]);
    assert_eq!(as_they_moved, [25.0, 30.0]);
    assert_eq!(barriers.len(), 3);
}

#[test]
fn many_models_moved_at_once_are_met_as_few_are() {
    let mut barriers = Barriers::default();

    for of in 10..500 {
        barriers.stands(number(of), &screen(4.0), &standing_at(f64::from(of)));
    }

    barriers.settles();

    for of in 11..500 {
        barriers.stands(number(of), &screen(4.0), &standing_at(1000.0));
    }

    barriers.settles();

    assert_eq!(met_on_the_way(&barriers, &|_| false), [10.0]);
}

#[test]
fn what_is_too_narrow_to_shut_a_sound_out_is_not_traced_until_it_is_made_larger() {
    let mut barriers = Barriers::default();
    let scaled = |by: f32| Standing {
        turned: Mat3::from_diagonal(Vec3::splat(by)),
        ..standing_at(10.0)
    };

    barriers.stands(number(1), &screen(0.3), &scaled(1.0));
    barriers.settles();

    let as_it_is = met_on_the_way(&barriers, &|_| false);

    barriers.stands(number(1), &screen(0.3), &scaled(4.0));
    barriers.settles();

    let four_times_as_large = met_on_the_way(&barriers, &|_| false);
    let is_a_thing = barriers.is_a_thing_and_no_room(number(1));

    barriers.stands(number(1), &screen(0.3), &scaled(0.0));
    barriers.settles();

    assert!(as_it_is.is_empty());
    assert_eq!(four_times_as_large, [10.0]);
    assert!(is_a_thing);
    assert!(barriers.is_empty());
}

#[test]
fn what_a_model_shades_is_told_apart_from_what_it_leaves_open() {
    let mut barriers = Barriers::default();

    barriers.stands(number(1), &screen(4.0), &standing_at(10.0));
    barriers.settles();

    let physics = Physics::default();
    let hearing = Hearing {
        physics: &physics,
        drawn: Some(Drawn {
            barriers: &barriers,
            is_felt: &|_| false,
        }),
        of: None,
    };
    let behind = DVec3::Z * 20.0;

    let stopped = hearing
        .stopped_between(DVec3::ZERO, behind, 0.0)
        .expect("the screen");

    assert!(hearing.is_stopped_by(&stopped, DVec3::ZERO, behind));
    assert!(!hearing.is_stopped_by(&stopped, DVec3::ZERO, behind + DVec3::X * 4.1));
    assert!(!hearing.is_stopped_by(&stopped, DVec3::ZERO, DVec3::Z * 9.0));
    assert!(hearing.stopped_between(DVec3::ZERO, behind, 10.5).is_none());
}

#[test]
fn each_stuff_of_one_model_on_the_way_is_crossed_once_and_told_by_the_triangle_met() {
    let mut barriers = Barriers::default();

    let house = joined(&[
        sheet_of(Sounds::Cloth, 4.0, 1.0),
        sheet_of(Sounds::Cloth, 4.0, 1.2),
        sheet_of(Sounds::Stone, 4.0, 2.0),
        sheet_of(Sounds::Cloth, 4.0, 3.0),
        sheet_of(Sounds::Stone, 4.0, 4.0),
    ]);
    let house = Arc::new(Barrier::of(house, Vec::new()).expect("a barrier"));

    barriers.stands(number(1), &house, &standing_at(10.0));
    barriers.stands(number(2), &screen(4.0), &standing_at(20.0));
    barriers.settles();

    let physics = Physics::default();
    let hearing = Hearing {
        physics: &physics,
        drawn: Some(Drawn {
            barriers: &barriers,
            is_felt: &|_| false,
        }),
        of: None,
    };

    let crossed: Vec<(f64, Sounds)> = hearing
        .crossed(DVec3::ZERO, DVec3::Z, 100.0, 4)
        .iter()
        .map(|stopped| (stopped.met.distance.round(), stopped.sounds))
        .collect();

    assert_eq!(
        crossed,
        [
            (11.0, Sounds::Cloth),
            (12.0, Sounds::Stone),
            (20.0, Sounds::Stone)
        ]
    );
}

#[test]
fn a_leaf_is_met_where_its_joint_has_it_and_at_rest_where_no_joint_says() {
    const JOINT: u32 = 3;

    let mut barriers = Barriers::default();

    let gate = Barrier::of(
        sheet_of(Sounds::Stone, 4.0, 8.0),
        vec![Leaf {
            joint: JOINT,
            at_rest: Affine3A::from_translation(Vec3::Z),
            traced: sheet_of(Sounds::Metal, 4.0, 0.0),
        }],
    );

    let gate = Arc::new(gate.expect("a barrier"));
    let mut met_with = |hangs: Option<Vec3>, z: f64| {
        barriers.stands(number(1), &gate, &standing_at(z));
        barriers.hangs(number(1), |joint| {
            assert_eq!(joint, JOINT);
            hangs.map(Affine3A::from_translation)
        });
        barriers.settles();
        met_on_the_way(&barriers, &|_| false)
    };

    let at_rest = met_with(None, 10.0);
    let pushed_back = met_with(Some(Vec3::Z * 4.0), 10.0);
    let out_of_the_way = met_with(Some(Vec3::X * 9.0), 10.0);
    let moved_whole = met_with(Some(Vec3::Z * 4.0), 20.0);

    assert_eq!(at_rest, [11.0, 18.0]);
    assert_eq!(pushed_back, [14.0, 18.0]);
    assert_eq!(out_of_the_way, [18.0]);
    assert_eq!(moved_whole, [24.0, 28.0]);
}
