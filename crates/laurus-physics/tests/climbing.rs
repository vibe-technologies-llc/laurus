use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_physics::{Body, Doing, Moving, Solid, Walker};
use laurus_scene::Place;

use crate::yard::{A_SECOND, Yard, at, slab};

const FORWARD: [f32; 3] = [1.5, 0.0, 0.0];
const BACKWARD: [f32; 3] = [-1.5, 0.0, 0.0];
const STILL: [f32; 3] = [0.0; 3];

fn ladder(height: f64) -> Solid {
    Solid {
        is_climbed: true,
        ..slab([0.1, height, 0.6])
    }
}

fn before_a_ledge_with_a_ladder() -> (Yard, Entity) {
    let mut yard = Yard::with_ground();

    yard.put((at([4.0, 1.5, 0.0]), slab([4.0, 3.0, 4.0])));
    yard.put((at([1.95, 1.5, 0.0]), ladder(3.0)));

    let walker = yard.put((at([1.0, 0.02, 0.0]), Walker::default()));

    (yard, walker)
}

#[test]
fn a_ladder_is_climbed_and_left_at_the_top_and_at_the_bottom() {
    let (mut yard, walker) = before_a_ledge_with_a_ladder();

    yard.walks(walker, FORWARD, A_SECOND * 2);

    let climbing = yard.at(walker);

    assert_eq!(yard.does(walker), Doing::Climbing);
    assert!((0.5..1.5).contains(&climbing.y), "{climbing}");

    yard.walks(walker, STILL, A_SECOND);

    assert!(yard.at(walker).distance(climbing) < 1e-3);

    yard.walks(walker, FORWARD, A_SECOND * 4);

    let up = yard.at(walker);

    assert_eq!(yard.does(walker), Doing::OnFoot);
    assert!((up.y - 3.0).abs() < 0.03 && up.x > 2.3, "{up}");

    yard.walks(walker, BACKWARD, A_SECOND);

    let mut did = Vec::new();

    for _ in 0..A_SECOND * 6 {
        yard.walks(walker, BACKWARD, 1);

        if did.last() != Some(&yard.does(walker)) {
            did.push(yard.does(walker));
        }
    }

    let down = yard.at(walker);

    assert!(did.contains(&Doing::Climbing), "{did:?}");
    assert!(!did.contains(&Doing::InTheAir), "{did:?}");
    assert_eq!(yard.does(walker), Doing::OnFoot);
    assert!(down.y < 0.03 && down.x < 1.0, "{down}");
}

#[test]
fn no_step_of_a_climb_is_a_jump() {
    let (mut yard, walker) = before_a_ledge_with_a_ladder();

    let mut before = yard.at(walker);

    for _ in 0..A_SECOND * 6 {
        yard.walks(walker, FORWARD, 1);

        let now = yard.at(walker);

        assert!(now.distance(before) < 0.14, "{before} {now}");

        before = now;
    }

    assert!(before.y > 2.9, "{before}");
}

#[test]
fn who_jumps_lets_go_and_takes_hold_again_only_once_they_have_turned_to_it_anew() {
    let (mut yard, walker) = before_a_ledge_with_a_ladder();

    yard.walks(walker, FORWARD, A_SECOND * 3);

    let held = yard.at(walker);

    yard.leaps(walker, 0.45);
    yard.walks(walker, FORWARD, A_SECOND / 4);

    let falls = yard.at(walker);

    assert_eq!(yard.does(walker), Doing::InTheAir);
    assert!(
        falls.y < held.y - 0.1 && falls.x < held.x - 0.1,
        "{held} {falls}"
    );

    yard.walks(walker, BACKWARD, 1);
    yard.walks(walker, FORWARD, A_SECOND);

    assert_eq!(yard.does(walker), Doing::Climbing);
}

#[test]
fn a_ladder_that_leans_either_way_is_climbed() {
    for roll in [25.0, -8.0] {
        let mut yard = Yard::with_ground();

        yard.put((
            Place {
                roll,
                ..at([2.0, 1.4, 0.0])
            },
            ladder(3.0),
        ));

        let walker = yard.put((at([0.5, 0.02, 0.0]), Walker::default()));

        let highest = (0..A_SECOND * 6)
            .map(|_| {
                yard.walks(walker, FORWARD, 1);
                yard.at(walker).y
            })
            .fold(0.0, f64::max);

        assert!(highest > 2.6, "{roll}: {highest}");
    }
}

#[test]
fn a_ladder_on_a_led_body_carries_who_is_on_it_and_is_climbed_the_while() {
    let mut yard = Yard::with_ground();

    let cart = yard.put((
        at([2.0, 0.0, 0.0]),
        Body {
            moves: "led".to_owned(),
            ..Body::default()
        },
    ));

    yard.put_in(cart, (at([0.0, 2.2, 0.0]), ladder(4.0)));

    let walker = yard.put((at([1.5, 0.02, 0.0]), Walker::default()));

    yard.walks(walker, FORWARD, A_SECOND);

    let held = yard.at(walker);

    assert_eq!(yard.does(walker), Doing::Climbing);

    let goes = |yard: &mut Yard, wanted| {
        for _ in 0..A_SECOND * 2 {
            let mut place = yard.world.get_mut::<Place>(cart).expect("placed");

            place.at[2] += 2.0 / A_SECOND as f64;
            place.at[0] -= 0.5 / A_SECOND as f64;
            yard.walks(walker, wanted, 1);
        }
    };

    goes(&mut yard, STILL);

    let carried = yard.at(walker) - held;

    assert!(
        (carried - DVec3::new(-1.0, 0.0, 4.0)).length() < 0.1,
        "{carried}"
    );

    goes(&mut yard, FORWARD);

    let climbed = yard.at(walker) - held;

    assert_eq!(yard.does(walker), Doing::Climbing);
    assert!((climbed.z - 8.0).abs() < 0.1, "{climbed}");
    assert!(climbed.y > 1.3, "{climbed}");
}

#[test]
fn what_is_not_said_to_be_climbed_is_not() {
    let mut yard = Yard::with_ground();

    yard.put((at([2.0, 1.5, 0.0]), slab([0.1, 3.0, 0.6])));

    let walker = yard.put((at([1.0, 0.02, 0.0]), Walker::default()));

    yard.walks(walker, FORWARD, A_SECOND * 2);

    assert_eq!(yard.does(walker), Doing::OnFoot);
    assert!(yard.at(walker).y < 0.03);
}

#[test]
fn who_is_on_a_ladder_that_turns_is_turned_about_with_it() {
    for moves in ["led", "loose"] {
        let mut yard = Yard::with_ground();

        let mast = yard.put((
            at([2.0, 2.3, 0.0]),
            ladder(4.0),
            Body {
                moves: moves.to_owned(),
                gravity: 0.0,
                spin_drag: 0.0,
                kilograms: Some(1e6),
                ..Body::default()
            },
        ));
        let walker = yard.put((at([1.5, 0.02, 0.0]), Walker::default()));

        yard.walks(walker, FORWARD, A_SECOND * 2);

        assert_eq!(yard.does(walker), Doing::Climbing);

        for _ in 0..A_SECOND * 3 {
            if moves == "led" {
                yard.world.get_mut::<Place>(mast).expect("placed").bearing -= 0.5;
            } else {
                yard.world.get_mut::<Moving>(mast).expect("it moves").spin.y =
                    (0.5 * A_SECOND as f32).to_radians();
            }

            yard.walks(walker, STILL, 1);
        }

        let turned = yard.at(walker) - DVec3::new(2.0, 0.0, 0.0);

        assert_eq!(yard.does(walker), Doing::Climbing);
        assert!(turned.x.abs() < 0.03, "{moves}: {turned}");
        assert!((0.28..0.36).contains(&turned.z), "{moves}: {turned}");
    }
}
