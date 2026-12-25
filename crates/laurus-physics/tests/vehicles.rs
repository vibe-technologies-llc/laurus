use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_physics::{
    Body, Cast, Driving, Form, Forms, Moving, ROLLING_RESISTANCE, Rolling, Solid, Vehicle, Wheel,
    sliding_share, wheels_of,
};
use laurus_scene::{Place, Terrain};

use crate::yard::{A_SECOND, Yard, at, slab};

const FALLS: f64 = 9.81;
const KILOGRAMS: f32 = 1200.0;
const HUB_BELOW: f64 = 0.25;
const ACROSS: f64 = 0.8;
const ALONG: f64 = 1.3;

fn wheel(steers: bool, drives: bool) -> Wheel {
    Wheel {
        steers,
        drives,
        held_by_hand: !steers,
        ..Wheel::default()
    }
}

pub fn plain_car(yard: &mut Yard, place: Place, vehicle: Vehicle, drives_ahead: bool) -> Entity {
    let car = yard.put((
        place,
        slab([1.7, 0.5, 4.0]),
        Body {
            kilograms: Some(KILOGRAMS),
            ..Body::default()
        },
        vehicle,
        Driving::default(),
    ));

    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let ahead = z < 0.0;

        yard.put_in(
            car,
            (
                at([x * ACROSS, -HUB_BELOW, z * ALONG]),
                wheel(ahead, ahead == drives_ahead),
            ),
        );
    }

    car
}

fn heavy_ahead(yard: &mut Yard, car: Entity) {
    yard.put_in(car, (at([0.0, 0.2, -1.5]), slab([0.9, 0.6, 0.8])));
}

fn drives(yard: &mut Yard, car: Entity, steps: usize, asks: impl Fn(&mut Driving)) {
    for _ in 0..steps {
        asks(&mut yard.world.get_mut::<Driving>(car).expect("it drives"));
        yard.steps(1);
    }
}

fn driving(yard: &Yard, car: Entity) -> Driving {
    *yard.world.get::<Driving>(car).expect("it drives")
}

fn moving(yard: &Yard, car: Entity) -> Moving {
    *yard.world.get::<Moving>(car).expect("it moves")
}

fn ride_height() -> f64 {
    let sags = f64::from(KILOGRAMS) * FALLS / (4.0 * f64::from(Wheel::default().stiffness));

    f64::from(Wheel::default().radius) + HUB_BELOW - sags
}

fn top_speed(vehicle: &Vehicle, radius: f64) -> f64 {
    let pushes = |gear: i32, speed: f64| {
        let ratio = vehicle.ratio_of(gear);
        let rpm = speed / radius * ratio * 60.0 / std::f64::consts::TAU;

        vehicle.torque_at(rpm) * ratio / radius
            - f64::from(vehicle.drag) * speed * speed
            - ROLLING_RESISTANCE * f64::from(KILOGRAMS) * FALLS
    };
    let shifts_at = |gear: i32| {
        let rpm = f64::from(vehicle.redline) - 0.05 * f64::from(vehicle.redline - vehicle.idle);

        rpm / vehicle.ratio_of(gear) / 60.0 * std::f64::consts::TAU * radius
    };

    for gear in 1..=vehicle.gears() {
        let top = shifts_at(gear);

        if gear < vehicle.gears() && pushes(gear, top) > 0.0 {
            continue;
        }

        let (mut slow, mut fast) = (0.0, top);

        for _ in 0..60 {
            let middle = 0.5 * (slow + fast);

            if pushes(gear, middle) > 0.0 {
                slow = middle;
            } else {
                fast = middle;
            }
        }

        return slow;
    }

    0.0
}

#[test]
fn a_car_at_rest_settles_on_its_springs_to_its_ride_height_and_stays() {
    let mut yard = Yard::with_ground();

    let car = plain_car(&mut yard, at([0.0, 0.7, 0.0]), Vehicle::default(), false);

    yard.steps(A_SECOND * 4);

    let settled = yard.at(car);

    yard.steps(A_SECOND);

    let stays = yard.at(car);

    assert!(
        (settled.y - ride_height()).abs() < 0.005,
        "{settled} {}",
        ride_height()
    );
    assert!(settled.with_y(0.0).length() < 0.01, "{settled}");
    assert!((stays - settled).length() < 1e-3, "{settled} {stays}");
    assert_eq!(driving(&yard, car).touching, 4);
}

#[test]
fn a_car_held_by_its_handbrake_stays_on_a_slope_and_rolls_down_without_it() {
    let rolled = |held: bool| {
        let mut yard = Yard::empty();
        let slope = Place {
            pitch: 10.0,
            ..at([0.0, 0.0, 0.0])
        };
        let up = slope.turned() * Vec3::Y;
        let above = up.as_dvec3() * (0.5 + ride_height() + 0.02);

        yard.put((slope.clone(), slab([30.0, 1.0, 120.0])));

        let car = plain_car(
            &mut yard,
            Place {
                at: above.to_array(),
                ..slope
            },
            Vehicle::default(),
            false,
        );

        yard.world
            .get_mut::<Driving>(car)
            .expect("it drives")
            .handbrake = held;
        yard.steps(A_SECOND * 2);

        let settled = yard.at(car);

        yard.steps(A_SECOND * 3);

        (yard.at(car) - settled).length()
    };

    let held = rolled(true);
    let free = rolled(false);

    assert!(held < 0.01, "{held}");
    assert!(free > 1.0, "{free}");
}

#[test]
fn full_throttle_goes_through_the_gears_to_the_speed_its_drag_and_power_allow() {
    let mut yard = Yard::empty();
    let vehicle = Vehicle {
        drag: 2.0,
        ..Vehicle::default()
    };
    let expected = top_speed(&vehicle, f64::from(Wheel::default().radius));

    yard.put((at([0.0, -0.5, -2900.0]), slab([20.0, 1.0, 6000.0])));

    let car = plain_car(&mut yard, at([0.0, ride_height(), 0.0]), vehicle, false);
    let mut highest = 0;

    for _ in 0..40 {
        drives(&mut yard, car, A_SECOND, |driving| driving.throttle = 1.0);
        highest = highest.max(driving(&yard, car).gear);
    }

    let speed = f64::from(driving(&yard, car).speed);

    assert!(highest >= 3, "{highest}");
    assert!(
        (speed - expected).abs() < 0.03 * expected,
        "{speed} {expected}"
    );
    assert!(yard.at(car).x.abs() < 0.5, "{}", yard.at(car));
}

#[test]
fn braking_hard_stops_a_car_in_the_distance_its_grip_foretells() {
    let mut yard = Yard::empty();
    let vehicle = Vehicle {
        brakes: 5000.0,
        drag: 0.0,
        ..Vehicle::default()
    };
    let speed = 20.0;

    yard.put((at([0.0, -0.5, -40.0]), slab([20.0, 1.0, 200.0])));

    let car = plain_car(&mut yard, at([0.0, ride_height(), 0.0]), vehicle, false);

    yard.steps(A_SECOND);
    yard.world
        .get_mut::<Moving>(car)
        .expect("it moves")
        .velocity = Vec3::new(0.0, 0.0, -speed);

    let from = yard.at(car);

    drives(&mut yard, car, A_SECOND * 6, |driving| driving.brake = 1.0);

    let went = from.z - yard.at(car).z;
    let foretold = f64::from(speed * speed) / (2.0 * FALLS * sliding_share());

    assert!(moving(&yard, car).velocity.length() < 0.05);
    assert!(
        (went - foretold).abs() < 0.06 * foretold,
        "{went} {foretold}"
    );
}

#[test]
fn a_car_steered_alike_turns_wider_the_faster_it_goes_and_slides_past_its_grip() {
    let turns_on = |speed: f32| {
        let mut yard = Yard::empty();

        yard.put((at([0.0, -0.5, 0.0]), slab([600.0, 1.0, 600.0])));

        let car = plain_car(
            &mut yard,
            at([0.0, ride_height() + 0.05, 200.0]),
            Vehicle::default(),
            true,
        );

        heavy_ahead(&mut yard, car);

        let keeps = move |driving: &mut Driving| {
            driving.throttle = ((speed - driving.speed) * 0.5).clamp(0.0, 1.0);
        };

        drives(&mut yard, car, A_SECOND * 8, keeps);
        drives(&mut yard, car, A_SECOND * 6, |driving| {
            keeps(driving);
            driving.steer = 0.6;
        });

        let mut radii = Vec::new();

        for _ in 0..A_SECOND * 2 {
            drives(&mut yard, car, 1, |driving| {
                keeps(driving);
                driving.steer = 0.6;
            });

            let moves = moving(&yard, car);

            radii.push(f64::from(
                moves.velocity.with_y(0.0).length() / moves.spin.y.abs(),
            ));
        }

        let speed = f64::from(moving(&yard, car).velocity.length());

        (radii.iter().sum::<f64>() / radii.len() as f64, speed)
    };

    let turned = [4.0, 8.0, 12.0, 16.0].map(turns_on);
    let steered = (0.6 * f64::from(Vehicle::default().steers)).to_radians();
    let tightest = 2.0 * ALONG / steered.tan();

    for pair in turned.windows(2) {
        assert!(pair[1].0 > pair[0].0, "{turned:?}");
    }

    let (slow, _) = turned[0];
    let (fast, speed) = turned[3];

    assert!(
        (slow - tightest).abs() < 0.2 * tightest,
        "{slow} {tightest}"
    );
    assert!(speed * speed / fast < 1.05 * FALLS, "{fast} {speed}");
    assert!(fast > 2.0 * tightest, "{fast} {tightest}");
}

#[test]
fn a_car_drives_up_a_step_and_on_without_snagging_or_sinking() {
    let mut yard = Yard::empty();

    yard.put((at([0.0, -0.5, -40.0]), slab([20.0, 1.0, 120.0])));
    yard.put((at([0.0, 0.05, -30.0]), slab([10.0, 0.1, 20.0])));

    let car = plain_car(
        &mut yard,
        at([0.0, ride_height(), 0.0]),
        Vehicle::default(),
        false,
    );
    let mut lowest = f64::MAX;

    for _ in 0..A_SECOND * 8 {
        drives(&mut yard, car, 1, |driving| {
            driving.throttle = ((8.0 - driving.speed) * 0.5).clamp(0.0, 1.0);
        });

        let z = yard.at(car).z;
        let under = if (-40.0..-20.0).contains(&z) {
            0.1
        } else {
            0.0
        };

        lowest = lowest.min(yard.at(car).y - under);
    }

    let place = yard.place(car).clone();

    assert!(yard.at(car).z < -45.0, "{}", yard.at(car));
    assert!(lowest > ride_height() - 0.1, "{lowest}");
    assert!(
        place.pitch.abs() < 3.0 && place.roll.abs() < 3.0,
        "{place:?}"
    );
}

#[test]
fn a_car_drives_over_the_hills_of_a_terrain_and_follows_them() {
    const AROUND: f64 = 256.0;
    const RISES: f64 = 6.0;
    const SAMPLES: usize = 129;

    let height = |at: f64| 0.5 + 0.5 * (at * 0.08).sin();
    let mut yard = Yard::empty();

    let hills = Form::ground(SAMPLES, SAMPLES, |_, z| {
        height(z as f64 / (SAMPLES - 1) as f64 * AROUND - AROUND / 2.0)
    })
    .expect("a ground");

    yard.world
        .resource_mut::<Forms>()
        .keep("hills".to_owned(), Cast::Mesh, hills);
    yard.put((
        at([0.0; 3]),
        Terrain {
            heights: "hills".to_owned(),
            across: AROUND as f32,
            rises: RISES as f32,
            ..Terrain::default()
        },
        Solid {
            shape: "mesh".to_owned(),
            ..Solid::default()
        },
    ));

    let ground = |z: f64| height(z) * RISES;
    let car = plain_car(
        &mut yard,
        at([0.0, ground(0.0) + ride_height() + 0.1, 0.0]),
        Vehicle::default(),
        false,
    );
    let mut above = [f64::MAX, f64::MIN];

    for _ in 0..A_SECOND * 12 {
        drives(&mut yard, car, 1, |driving| {
            driving.throttle = ((10.0 - driving.speed) * 0.5).clamp(0.0, 1.0);
        });

        let stands: DVec3 = yard.at(car);
        let over = stands.y - ground(stands.z);

        above = [above[0].min(over), above[1].max(over)];
    }

    assert!(yard.at(car).z < -60.0, "{}", yard.at(car));
    assert!(above[0] > 0.2 && above[1] < 0.9, "{above:?}");
}

fn each_wheel(yard: &Yard, car: Entity) -> Vec<Rolling> {
    wheels_of(&yard.world, car)
        .into_iter()
        .map(|(_, rolling)| rolling)
        .collect()
}

#[test]
fn each_wheel_of_a_standing_car_says_what_it_stands_on_and_carries() {
    let mut yard = Yard::empty();

    let floor = yard.put((at([0.0, -0.5, 0.0]), slab([100.0, 1.0, 100.0])));
    let car = plain_car(&mut yard, at([0.0, 0.7, 0.0]), Vehicle::default(), false);

    yard.steps(A_SECOND * 4);

    let wheels = each_wheel(&yard, car);
    let carried: f64 = wheels.iter().map(|wheel| wheel.load).sum();

    assert_eq!(wheels.len(), 4);
    assert!(
        (carried - f64::from(KILOGRAMS) * FALLS).abs() < 200.0,
        "{carried}"
    );

    for wheel in &wheels {
        assert!(wheel.touches);
        assert_eq!(wheel.stands_on, Some(floor));
        assert!(wheel.met_at.y.abs() < 0.05, "{:?}", wheel.met_at);
        assert!(wheel.slides_along.abs() < 0.05 && wheel.slides_across.abs() < 0.05);
    }

    let ahead: Vec<bool> = wheels.iter().map(|wheel| wheel.met_at.z < 0.0).collect();
    let left: Vec<bool> = wheels.iter().map(|wheel| wheel.met_at.x < 0.0).collect();

    assert_eq!(ahead, [true, true, false, false]);
    assert_eq!(left, [true, false, true, false]);
}

#[test]
fn a_wheel_in_the_air_says_only_that_it_does_not_touch() {
    let mut yard = Yard::empty();

    let car = plain_car(&mut yard, at([0.0, 20.0, 0.0]), Vehicle::default(), false);

    yard.steps(A_SECOND / 2);

    for wheel in each_wheel(&yard, car) {
        assert!(!wheel.touches);
        assert_eq!(wheel.stands_on, None);
        assert_eq!(
            (wheel.load, wheel.slides_along, wheel.slides_across),
            (0.0, 0.0, 0.0)
        );
    }
}

#[test]
fn a_car_braked_hard_slides_along_and_one_thrown_sideways_slides_across() {
    let mut yard = Yard::with_ground();

    let car = plain_car(
        &mut yard,
        at([0.0, ride_height(), 0.0]),
        Vehicle::default(),
        false,
    );

    yard.steps(A_SECOND);
    yard.world
        .get_mut::<Moving>(car)
        .expect("it moves")
        .velocity = Vec3::new(0.0, 0.0, -20.0);
    drives(&mut yard, car, A_SECOND / 4, |driving| {
        driving.brake = 1.0;
        driving.handbrake = true;
    });

    let braked = each_wheel(&yard, car);

    assert!(
        braked.iter().any(|wheel| wheel.slides_along > 3.0),
        "{braked:?}"
    );

    yard.world
        .get_mut::<Moving>(car)
        .expect("it moves")
        .velocity = Vec3::new(6.0, 0.0, 0.0);
    yard.steps(2);

    for wheel in each_wheel(&yard, car) {
        assert!(wheel.slides_across > 2.0, "{wheel:?}");
    }

    yard.world
        .get_mut::<Moving>(car)
        .expect("it moves")
        .velocity = Vec3::new(-6.0, 0.0, 0.0);
    yard.steps(2);

    for wheel in each_wheel(&yard, car) {
        assert!(wheel.slides_across < -2.0, "{wheel:?}");
    }
}

#[test]
fn a_car_carried_on_what_moves_stands_on_it_without_sliding() {
    let mut yard = Yard::empty();

    let deck = yard.put((
        at([0.0, -0.5, 0.0]),
        slab([100.0, 1.0, 100.0]),
        Body::default().led(),
    ));
    let car = plain_car(
        &mut yard,
        at([0.0, ride_height(), 0.0]),
        Vehicle::default(),
        false,
    );

    yard.steps(A_SECOND * 2);

    for step in 1..=A_SECOND * 3 {
        yard.world.get_mut::<Place>(deck).expect("placed").at[0] =
            f64::from(step as u32) / A_SECOND as f64;
        yard.steps(1);
    }

    for wheel in each_wheel(&yard, car) {
        assert_eq!(wheel.stands_on, Some(deck));
        assert!(wheel.slides_across.abs() < 0.1, "{wheel:?}");
    }
}
