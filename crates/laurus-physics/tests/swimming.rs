use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_physics::{Doing, Fluid, Walker};
use laurus_scene::Place;

use crate::yard::{A_SECOND, Yard, at, slab};

const FORWARD: [f32; 3] = [1.5, 0.0, 0.0];
const STILL: [f32; 3] = [0.0; 3];

fn a_pool(speed: f32, rim: f64, walker: Walker) -> (Yard, Entity) {
    let mut yard = Yard::empty();

    yard.put((at([0.0, -4.5, 0.0]), slab([30.0, 1.0, 30.0])));
    yard.put((
        at([-10.0, (rim - 4.0) / 2.0, 0.0]),
        slab([10.0, 4.0 + rim, 30.0]),
    ));
    yard.put((
        at([10.0, (rim - 4.0) / 2.0, 0.0]),
        slab([10.0, 4.0 + rim, 30.0]),
    ));
    yard.put((
        Place {
            bearing: 180.0,
            ..at([0.0, -2.0, 0.0])
        },
        slab([10.0, 4.0, 30.0]),
        Fluid {
            speed,
            ..Fluid::default()
        },
    ));

    let walker = yard.put((at([-6.0, rim + 0.02, 0.0]), walker));

    (yard, walker)
}

#[test]
fn a_pool_is_swum_across_and_climbed_out_of() {
    let (mut yard, walker) = a_pool(0.0, 0.3, Walker::default());

    yard.walks(walker, FORWARD, A_SECOND * 3);

    assert_eq!(yard.does(walker), Doing::Swimming);

    let mut did = Vec::new();

    for _ in 0..A_SECOND * 15 {
        let before = yard.at(walker);

        yard.walks(walker, FORWARD, 1);

        let now = yard.at(walker);

        assert!(now.distance(before) < 0.14, "{before} {now}");

        if did.last() != Some(&yard.does(walker)) {
            did.push(yard.does(walker));
        }
    }

    let out = yard.at(walker);

    assert_eq!(did, [Doing::Swimming, Doing::Climbing, Doing::OnFoot]);
    assert!((out.y - 0.3).abs() < 0.03 && out.x > 5.5, "{out}");
}

#[test]
fn an_edge_too_high_above_the_water_is_not_climbed() {
    let (mut yard, walker) = a_pool(0.0, 0.7, Walker::default());

    yard.walks(walker, FORWARD, A_SECOND * 18);

    let stays = yard.at(walker);

    assert_eq!(yard.does(walker), Doing::Swimming);
    assert!((4.7..4.8).contains(&stays.x), "{stays}");
}

#[test]
fn who_rests_in_water_floats_with_the_eyes_above_it_and_keeps_still() {
    let (mut yard, walker) = a_pool(0.0, 0.3, Walker::default());

    yard.walks(walker, FORWARD, A_SECOND * 3);
    yard.walks(walker, STILL, A_SECOND * 3);

    let rests = yard.at(walker);

    assert_eq!(yard.does(walker), Doing::Swimming);
    assert!((rests.y + 1.53).abs() < 0.01, "{rests}");

    for _ in 0..A_SECOND * 5 {
        yard.walks(walker, STILL, 1);

        assert!(yard.at(walker).distance(rests) < 2e-3);
    }
}

#[test]
fn it_is_dived_into_kept_under_swum_up_from_and_floated_up_in() {
    let (mut yard, walker) = a_pool(0.0, 0.3, Walker::default());

    yard.walks(walker, FORWARD, A_SECOND * 4);
    yard.walks(walker, [0.0, -1.5, 0.0], A_SECOND * 2);

    let dived = yard.at(walker);

    assert!(dived.y < -2.8, "{dived}");

    yard.walks(walker, [0.5, 0.0, 0.0], A_SECOND);

    let kept = yard.at(walker);

    assert!((kept.y - dived.y).abs() < 0.2, "{dived} {kept}");

    yard.walks(walker, STILL, A_SECOND);

    let lifted = yard.at(walker);

    assert!((0.05..0.6).contains(&(lifted.y - kept.y)), "{lifted}");

    yard.walks(walker, [0.0, 1.5, 0.0], A_SECOND * 3);

    let up = yard.at(walker);

    assert!((up.y + 1.53).abs() < 0.05, "{up}");
}

#[test]
fn shallow_water_is_waded_through_and_slows() {
    let walked = |deep: f64| {
        let mut yard = Yard::with_ground();

        if deep > 0.0 {
            yard.put((
                at([0.0, deep / 2.0, 0.0]),
                slab([50.0, deep, 50.0]),
                Fluid::default(),
            ));
        }

        let walker = yard.put((at([0.0, 0.02, 0.0]), Walker::default()));

        yard.walks(walker, FORWARD, A_SECOND * 3);

        assert_eq!(yard.does(walker), Doing::OnFoot);

        yard.at(walker).x
    };

    let [dry, to_the_knees, to_the_chest] = [0.0, 0.5, 1.3].map(walked);

    assert!(dry > 4.2, "{dry}");
    assert!(
        (0.7..0.95).contains(&(to_the_knees / dry)),
        "{to_the_knees}"
    );
    assert!((0.4..0.7).contains(&(to_the_chest / dry)), "{to_the_chest}");
}

#[test]
fn a_stream_takes_along_who_swims_in_it_and_is_swum_against() {
    let (mut yard, walker) = a_pool(0.6, 0.3, Walker::default());

    yard.walks(walker, FORWARD, A_SECOND * 2);
    yard.walks(walker, STILL, A_SECOND * 2);

    let start = yard.at(walker);

    yard.walks(walker, STILL, A_SECOND * 2);

    let drifts = yard.at(walker) - start;

    assert!(
        (drifts - DVec3::Z * 1.2).length() < 0.1,
        "it goes as the stream does: {drifts}"
    );

    yard.walks(walker, [0.0, 0.0, -1.5], A_SECOND * 2);

    assert!(yard.at(walker).z < (start + drifts).z - 0.3);
}

#[test]
fn who_is_heavier_than_water_walks_on_the_bottom() {
    let (mut yard, walker) = a_pool(
        0.0,
        0.3,
        Walker {
            density: 3000.0,
            ..Walker::default()
        },
    );

    yard.walks(walker, FORWARD, A_SECOND * 6);

    let walks = yard.at(walker);

    assert_eq!(yard.does(walker), Doing::OnFoot);
    assert!((walks.y + 4.0).abs() < 0.03, "{walks}");
}

#[test]
fn a_shore_is_swum_to_and_walked_up_without_a_moment_in_the_air() {
    let mut yard = Yard::empty();

    yard.put((
        Place {
            roll: -20.0,
            ..at([0.0, -2.0, 0.0])
        },
        slab([40.0, 0.2, 20.0]),
    ));
    yard.put((
        at([-10.0, -5.0, 0.0]),
        slab([60.0, 10.0, 30.0]),
        Fluid::default(),
    ));

    let walker = yard.put((at([-3.0, -1.5, 0.0]), Walker::default()));

    yard.walks(walker, STILL, A_SECOND * 2);

    let mut did = Vec::new();

    for _ in 0..A_SECOND * 12 {
        yard.walks(walker, FORWARD, 1);

        if did.last() != Some(&yard.does(walker)) {
            did.push(yard.does(walker));
        }
    }

    assert_eq!(did, [Doing::Swimming, Doing::OnFoot]);
    assert!(yard.at(walker).y > 0.3, "{}", yard.at(walker));
}
