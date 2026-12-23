use glam::{DVec3, Vec3};
use laurus_physics::{
    Body, Cast, Driving, Form, Forms, Gaps, LaidForm, Past, Physics, Solid, Vehicle, Walker,
    ground_under,
};
use laurus_scene::Terrain;

use crate::{
    vehicles::plain_car,
    yard::{A_SECOND, Yard, at, slab},
};

const ACROSS: u32 = 16;
const RISES: f32 = 8.0;
const LIES_AT: f64 = 4.0;
const FLOOR: f64 = 0.0;
const A_HAIR: f64 = 0.03;
const OPEN: std::ops::Range<u32> = 4..12;

fn gaps() -> Gaps {
    let corner = |x: f64, z: f64| {
        let across = f64::from(ACROSS);

        DVec3::new(
            x / across - 0.5,
            LIES_AT / f64::from(RISES),
            z / across - 0.5,
        )
    };

    Gaps {
        cells: OPEN.flat_map(|z| OPEN.map(move |x| [x, z])).collect(),
        corners: vec![corner(4.0, 4.0), corner(4.0, 6.0), corner(6.0, 4.0)],
        triangles: vec![[0, 1, 2]],
    }
}

fn a_cave_under_a_gap() -> Yard {
    let samples = ACROSS as usize + 1;
    let level = |_, _| LIES_AT / f64::from(RISES);

    let whole = Form::ground(samples, samples, level).expect("a ground");
    let left = Form::ground_left_by(samples, samples, level, &gaps()).expect("a ground");

    let mut yard = Yard::empty();

    yard.world
        .resource_mut::<Forms>()
        .keep("hill".to_owned(), Cast::Mesh, whole);
    yard.put((
        at([0.0; 3]),
        Terrain {
            heights: "hill".to_owned(),
            across: ACROSS as f32,
            rises: RISES,
            ..Terrain::default()
        },
        Solid {
            shape: "mesh".to_owned(),
            ..Solid::default()
        },
        LaidForm(Some(left)),
    ));
    yard.put((at([0.0, FLOOR - 0.5, 0.0]), slab([40.0, 1.0, 40.0])));
    yard
}

#[test]
fn a_ray_goes_through_a_gap_in_the_ground_and_meets_what_is_left_beside_its_rim() {
    let mut yard = a_cave_under_a_gap();

    yard.steps(2);

    let met = |x: f64, z: f64| {
        yard.world
            .resource::<Physics>()
            .ray(DVec3::new(x, 20.0, z), Vec3::NEG_Y, 100.0, Past::default())
            .map(|met| (met.at.y * 1e3).round() / 1e3)
    };

    for (x, z, wanted) in [
        (0.0, 0.0, FLOOR),
        (-2.6, -2.6, FLOOR),
        (-3.4, -3.4, LIES_AT),
        (-3.9, -2.2, LIES_AT),
        (-4.1, 0.0, LIES_AT),
        (3.95, 3.95, FLOOR),
        (4.05, 0.0, LIES_AT),
    ] {
        assert_eq!(met(x, z), Some(wanted), "{x} {z}");
    }
}

#[test]
fn what_is_loose_falls_through_a_gap_and_rests_on_what_is_left_of_the_ground() {
    let mut yard = a_cave_under_a_gap();

    let [through, beside, on_the_rim] = [[1.0, 1.0], [-6.0, 0.0], [-3.6, -3.6]]
        .map(|[x, z]| yard.put((at([x, 7.0, z]), slab([0.3; 3]), Body::default())));

    yard.steps(A_SECOND * 4);

    for (body, wanted) in [(through, FLOOR), (beside, LIES_AT), (on_the_rim, LIES_AT)] {
        let rests = yard.at(body).y - 0.15;

        assert!((rests - wanted).abs() < A_HAIR, "{rests} {wanted}");
    }
}

#[test]
fn who_walks_over_the_rim_of_a_gap_falls_through_it_and_walks_on_below() {
    let mut yard = a_cave_under_a_gap();

    let walker = yard.put((at([-6.0, LIES_AT + 0.1, -3.7]), Walker::default()));

    yard.walks(walker, [0.0; 3], A_SECOND);
    yard.walks(walker, [2.0, 0.0, 0.0], A_SECOND * 5 / 4);

    let on_the_rim = yard.at(walker);

    yard.walks(walker, [0.0, 0.0, 2.0], A_SECOND * 3);

    let below = yard.at(walker);
    let under = ground_under(&yard.world, walker, below + DVec3::Y, 3.0).expect("a floor");

    assert!((on_the_rim.y - LIES_AT).abs() < 0.1, "{on_the_rim}");
    assert!((-4.0..-3.0).contains(&on_the_rim.x), "{on_the_rim}");
    assert!((below.y - FLOOR).abs() < 0.1, "{below}");
    assert!((under.at.y - FLOOR).abs() < A_HAIR);
}

#[test]
fn a_car_over_a_gap_falls_through_it_and_drives_on_below_as_one_beside_it_does_above() {
    const LEAST_DRIVEN: f64 = 4.0;

    let mut yard = a_cave_under_a_gap();

    let cars = [[0.0, 2.0], [6.0, 5.5]].map(|[x, z]| {
        plain_car(
            &mut yard,
            at([x, LIES_AT + 0.8, z]),
            Vehicle::default(),
            false,
        )
    });

    yard.steps(A_SECOND * 3);

    let stood = cars.map(|car| yard.at(car));
    let mut drove = stood;

    for _ in 0..A_SECOND * 3 {
        for (car, from) in cars.into_iter().zip(&stood) {
            let is_there = from.z - yard.at(car).z > LEAST_DRIVEN;
            let mut driving = yard.world.get_mut::<Driving>(car).expect("it drives");

            driving.throttle = if is_there { 0.0 } else { 0.5 };
            driving.brake = f32::from(u8::from(is_there));
        }

        yard.steps(1);
        drove = cars.map(|car| yard.at(car));
    }

    let [below, above] = stood.map(|car| car.y);

    assert!(
        (above - below - (LIES_AT - FLOOR)).abs() < 0.05,
        "{stood:?}"
    );

    for (from, to) in stood.into_iter().zip(drove) {
        assert!(from.z - to.z > LEAST_DRIVEN, "{from} {to}");
        assert!((from.y - to.y).abs() < 0.1, "{from} {to}");
    }
}
