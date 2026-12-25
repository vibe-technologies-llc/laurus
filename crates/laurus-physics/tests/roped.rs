use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_physics::{Body, Dangle, Dangles, Doing, Moving, Ushered, Walker, Walking};
use laurus_scene::Place;

use crate::yard::{A_SECOND, Yard, at, slab};

const TOP: DVec3 = DVec3::new(0.0, 6.0, 0.0);
const METRES: f64 = 5.0;
const STILL: [f32; 3] = [0.0; 3];
const AHEAD: [f32; 3] = [1.5, 0.0, 0.0];
const BACK: [f32; 3] = [-1.5, 0.0, 0.0];
const UP: [f32; 3] = [0.0, 1.5, 0.0];
const DOWN: [f32; 3] = [0.0, -1.5, 0.0];

fn hangs(yard: &mut Yard, rope: Entity, from: DVec3, metres: f64) {
    let bearer = yard
        .world
        .resource::<Dangles>()
        .0
        .get(&rope)
        .and_then(|dangle| dangle.borne_by);

    yard.world.resource_mut::<Dangles>().0.insert(
        rope,
        Dangle {
            from,
            metres,
            borne_by: bearer,
            way: vec![(0.0, from), (metres, from - DVec3::Y * metres)],
        },
    );
}

fn with_a_rope() -> (Yard, Entity) {
    let mut yard = Yard::with_ground();

    yard.world.init_resource::<Dangles>();

    let rope = yard.world.spawn_empty().id();

    hangs(&mut yard, rope, TOP, METRES);

    (yard, rope)
}

fn walker_at(yard: &mut Yard, stands: [f64; 3]) -> Entity {
    yard.put((at(stands), Walker::default(), Walking::default()))
}

fn metres_held(yard: &Yard, walker: Entity) -> Option<f64> {
    yard.world
        .get::<Walking>(walker)
        .and_then(Walking::on_a_rope)
        .map(|on| on.metres)
}

fn on_the_rope(height: f64) -> (Yard, Entity, Entity) {
    let (mut yard, rope) = with_a_rope();
    let walker = walker_at(&mut yard, [-0.4, height, 0.0]);

    yard.walks(walker, AHEAD, 2);

    assert!(metres_held(&yard, walker).is_some());

    (yard, rope, walker)
}

fn swings_to(yard: &mut Yard, walker: Entity, steps: usize) -> f64 {
    (0..steps)
        .map(|_| {
            let goes = yard.goes(walker).x;
            let toward = if goes >= 0.0 { AHEAD } else { BACK };

            yard.walks(walker, toward, 1);
            yard.at(walker).x.abs()
        })
        .fold(0.0, f64::max)
}

#[test]
fn a_rope_is_taken_by_who_walks_falls_or_leaps_at_it_and_by_nobody_who_does_not() {
    let (mut yard, _) = with_a_rope();
    let walks = walker_at(&mut yard, [-2.0, 0.02, 0.0]);

    yard.walks(walks, AHEAD, A_SECOND * 2);

    assert_eq!(yard.does(walks), Doing::Climbing);
    assert!(metres_held(&yard, walks).is_some());

    let (mut yard, _) = with_a_rope();
    let falls = walker_at(&mut yard, [-0.4, 3.0, 0.0]);

    yard.walks(falls, AHEAD, A_SECOND / 4);

    assert!(metres_held(&yard, falls).is_some());

    let (mut yard, _) = with_a_rope();
    let leaps = walker_at(&mut yard, [-1.5, 2.0, 0.0]);

    yard.world
        .get_mut::<Walking>(leaps)
        .expect("it walks")
        .is_thrown(Vec3::new(5.0, 3.0, 0.0));
    yard.walks(leaps, STILL, A_SECOND / 2);

    assert!(metres_held(&yard, leaps).is_some());

    let (mut yard, _) = with_a_rope();
    let beside = walker_at(&mut yard, [-0.4, 3.0, 0.0]);

    yard.walks(beside, BACK, A_SECOND);

    assert_eq!(metres_held(&yard, beside), None);
    assert_eq!(yard.does(beside), Doing::OnFoot);
}

#[test]
fn a_rope_is_climbed_to_under_its_end_and_down_off_its_lower_one() {
    let (mut yard, _, walker) = on_the_rope(2.0);

    let begins = metres_held(&yard, walker).expect("a rope");

    yard.walks(walker, UP, A_SECOND);

    let higher = metres_held(&yard, walker).expect("a rope");

    assert!((begins - higher - 0.75).abs() < 0.05, "{begins} {higher}");

    yard.walks(walker, UP, A_SECOND * 8);

    let highest = metres_held(&yard, walker).expect("a rope");

    assert!((highest - 0.3).abs() < 1e-9, "{highest}");

    let (mut yard, rope, walker) = on_the_rope(2.5);

    hangs(&mut yard, rope, TOP, 3.0);
    yard.walks(walker, DOWN, A_SECOND * 2);

    assert_eq!(metres_held(&yard, walker), None);

    yard.walks(walker, STILL, A_SECOND * 2);

    assert_eq!(yard.does(walker), Doing::OnFoot);
}

#[test]
fn who_climbs_down_to_the_ground_stands_on_it_and_may_walk_away() {
    let (mut yard, _, walker) = on_the_rope(1.0);

    yard.walks(walker, DOWN, A_SECOND * 4);

    assert_eq!(yard.does(walker), Doing::OnFoot);

    yard.walks(walker, BACK, A_SECOND);

    assert_eq!(metres_held(&yard, walker), None);
    assert!(yard.at(walker).x < -1.0);
}

#[test]
fn one_who_asks_for_nothing_comes_to_rest_under_the_end_and_never_gains_by_it() {
    let (mut yard, _, walker) = on_the_rope(2.0);

    swings_to(&mut yard, walker, A_SECOND * 6);

    let energy = |yard: &Yard| yard.goes(walker).length_squared() / 2.0 + 9.81 * yard.at(walker).y;

    let mut has = f64::INFINITY;

    for _ in 0..A_SECOND * 90 {
        yard.walks(walker, STILL, 1);

        let now = energy(&yard);

        assert!(now <= has + 1e-6, "{now} after {has}");

        has = now;
    }

    let rests = yard.at(walker);

    yard.walks(walker, STILL, A_SECOND);

    assert_eq!(yard.at(walker), rests);
    assert_eq!(yard.goes(walker), DVec3::ZERO);
    assert!((rests.x + 0.3).abs() < 2e-3, "{rests}");
}

#[test]
fn wishes_in_time_with_the_swing_raise_it_up_to_a_bound() {
    let (mut yard, _, walker) = on_the_rope(2.0);

    let metres = metres_held(&yard, walker).expect("a rope");

    let first = swings_to(&mut yard, walker, A_SECOND * 3);
    let later = swings_to(&mut yard, walker, A_SECOND * 30);
    let last = swings_to(&mut yard, walker, A_SECOND * 60);

    assert!(later > first + 0.5, "{first} {later}");
    assert!(last - 0.3 < metres * 66.0_f64.to_radians().sin(), "{last}");
    assert!((metres_held(&yard, walker).expect("a rope") - metres).abs() < 1e-9);
}

#[test]
fn a_wall_stops_a_swing_and_nobody_goes_through_it() {
    let (mut yard, _, walker) = on_the_rope(2.0);

    yard.put((at([1.0, 3.0, 0.0]), slab([0.2, 6.0, 4.0])));

    let furthest = (0..A_SECOND * 20)
        .map(|_| {
            let toward = if yard.goes(walker).x >= 0.0 {
                AHEAD
            } else {
                BACK
            };

            yard.walks(walker, toward, 1);
            yard.at(walker).x
        })
        .fold(f64::NEG_INFINITY, f64::max);

    assert!((0.5..0.66).contains(&furthest), "{furthest}");
    assert!(metres_held(&yard, walker).is_some());
}

#[test]
fn a_leap_keeps_the_speed_of_the_swing_and_the_rope_is_not_taken_again_at_once() {
    let (mut yard, _, walker) = on_the_rope(2.0);

    swings_to(&mut yard, walker, A_SECOND * 12);

    while yard.goes(walker).x < 3.0 || yard.goes(walker).y < 0.0 {
        let toward = if yard.goes(walker).x >= 0.0 {
            AHEAD
        } else {
            BACK
        };

        yard.walks(walker, toward, 1);
    }

    let swung = yard.goes(walker);

    yard.leaps(walker, 0.45);
    yard.walks(walker, AHEAD, 1);

    let leapt = yard.goes(walker);

    assert_eq!(yard.does(walker), Doing::InTheAir);
    assert!(
        leapt.x >= swung.x && leapt.y > swung.y + 2.0,
        "{swung} {leapt}"
    );

    yard.walks(walker, AHEAD, A_SECOND / 3);

    assert_eq!(metres_held(&yard, walker), None);
    assert!((yard.goes(walker).x - leapt.x).abs() < 0.05);
}

#[test]
fn a_rope_that_is_cut_above_the_hands_or_gone_lets_one_fall_and_one_cut_below_them_holds() {
    let (mut yard, rope, walker) = on_the_rope(2.5);

    let metres = metres_held(&yard, walker).expect("a rope");

    hangs(&mut yard, rope, TOP, metres + 0.2);
    yard.walks(walker, STILL, A_SECOND);

    assert!(metres_held(&yard, walker).is_some());

    hangs(&mut yard, rope, TOP, metres - 0.2);
    yard.walks(walker, STILL, 1);

    assert_eq!(yard.does(walker), Doing::InTheAir);

    let (mut yard, rope, walker) = on_the_rope(2.5);

    yard.world.despawn(rope);
    yard.world.resource_mut::<Dangles>().0.clear();
    yard.walks(walker, STILL, 1);

    assert_eq!(yard.does(walker), Doing::InTheAir);
}

#[test]
fn a_rope_holds_one_at_a_time() {
    let (mut yard, _, walker) = on_the_rope(2.0);
    let other = walker_at(&mut yard, [0.4, 2.4, 0.0]);

    yard.walks(other, BACK, 4);

    assert!(metres_held(&yard, walker).is_some());
    assert_eq!(metres_held(&yard, other), None);
}

#[test]
fn a_loose_body_that_bears_the_rope_is_pulled_down_by_who_hangs_from_it() {
    let falls_with = |hung: bool| {
        let mut yard = Yard::empty();

        yard.world.init_resource::<Dangles>();

        let bearer = yard.put((
            at([0.0, 6.0, 0.0]),
            slab([0.4, 0.4, 0.4]),
            Body {
                kilograms: Some(400.0),
                ..Body::default()
            },
        ));
        let counter = Vec3::Y * (400.0 * 9.81 / A_SECOND as f32);
        let rope = yard.world.spawn_empty().id();

        yard.world.resource_mut::<Dangles>().0.insert(
            rope,
            Dangle {
                from: TOP,
                metres: METRES,
                borne_by: Some(bearer),
                way: vec![(0.0, TOP), (METRES, TOP - DVec3::Y * METRES)],
            },
        );

        let walker = walker_at(&mut yard, [-0.4, 2.0, 0.0]);

        for _ in 0..A_SECOND {
            let from = yard.at(bearer);

            hangs(&mut yard, rope, from, METRES);
            laurus_physics::shove(
                &mut yard.world,
                bearer,
                laurus_physics::Shove::Push(counter),
            );
            yard.walks(walker, if hung { AHEAD } else { BACK }, 1);
        }

        assert_eq!(metres_held(&yard, walker).is_some(), hung);

        yard.world
            .get::<Moving>(bearer)
            .expect("it moves")
            .velocity
            .y
    };

    let [alone, hung] = [false, true].map(falls_with);

    assert!(alone.abs() < 0.2, "{alone}");
    assert!((-2.5..-0.8).contains(&hung), "{hung}");
}

#[test]
fn one_who_is_told_to_let_ropes_be_walks_past() {
    let (mut yard, _) = with_a_rope();
    let walker = walker_at(&mut yard, [-1.0, 0.02, 0.0]);

    for _ in 0..A_SECOND * 2 {
        yard.world
            .get_mut::<Walking>(walker)
            .expect("it walks")
            .lets_ropes_be();
        yard.walks(walker, AHEAD, 1);
    }

    let place: &Place = yard.place(walker);

    assert!(place.at[0] > 1.5, "{place:?}");
}

#[test]
fn one_who_is_led_to_a_place_that_is_said_lets_go_of_the_rope() {
    let (mut yard, _, walker) = on_the_rope(2.0);

    let to = yard.at(walker) - DVec3::X * 0.01;

    yard.world.entity_mut(walker).insert(Ushered {
        to,
        through: false,
        leaves_at: None,
    });
    yard.walks(walker, STILL, 1);

    assert_eq!(metres_held(&yard, walker), None);
}
