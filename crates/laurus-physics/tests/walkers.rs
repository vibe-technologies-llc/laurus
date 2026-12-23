use glam::{DVec3, Vec3};
use laurus_physics::{
    Body, Cast, Form, Forms, Solid, Touches, Walker, Walking, ground_under, who_walks,
};
use laurus_scene::{Place, Terrain};

use crate::yard::{A_SECOND, Yard, at, slab};

const ABOVE_THE_GROUND: f64 = 0.03;

fn walks(yard: &mut Yard, walker: bevy_ecs::entity::Entity, wanted: Vec3, steps: usize) {
    for _ in 0..steps {
        if let Some(mut walking) = yard.world.get_mut::<Walking>(walker) {
            walking.wanted = wanted;
        }

        yard.steps(1);
    }
}

#[test]
fn a_walker_lands_walks_and_stops_before_a_wall() {
    let mut yard = Yard::with_ground();

    yard.put((at([3.0, 1.0, 0.0]), slab([1.0, 3.0, 10.0])));

    let walker = yard.put((at([0.0, 1.0, 0.0]), Walker::default()));

    walks(&mut yard, walker, Vec3::ZERO, A_SECOND);

    let landed = yard.at(walker);

    assert!((0.0..ABOVE_THE_GROUND).contains(&landed.y), "{landed}");
    assert!(yard.world.get::<Walking>(walker).expect("it walks").stands);

    walks(&mut yard, walker, Vec3::new(1.5, 0.0, 0.0), A_SECOND);

    let walked = yard.at(walker);

    assert!((1.3..1.5).contains(&walked.x), "{walked}");

    walks(&mut yard, walker, Vec3::new(1.5, 0.0, 1.0), A_SECOND * 3);

    let stopped = yard.at(walker);

    assert!((2.2..2.25).contains(&stopped.x), "{stopped}");
    assert!(stopped.z > 2.0, "it slides along the wall: {stopped}");
}

#[test]
fn a_walker_climbs_steps_it_can_and_no_higher_ones() {
    let climbed = |rise: f64| {
        let mut yard = Yard::with_ground();

        for step in 0..5 {
            let height = rise * f64::from(step + 1);

            yard.put((
                at([1.0 + 0.4 * f64::from(step) + 5.0, height / 2.0, 0.0]),
                slab([10.0, height, 4.0]),
            ));
        }

        let walker = yard.put((at([0.0; 3]), Walker::default()));

        walks(&mut yard, walker, Vec3::new(1.5, 0.0, 0.0), A_SECOND * 4);
        yard.at(walker)
    };

    let (stairs, ledge) = (climbed(0.18), climbed(0.6));

    assert!((0.9..0.95).contains(&stairs.y), "{stairs}");
    assert!(stairs.x > 4.0, "{stairs}");
    assert!(ledge.y < ABOVE_THE_GROUND, "{ledge}");
}

#[test]
fn a_walker_goes_up_a_slope_it_can_and_slides_off_a_steeper_one() {
    let went_up = |roll: f32| {
        let mut yard = Yard::with_ground();

        yard.put((
            Place {
                at: [3.0, 0.0, 0.0],
                roll,
                ..Place::default()
            },
            slab([8.0, 0.2, 4.0]),
        ));

        let walker = yard.put((at([0.0; 3]), Walker::default()));

        walks(&mut yard, walker, Vec3::new(1.5, 0.0, 0.0), A_SECOND * 4);
        yard.at(walker).y
    };

    let (ramp, cliff) = (went_up(-25.0), went_up(-70.0));

    assert!(ramp > 1.0, "{ramp}");
    assert!(cliff < 0.3, "{cliff}");
}

#[test]
fn a_walker_leaps_as_high_as_it_was_told_and_comes_down() {
    let mut yard = Yard::with_ground();

    let walker = yard.put((at([0.0; 3]), Walker::default()));

    yard.steps(A_SECOND / 2);
    yard.world
        .get_mut::<Walking>(walker)
        .expect("it walks")
        .leaps = (2.0_f32 * 9.81 * 0.5).sqrt();

    let highest = (0..A_SECOND)
        .map(|_| {
            yard.steps(1);
            yard.at(walker).y
        })
        .fold(0.0, f64::max);

    assert!((highest - 0.5).abs() < 0.08, "{highest}");
    assert!(yard.at(walker).y < ABOVE_THE_GROUND);
}

#[test]
fn a_walker_shoves_what_is_loose_and_tells_what_it_walks_into() {
    let mut yard = Yard::with_ground();

    let gate = yard.put((
        at([1.0, 1.0, 0.0]),
        Solid {
            lets_through: true,
            ..slab([0.2, 2.0, 2.0])
        },
    ));
    let crate_ = yard.put((
        at([3.0, 0.25, 0.0]),
        slab([0.5; 3]),
        Body {
            kilograms: Some(10.0),
            ..Body::default()
        },
    ));
    let walker = yard.put((at([0.0; 3]), Walker::default()));

    let mut met_the_gate = false;

    for _ in 0..A_SECOND * 4 {
        walks(&mut yard, walker, Vec3::new(1.5, 0.0, 0.0), 1);
        met_the_gate |= yard
            .world
            .resource::<Touches>()
            .began
            .iter()
            .any(|pair| pair.contains(&gate) && pair.contains(&walker));
    }

    assert!(met_the_gate);
    assert!(yard.at(crate_).x > 3.5, "{}", yard.at(crate_));
}

#[test]
fn a_walker_is_carried_by_what_it_stands_on() {
    let mut yard = Yard::with_ground();

    let lift = yard.put((
        at([0.0, 1.0, 0.0]),
        slab([3.0, 0.2, 3.0]),
        Body {
            moves: "led".to_owned(),
            ..Body::default()
        },
    ));
    let walker = yard.put((at([0.0, 1.12, 0.0]), Walker::default()));

    yard.steps(A_SECOND / 2);

    for _ in 0..A_SECOND * 2 {
        let mut place = yard.world.get_mut::<Place>(lift).expect("placed");

        place.at[0] += 1.0 / A_SECOND as f64;
        place.at[1] += 0.5 / A_SECOND as f64;
        yard.steps(1);
    }

    let carried = yard.at(walker);

    assert!(
        (carried - DVec3::new(2.0, 2.1, 0.0)).length() < 0.15,
        "{carried}"
    );
}

#[test]
fn a_walker_stands_on_every_shape_there_is() {
    for (shape, height) in [
        ("box", 1.0),
        ("cylinder", 1.0),
        ("ball", 2.0),
        ("capsule", 2.0),
    ] {
        let mut yard = Yard::empty();

        yard.put((
            at([0.0; 3]),
            Solid {
                shape: shape.to_owned(),
                size: [2.0 * height, 2.0 * height, 2.0 * height],
                ..Solid::default()
            },
        ));

        let walker = yard.put((at([0.0, height, 0.0]), Walker::default()));

        yard.steps(A_SECOND);

        let stands = yard.at(walker);

        assert!(
            (stands.y - height - 0.01).abs() < 0.001,
            "{shape}: {stands}"
        );
    }
}

#[test]
fn a_walker_stands_on_a_terrain_and_follows_its_hills() {
    const ACROSS: f64 = 64.0;
    const RISES: f64 = 8.0;
    const SAMPLES: usize = 65;

    let height = |at: f64| 0.5 + 0.5 * (at * 0.3).sin();
    let mut yard = Yard::empty();

    let hills = Form::ground(SAMPLES, SAMPLES, |x, _| {
        height(x as f64 / (SAMPLES - 1) as f64 * ACROSS - ACROSS / 2.0)
    })
    .expect("a ground");

    yard.world
        .resource_mut::<Forms>()
        .keep("hills".to_owned(), Cast::Mesh, hills);
    yard.put((
        at([0.0; 3]),
        Terrain {
            heights: "hills".to_owned(),
            across: ACROSS as f32,
            rises: RISES as f32,
            ..Terrain::default()
        },
        Solid {
            shape: "mesh".to_owned(),
            ..Solid::default()
        },
    ));

    let walker = yard.put((at([0.0, 6.0, 0.0]), Walker::default()));

    walks(&mut yard, walker, Vec3::ZERO, A_SECOND);

    for _ in 0..8 {
        walks(&mut yard, walker, Vec3::X * 2.0, A_SECOND / 2);

        let walked = yard.at(walker);
        let above = walked.y - height(walked.x) * RISES;

        assert!((-0.05..0.2).contains(&above), "{walked}: {above}");
        assert!(yard.world.get::<Walking>(walker).expect("it walks").stands);
    }

    assert!(yard.at(walker).x > 6.0);
}

#[test]
fn a_walker_pinched_between_two_faces_that_look_at_each_other_stays_somewhere() {
    let mut yard = Yard::with_ground();

    yard.put((
        Place {
            roll: 25.0,
            ..at([-6.0, 0.0, 0.0])
        },
        slab([8.0, 0.2, 4.0]),
    ));

    let walker = yard.put((at([-8.1, 0.02, 0.0]), Walker::default()));

    for _ in 0..A_SECOND {
        yard.steps(1);

        assert!(yard.at(walker).is_finite());
    }
}

#[test]
fn the_ground_under_a_foot_is_nothing_of_its_own_nor_what_its_walker_passes() {
    let mut yard = Yard::with_ground();

    let walker = yard.put((
        at([0.0, 0.0, 0.0]),
        Walker {
            passes: "ghosts".to_owned(),
            ..Walker::default()
        },
    ));
    let model = yard.put_in(walker, at([0.0; 3]));

    yard.put_in(model, (at([0.0, 0.3, 0.0]), slab([0.2; 3])));
    yard.put((at([1.0, 0.0, 0.0]), Walker::default()));
    yard.put((
        at([2.0, 0.1, 0.0]),
        Solid {
            layer: "ghosts".to_owned(),
            ..slab([0.2; 3])
        },
    ));
    yard.put((at([3.0, 0.1, 0.0]), slab([0.2; 3])));
    yard.put((at([4.0, 1.0, 0.0]), slab([0.2, 2.0, 0.2])));
    yard.steps(1);

    let under =
        |x: f64| ground_under(&yard.world, model, DVec3::new(x, 0.9, 0.0), 2.0).map(|met| met.at.y);

    for (x, wanted) in [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (3.0, 0.2)] {
        let found = under(x).expect("ground");

        assert!((found - wanted).abs() < 1e-6, "{x} {found}");
    }

    assert_eq!(under(4.0), None);
    assert_eq!(who_walks(&yard.world, model), Some(walker));
}

#[test]
fn how_long_they_take_to_gather_pace_and_to_lose_it_is_theirs_to_say() {
    let paces = |gathers: f32| {
        let mut yard = Yard::with_ground();

        let walker = yard.put((
            at([0.0; 3]),
            Walker {
                gathers,
                ..Walker::default()
            },
        ));

        yard.walks(walker, [2.0, 0.0, 0.0], A_SECOND / 10);

        let gathered = yard.goes(walker).x;

        yard.walks(walker, [2.0, 0.0, 0.0], A_SECOND * 3);

        let in_time = yard.goes(walker).x;

        yard.walks(walker, [0.0; 3], A_SECOND / 10);

        [gathered, in_time, yard.goes(walker).x]
    };

    let [as_ever, slowly, at_once] = [Walker::default().gathers, 0.4, 0.0].map(paces);

    assert!((1.2..1.9).contains(&as_ever[0]), "{as_ever:?}");
    assert!((0.2..0.7).contains(&slowly[0]), "{slowly:?}");
    assert!((1.3..1.8).contains(&slowly[2]), "{slowly:?}");
    assert!(at_once[0] > 1.99 && at_once[2] < 0.01, "{at_once:?}");

    for paces in [as_ever, slowly, at_once] {
        assert!((paces[1] - 2.0).abs() < 0.01, "{paces:?}");
    }
}
