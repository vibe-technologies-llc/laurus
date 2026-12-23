use glam::{DVec2, Vec3};
use laurus_physics::{Boat, Body, Driving, Fluid, Screw, Stir, Stirs, Walker};
use laurus_scene::{Point, River, Water};

use crate::yard::{A_SECOND, Yard, at, slab};

const SECONDS_UNTIL_IT_LIES_STILL: usize = 40;
const STEPS_UNTIL_IT_HAS_FALLEN_IN: usize = 36;

fn a_pond() -> Yard {
    let mut yard = Yard::empty();

    let sheet = yard.put((at([0.0; 3]), Water::default()));

    yard.put_in(
        sheet,
        (
            at([0.0, -10.0, 0.0]),
            slab([400.0, 20.0, 400.0]),
            Fluid::default(),
        ),
    );
    yard
}

fn weighing(kilograms: f32) -> Body {
    Body {
        kilograms: Some(kilograms),
        ..Body::default()
    }
}

fn stirs(yard: &Yard) -> Vec<Stir> {
    yard.world
        .resource::<Stirs>()
        .past()
        .last()
        .expect("a step was taken")
        .stirs
        .clone()
}

fn lies_still(yard: &Yard) -> bool {
    yard.world.resource::<Stirs>().lies_still()
}

#[test]
fn a_raft_let_fall_stirs_the_water_and_lets_it_lie_once_it_floats_at_rest() {
    let mut yard = a_pond();

    yard.steps(A_SECOND);

    assert!(lies_still(&yard));

    yard.put((at([3.0, 2.0, -4.0]), slab([2.0, 0.6, 2.0]), weighing(800.0)));
    yard.steps(STEPS_UNTIL_IT_HAS_FALLEN_IN);

    let splashing = stirs(&yard);

    assert!(!lies_still(&yard));
    assert_eq!(splashing.len(), 1);
    assert!(splashing[0].churn > 0.3, "{splashing:?}");

    yard.steps(A_SECOND * SECONDS_UNTIL_IT_LIES_STILL);

    let [floats] = stirs(&yard)[..] else {
        panic!("one raft floats");
    };
    let pushed_aside = f64::from(floats.draught * floats.half.x * floats.half.y) * 4.0 * 0.64;

    assert!(lies_still(&yard));
    assert!((pushed_aside - 0.8).abs() < 0.05, "{pushed_aside}");
    assert_eq!(floats.churn, 0.0);
    assert!(DVec2::new(floats.at.x - 3.0, floats.at.z + 4.0).length() < 0.2);
}

#[test]
fn a_swimmer_stirs_the_water_where_it_is_and_only_while_it_goes() {
    let mut yard = a_pond();

    let swimmer = yard.put((at([0.0, -1.3, 0.0]), Walker::default()));

    yard.steps(A_SECOND * SECONDS_UNTIL_IT_LIES_STILL);

    assert!(lies_still(&yard));

    yard.walks(swimmer, [1.5, 0.0, 0.0], A_SECOND * 3);

    let [swims] = stirs(&yard)[..] else {
        panic!("one swims");
    };
    let feet = yard.at(swimmer);

    assert!(!lies_still(&yard));
    assert!(swims.is_round);
    assert!(swims.draught > 0.05, "{swims:?}");
    assert!((swims.at - feet).with_y(0.0).length() < 0.1, "{swims:?}");
}

#[test]
fn a_screw_that_turns_in_the_water_foams_it() {
    let mut yard = a_pond();

    let boat = yard.put((
        at([0.0, 0.2, 0.0]),
        slab([1.8, 0.8, 4.8]),
        weighing(1500.0),
        Boat::default(),
        Driving::default(),
    ));

    yard.put_in(boat, (at([0.0, -0.45, 2.0]), Screw::default()));
    yard.steps(A_SECOND * 2);

    assert_eq!(stirs(&yard).len(), 1);

    for _ in 0..A_SECOND {
        yard.world
            .get_mut::<Driving>(boat)
            .expect("it sails")
            .throttle = 1.0;
        yard.steps(1);
    }

    let foamed: Vec<Stir> = stirs(&yard);

    assert_eq!(foamed.len(), 2);
    assert_eq!(foamed[1].draught, 0.0);
    assert!(foamed[1].churn > 0.9, "{foamed:?}");
}

#[test]
fn nothing_is_stirred_where_no_sheet_would_show_it() {
    let mut yard = Yard::empty();

    yard.put((
        at([0.0, -10.0, 0.0]),
        slab([400.0, 20.0, 400.0]),
        Fluid::default(),
    ));
    yard.put((at([0.0, 0.0, 0.0]), slab([1.0; 3]), weighing(400.0)));
    yard.steps(A_SECOND);

    assert!(stirs(&yard).is_empty());
    assert!(lies_still(&yard));
}

#[test]
fn what_is_kept_of_the_past_is_a_few_seconds_a_tenth_apart_and_begins_anew_as_the_steps_go_back() {
    let mut yard = a_pond();

    yard.put((at([0.0; 3]), slab([1.0; 3]), weighing(400.0)));
    yard.steps(A_SECOND * 20);

    let steps: Vec<u64> = yard
        .world
        .resource::<Stirs>()
        .past()
        .map(|stirred| stirred.step)
        .collect();
    let newest = *steps.last().expect("a step was taken");

    assert!(steps.len() <= 60, "{}", steps.len());
    assert!(newest - steps[0] >= 5 * A_SECOND as u64);
    assert!(steps.windows(2).all(|pair| pair[1] - pair[0] <= 6));

    yard.world.resource_mut::<laurus_scene::Clock>().steps = 100;
    yard.steps(1);

    assert_eq!(yard.world.resource::<Stirs>().past().count(), 1);
}

#[test]
fn a_thing_deep_under_presses_less_than_one_at_the_face() {
    let mut yard = a_pond();

    let ids = [-0.2, -4.0].map(|high| {
        yard.put((
            at([high * 5.0, high, 0.0]),
            slab([1.0; 3]),
            Body {
                gravity: 0.0,
                ..weighing(1000.0)
            },
        ))
    });

    yard.steps(1);

    let pressed = stirs(&yard);
    let [near, deep] = [0, 1].map(|which: usize| {
        let place = Vec3::from(yard.place(ids[which]).at.map(|part| part as f32));

        pressed
            .iter()
            .find(|stir| (stir.at.x as f32 - place.x).abs() < 0.3)
            .map(|stir| stir.draught)
            .expect("both stir")
    });

    assert!(deep < 0.05 * near, "{deep} {near}");
}

#[test]
fn what_is_in_a_river_stirs_it_and_says_how_the_river_runs() {
    const SPEED: f32 = 2.0;

    let mut yard = Yard::empty();

    let river = yard.put((
        at([0.0; 3]),
        River {
            wide: 10.0,
            deep: 3.0,
            speed: SPEED,
            ..River::default()
        },
    ));

    for (rank, along) in [-60.0, 0.0, 60.0].into_iter().enumerate() {
        yard.put_in(river, (at([along, 0.0, 0.0]), Point { rank: rank as i32 }));
    }

    let raft = yard.put((
        at([-40.0, 0.1, 0.0]),
        slab([2.0, 0.6, 2.0]),
        weighing(800.0),
    ));

    yard.steps(A_SECOND * 8);

    let [floats] = stirs(&yard)[..] else {
        panic!("one raft floats");
    };

    assert!(yard.at(raft).x > -34.0);
    assert!((floats.carried.x - SPEED).abs() < 0.1, "{floats:?}");
    assert_eq!(floats.churn, 0.0);
}
