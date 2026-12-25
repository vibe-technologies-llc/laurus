use std::time::{Duration, Instant};

use bevy_ecs::entity::Entity;
use laurus_physics::{Body, SECONDS_A_LOAD_IS_AVERAGED_OVER, Weighing, carries, gives_way_under};
use laurus_scene::{Clock, Flat, Place, Whole};

use crate::{
    vehicles::plain_car,
    yard::{A_SECOND, Yard, at, slab},
};

const WITHIN: f64 = 0.03;
const SETTLES: usize = 3 * A_SECOND;

fn weighing(kilograms: f32) -> Body {
    Body {
        kilograms: Some(kilograms),
        ..Body::default()
    }
}

fn led() -> Body {
    Body {
        moves: "led".to_owned(),
        ..Body::default()
    }
}

fn weighed(yard: &mut Yard, entity: Entity) -> f64 {
    carries(&mut yard.world, entity).expect("it has a solid")
}

fn is_near(found: f64, expected: f64) -> bool {
    (found - expected).abs() <= expected.abs() * WITHIN + 0.05
}

fn crate_on(yard: &mut Yard, at_height: [f64; 3], kilograms: f32) -> Entity {
    yard.put((at(at_height), slab([0.5; 3]), weighing(kilograms)))
}

fn plate(yard: &mut Yard) -> Entity {
    yard.put((at([0.0, 0.1, 0.0]), slab([4.0, 0.2, 4.0])))
}

#[test]
fn a_plate_tells_the_crate_on_it_a_quarter_second_after_it_is_set_down() {
    let mut yard = Yard::empty();

    let plate = plate(&mut yard);

    yard.steps(1);

    assert_eq!(weighed(&mut yard, plate), 0.0);

    crate_on(&mut yard, [0.0, 0.451, 0.0], 20.0);
    yard.steps(A_SECOND / 2);

    let found = weighed(&mut yard, plate);

    assert!(is_near(found, 20.0), "{found}");
}

#[test]
fn a_stack_of_ten_and_a_heap_are_told_through_what_lies_on_the_thing() {
    let mut yard = Yard::empty();

    let plate = plate(&mut yard);

    for nth in 0..10 {
        crate_on(&mut yard, [-1.0, 0.45 + 0.5 * f64::from(nth), 0.0], 10.0);
    }

    for [x, y, z] in [
        [0.6, 0.45, 0.0],
        [1.15, 0.45, 0.0],
        [0.6, 0.45, 0.55],
        [1.15, 0.45, 0.55],
        [0.9, 0.96, 0.28],
    ] {
        crate_on(&mut yard, [x, y, z], 6.0);
    }

    yard.steps(SETTLES);

    let found = weighed(&mut yard, plate);

    assert!(is_near(found, 130.0), "{found}");
}

#[test]
fn a_plank_over_two_trestles_shares_its_load_between_them() {
    let mut yard = Yard::with_ground();

    let left = yard.put((at([-1.0, 0.25, 0.0]), slab([0.3, 0.5, 0.6])));
    let right = yard.put((at([1.0, 0.25, 0.0]), slab([0.3, 0.5, 0.6])));
    let plank = yard.put((at([0.0, 0.551, 0.0]), slab([2.6, 0.1, 0.6]), weighing(20.0)));

    crate_on(&mut yard, [0.0, 0.86, 0.0], 30.0);
    yard.steps(SETTLES);

    let [left, right, plank] = [left, right, plank].map(|thing| weighed(&mut yard, thing));

    assert!(
        is_near(left, 25.0) && is_near(right, 25.0),
        "{left} {right}"
    );
    assert!(is_near(plank, 30.0), "not its own weight: {plank}");
}

#[test]
fn what_half_rests_elsewhere_counts_by_half_and_what_lies_aslant_by_its_whole() {
    let mut yard = Yard::with_ground();

    let plate = yard.put((at([0.0, 0.1, 0.0]), slab([1.0, 0.2, 1.0])));
    let ramp = yard.put((
        Place {
            at: [6.0, 1.0, 0.0],
            roll: 20.0,
            ..Place::default()
        },
        slab([4.0, 0.2, 2.0]),
    ));
    let other = yard.put((at([1.3, 0.1, 0.0]), slab([1.0, 0.2, 1.0])));

    yard.put((
        at([0.65, 0.351, 0.0]),
        slab([1.0, 0.3, 0.8]),
        weighing(30.0),
    ));
    yard.put((
        Place {
            at: [6.0, 1.42, 0.0],
            roll: 20.0,
            ..Place::default()
        },
        slab([0.6, 0.6, 0.6]),
        weighing(12.0),
    ));
    yard.steps(SETTLES);

    let [plate, other, ramp] = [plate, other, ramp].map(|thing| weighed(&mut yard, thing));

    assert!(
        is_near(plate, 15.0) && is_near(other, 15.0),
        "{plate} {other}"
    );
    assert!(is_near(ramp, 12.0), "{ramp}");
}

#[test]
fn a_walker_is_told_while_it_stands_or_walks_and_at_once_gone_as_it_leaps() {
    let mut yard = Yard::with_ground();

    let plate = yard.put((at([0.0, 0.1, 0.0]), slab([8.0, 0.2, 4.0])));
    let walker = yard.put((at([0.0, 0.25, 0.0]), laurus_physics::Walker::default()));
    let kilograms = f64::from(laurus_physics::Walker::default().kilograms);

    weighed(&mut yard, plate);
    yard.walks(walker, [0.0; 3], A_SECOND);

    let standing = weighed(&mut yard, plate);

    yard.walks(walker, [1.0, 0.0, 0.0], A_SECOND);

    let walking = weighed(&mut yard, plate);

    yard.leaps(walker, 1.0);
    yard.steps(4);

    let leapt = weighed(&mut yard, plate);

    yard.walks(walker, [0.0; 3], 2 * A_SECOND);

    let landed = weighed(&mut yard, plate);

    assert!(is_near(standing, kilograms), "{standing}");
    assert!(is_near(walking, kilograms), "{walking}");
    assert_eq!(leapt, 0.0);
    assert!(is_near(landed, kilograms), "{landed}");
}

#[test]
fn a_walker_on_a_crate_on_a_plate_is_told_of_both() {
    let mut yard = Yard::with_ground();

    let plate = yard.put((at([0.0, 0.1, 0.0]), slab([2.0, 0.2, 2.0])));
    let crate_ = yard.put((at([0.0, 0.451, 0.0]), slab([1.0, 0.5, 1.0]), weighing(40.0)));
    let walker = yard.put((at([0.0, 0.75, 0.0]), laurus_physics::Walker::default()));
    let kilograms = f64::from(laurus_physics::Walker::default().kilograms);

    yard.walks(walker, [0.0; 3], 2 * A_SECOND);

    let [plate, crate_] = [plate, crate_].map(|thing| weighed(&mut yard, thing));

    assert!(is_near(crate_, kilograms), "{crate_}");
    assert!(is_near(plate, 40.0 + kilograms), "{plate}");
}

#[test]
fn a_car_is_told_by_the_ground_under_its_wheels() {
    let mut yard = Yard::empty();

    let road = yard.put((at([0.0, -0.5, 0.0]), slab([20.0, 1.0, 20.0])));

    plain_car(&mut yard, at([0.0, 1.0, 0.0]), Default::default(), true);
    yard.steps(SETTLES);

    let found = weighed(&mut yard, road);

    assert!(is_near(found, 1200.0), "{found}");
}

#[test]
fn what_sleeps_presses_on_and_what_is_taken_out_is_told_at_once() {
    let mut yard = Yard::empty();

    let plate = plate(&mut yard);
    let lower = crate_on(&mut yard, [0.0, 0.451, 0.0], 10.0);
    let upper = crate_on(&mut yard, [0.0, 0.952, 0.0], 10.0);

    weighed(&mut yard, plate);
    yard.steps(10 * A_SECOND);

    let physics = yard.world.resource::<laurus_physics::Physics>();
    let embodied = yard
        .world
        .get::<laurus_physics::Embodied>(lower)
        .expect("a body");

    assert!(physics.is_asleep(embodied), "it sleeps");

    let asleep = weighed(&mut yard, plate);

    yard.world.despawn(upper);
    yard.steps(SETTLES);

    let one = weighed(&mut yard, plate);

    yard.world.despawn(lower);
    yard.steps(1);

    let none = weighed(&mut yard, plate);

    assert!(is_near(asleep, 20.0), "{asleep}");
    assert!(is_near(one, 10.0), "{one}");
    assert_eq!(none, 0.0);
}

#[test]
fn a_thing_first_asked_about_while_all_sleeps_is_told_right_at_once() {
    let mut yard = Yard::empty();

    let plate = plate(&mut yard);

    crate_on(&mut yard, [0.0, 0.451, 0.0], 25.0);
    yard.steps(10 * A_SECOND);

    assert!(yard.world.get::<Weighing>(plate).is_none());

    let found = weighed(&mut yard, plate);

    assert!(is_near(found, 25.0), "{found}");
}

#[test]
fn a_lift_going_evenly_says_what_stands_still_on_it_says() {
    let mut yard = Yard::empty();

    let lift = yard.put((at([0.0, 0.0, 0.0]), slab([2.0, 0.2, 2.0]), led()));

    crate_on(&mut yard, [0.0, 0.351, 0.0], 15.0);
    weighed(&mut yard, lift);
    yard.steps(SETTLES);

    let still = weighed(&mut yard, lift);
    let mut going = 0.0;

    for step in 0..2 * A_SECOND {
        let rises = 0.01 * step as f64;

        yard.world.get_mut::<Place>(lift).expect("a place").at[1] = rises;
        yard.steps(1);
        going = weighed(&mut yard, lift);
    }

    assert!(is_near(still, 15.0), "{still}");
    assert!(is_near(going, 15.0), "{going}");
}

#[test]
fn a_loose_tray_tells_what_rests_on_it_and_not_itself() {
    let mut yard = Yard::with_ground();

    let tray = yard.put((at([0.0, 0.061, 0.0]), slab([1.2, 0.1, 1.2]), weighing(5.0)));

    crate_on(&mut yard, [0.0, 0.37, 0.0], 9.0);
    yard.steps(SETTLES);

    let found = weighed(&mut yard, tray);

    assert!(is_near(found, 9.0), "{found}");
}

#[test]
fn a_flat_scene_is_told_as_the_others_are() {
    let mut yard = Yard::empty();

    yard.put((Whole, Flat::default()));

    let plate = plate(&mut yard);

    crate_on(&mut yard, [0.0, 0.451, 0.0], 10.0);
    crate_on(&mut yard, [0.0, 0.952, 0.0], 10.0);
    weighed(&mut yard, plate);
    yard.steps(SETTLES);

    let found = weighed(&mut yard, plate);

    assert!(is_near(found, 20.0), "{found}");
}

#[test]
fn the_same_is_told_at_thirty_sixty_and_a_hundred_and_forty_four_frames() {
    let told = [30, 60, 144].map(|frames: u32| {
        let mut yard = Yard::empty();

        let plate = plate(&mut yard);

        yard.world.resource_mut::<Clock>().passed = Duration::from_secs(1) / frames;
        crate_on(&mut yard, [0.0, 0.451, 0.0], 20.0);
        crate_on(&mut yard, [0.0, 0.952, 0.0], 20.0);
        weighed(&mut yard, plate);
        yard.steps(3 * frames as usize);

        weighed(&mut yard, plate)
    });

    for found in told {
        assert!(is_near(found, 40.0), "{told:?}");
    }
}

#[test]
fn a_crate_set_down_is_told_over_a_quarter_second_at_any_rate() {
    for frames in [30, 60, 144] {
        let mut yard = Yard::empty();

        let plate = plate(&mut yard);

        yard.world.resource_mut::<Clock>().passed = Duration::from_secs(1) / frames;
        yard.steps(1);
        weighed(&mut yard, plate);
        crate_on(&mut yard, [0.0, 0.4501, 0.0], 20.0);

        let quarter = (f64::from(frames) * SECONDS_A_LOAD_IS_AVERAGED_OVER).ceil() as usize;

        yard.steps(quarter / 2);

        let half_way = weighed(&mut yard, plate);

        yard.steps(quarter);

        let told = weighed(&mut yard, plate);

        assert!(half_way < 14.0, "{frames}: {half_way}");
        assert!(is_near(told, 20.0), "{frames}: {told}");
    }
}

#[test]
fn only_what_is_asked_about_is_weighed() {
    let mut yard = Yard::empty();

    let plate = plate(&mut yard);
    let lower = crate_on(&mut yard, [0.0, 0.451, 0.0], 10.0);

    yard.steps(A_SECOND);

    assert_eq!(yard.world.query::<&Weighing>().iter(&yard.world).count(), 0);

    weighed(&mut yard, plate);
    yard.steps(1);

    assert!(yard.world.get::<Weighing>(plate).is_some());
    assert!(yard.world.get::<Weighing>(lower).is_none());
}

#[test]
fn what_has_no_solid_carries_nothing_that_can_be_told() {
    let mut yard = Yard::with_ground();

    let bare = yard.put(at([0.0; 3]));
    let walker = yard.put((at([3.0, 1.0, 0.0]), laurus_physics::Walker::default()));

    yard.steps(1);

    assert_eq!(carries(&mut yard.world, bare), None);
    assert_eq!(carries(&mut yard.world, walker), None);
}

#[test]
fn a_thing_gives_way_only_to_what_presses_on_it_longer_than_the_average() {
    let mut yard = Yard::empty();

    let plate = plate(&mut yard);

    crate_on(&mut yard, [0.0, 0.451, 0.0], 30.0);

    let gives = |yard: &mut Yard| gives_way_under(&mut yard.world, plate, 25.0);
    let mut steps_till_given = None;

    for step in 1..A_SECOND {
        yard.steps(1);

        if gives(&mut yard).is_some() {
            steps_till_given = Some(step);
            break;
        }
    }

    let load = gives(&mut yard).expect("it gives way");
    let quarter = (A_SECOND as f64 * SECONDS_A_LOAD_IS_AVERAGED_OVER) as usize;

    assert!(steps_till_given.expect("it gives way") > quarter);
    assert!(
        load.at.distance(glam::DVec3::new(0.0, 0.2, 0.0)) < 0.1,
        "{load:?}"
    );
    assert!(load.impulse.y < 0.0);
}

#[test]
fn a_crate_dropped_lightly_does_not_break_what_bears_it() {
    let mut yard = Yard::empty();

    let plate = plate(&mut yard);

    crate_on(&mut yard, [0.0, 0.451, 0.0], 10.0);
    yard.steps(A_SECOND);
    crate_on(&mut yard, [0.0, 1.0, 0.0], 10.0);

    let is_given = (0..2 * A_SECOND).any(|_| {
        yard.steps(1);

        gives_way_under(&mut yard.world, plate, 25.0).is_some()
    });

    assert!(!is_given);
}

#[test]
fn what_it_costs_to_weigh_what_stands_on_a_hundred_bodies() {
    let mut yard = Yard::empty();

    let floor = yard.put((at([0.0, -0.5, 0.0]), slab([20.0, 1.0, 20.0])));

    for nth in 0..100 {
        let [x, y, z] = [nth % 5, nth / 25, (nth / 5) % 5].map(f64::from);

        yard.put((
            at([x * 0.51, 0.26 + y * 0.5, z * 0.51]),
            slab([0.5; 3]),
            weighing(1.0),
        ));
    }

    yard.steps(SETTLES);
    weighed(&mut yard, floor);

    let began = Instant::now();

    for _ in 0..1000 {
        carries(&mut yard.world, floor);
    }

    let asking = began.elapsed().as_secs_f64();
    let mut weigher = bevy_ecs::schedule::Schedule::default();

    weigher.add_systems(laurus_physics::loads_are_weighed);

    let began = Instant::now();

    for _ in 0..1000 {
        weigher.run(&mut yard.world);
    }

    let each = began.elapsed().as_secs_f64();

    println!("asking {asking:.3} ms per thousand, , weighing {each:.3} ms a step under 100 bodies");

    assert!(is_near(weighed(&mut yard, floor), 100.0));
}
