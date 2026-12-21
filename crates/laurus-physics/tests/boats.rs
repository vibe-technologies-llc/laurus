use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_physics::{Boat, Body, Driving, Fluid, Moving, Rolling, Rudder, Screw, Vehicle};
use laurus_scene::Place;

use crate::yard::{A_SECOND, Yard, at, slab};

const WATER: f64 = 1000.0;
const HULL: [f64; 3] = [1.8, 0.8, 4.8];
const KILOGRAMS: f64 = 1500.0;
const BELOW: f64 = -0.45;
const ASTERN: f64 = 2.0;
const RUDDER_ASTERN: f64 = 2.5;

fn a_sea() -> Yard {
    let mut yard = Yard::empty();

    yard.put((
        at([0.0, -10.0, 0.0]),
        slab([4000.0, 20.0, 4000.0]),
        Fluid::default(),
    ));
    yard
}

fn draught() -> f64 {
    KILOGRAMS / (WATER * HULL[0] * HULL[2])
}

fn afloat() -> f64 {
    HULL[1] / 2.0 - draught()
}

fn hull(yard: &mut Yard, place: Place, boat: Boat) -> Entity {
    yard.put((
        place,
        slab(HULL),
        Body {
            kilograms: Some(KILOGRAMS as f32),
            ..Body::default()
        },
        boat,
        Driving::default(),
    ))
}

fn a_boat(yard: &mut Yard, boat: Boat) -> Entity {
    let hull = hull(yard, at([0.0, afloat(), 0.0]), boat);

    yard.put_in(hull, (at([0.0, BELOW, ASTERN]), Screw::default()));
    yard.put_in(hull, (at([0.0, BELOW, RUDDER_ASTERN]), Rudder::default()));
    hull
}

fn sails(yard: &mut Yard, boat: Entity, steps: usize, asks: impl Fn(&mut Driving)) {
    for _ in 0..steps {
        asks(&mut yard.world.get_mut::<Driving>(boat).expect("it sails"));
        yard.steps(1);
    }
}

fn sailing(yard: &Yard, boat: Entity) -> Driving {
    *yard.world.get::<Driving>(boat).expect("it sails")
}

fn moving(yard: &Yard, boat: Entity) -> Moving {
    *yard.world.get::<Moving>(boat).expect("it moves")
}

fn sent(yard: &mut Yard, boat: Entity, velocity: [f32; 3]) {
    yard.world
        .get_mut::<Moving>(boat)
        .expect("it moves")
        .velocity = Vec3::from(velocity);
}

fn face() -> f64 {
    let share_under = draught() / HULL[1];

    HULL.iter().product::<f64>().cbrt().powi(2) * share_under
}

fn held_back(times: f64, speed: f64) -> f64 {
    times * WATER * face() * (0.5 * speed + 0.4) * speed
}

fn thrust(screw: &Screw, rpm: f64, speed: f64) -> f64 {
    let [across, advances] = [screw.across, screw.advances].map(f64::from);
    let turns = rpm / 60.0;

    0.45 * WATER * across.powi(3) * turns * (turns * advances - speed)
}

fn where_it_is_even(pushes: impl Fn(f64) -> f64) -> f64 {
    let (mut slow, mut fast) = (0.0, 100.0);

    for _ in 0..60 {
        let middle = 0.5 * (slow + fast);

        if pushes(middle) > 0.0 {
            slow = middle;
        } else {
            fast = middle;
        }
    }

    slow
}

fn top_speed(boat: &Boat) -> f64 {
    where_it_is_even(|speed| {
        thrust(&Screw::default(), f64::from(boat.rpm), speed)
            - held_back(f64::from(boat.drags_ahead), speed)
    })
}

fn circle(rpm: f32, steer: f32) -> (f64, f64) {
    let mut yard = a_sea();

    let boat = a_boat(
        &mut yard,
        Boat {
            rpm,
            ..Boat::default()
        },
    );

    sails(&mut yard, boat, A_SECOND * 25, |driving| {
        driving.throttle = 1.0;
        driving.steer = steer;
    });

    let mut radii = Vec::new();

    for _ in 0..A_SECOND * 5 {
        yard.steps(1);

        let moves = moving(&yard, boat);

        radii.push(f64::from(
            moves.velocity.with_y(0.0).length() / -moves.spin.y,
        ));
    }

    let speed = f64::from(moving(&yard, boat).velocity.with_y(0.0).length());

    (radii.iter().sum::<f64>() / radii.len() as f64, speed)
}

#[test]
fn a_hull_floats_as_deep_as_it_is_heavy_and_falls_asleep() {
    let mut yard = a_sea();

    let boat = a_boat(&mut yard, Boat::default());

    yard.world.get_mut::<Place>(boat).expect("a place").at[1] += 0.3;
    yard.steps(A_SECOND * 20);

    let floats = yard.place(boat).clone();

    assert!((floats.at[1] - afloat()).abs() < 0.01, "{floats:?}");
    assert!(floats.pitch.abs() < 1.0, "{floats:?}");
    assert!(floats.roll.abs() < 1.0, "{floats:?}");
    assert_eq!(moving(&yard, boat), Moving::default());
}

#[test]
fn full_throttle_ends_at_the_speed_where_thrust_and_drag_are_even() {
    let mut yard = a_sea();

    let boat = a_boat(&mut yard, Boat::default());

    sails(&mut yard, boat, A_SECOND * 40, |driving| {
        driving.throttle = 1.0;
    });

    let expected = top_speed(&Boat::default());
    let speed = f64::from(sailing(&yard, boat).speed);
    let runs_at = f64::from(Boat::default().rpm / 60.0 * Screw::default().advances);

    assert!(
        (speed - expected).abs() < 0.04 * expected,
        "{speed} {expected}"
    );
    assert!(speed < runs_at, "{speed} {runs_at}");
    assert!(yard.at(boat).x.abs() < 0.5, "{}", yard.at(boat));
}

#[test]
fn a_screw_pushes_a_boat_that_stands_as_hard_as_its_turns_and_its_width_foretell() {
    let mut yard = a_sea();
    let boat = Boat {
        revs_in: 0.0,
        ..Boat::default()
    };
    let foretold = thrust(&Screw::default(), f64::from(boat.rpm), 0.0);

    let hull = hull(&mut yard, at([0.0, afloat(), 0.0]), boat);
    let screw = yard.put_in(hull, (at([0.0, BELOW, ASTERN]), Screw::default()));

    yard.steps(A_SECOND * 2);
    sails(&mut yard, hull, 1, |driving| driving.throttle = 1.0);

    let pushes = yard.world.get::<Rolling>(screw).expect("it turns").load;

    assert!(
        (pushes - foretold).abs() < 0.02 * foretold,
        "{pushes} {foretold}"
    );
}

#[test]
fn a_screw_out_of_the_water_pushes_nothing_and_half_under_it_half_as_much() {
    let went = |lower: f64| {
        let mut yard = a_sea();

        let boat = hull(&mut yard, at([0.0, afloat(), 0.0]), Boat::default());

        yard.put_in(
            boat,
            (at([0.0, lower - afloat(), ASTERN]), Screw::default()),
        );
        sails(&mut yard, boat, A_SECOND * 2, |driving| {
            driving.throttle = 1.0;
        });

        (-yard.at(boat).z, sailing(&yard, boat))
    };

    let (dry, out) = went(0.2);
    let (half, _) = went(0.0);
    let (whole, under) = went(-0.4);

    assert!(dry.abs() < 1e-3, "{dry}");
    assert!(
        (out.touching, under.touching) == (0, 1),
        "{out:?} {under:?}"
    );
    assert!((half / whole - 0.5).abs() < 0.15, "{half} {whole}");
}

#[test]
fn the_push_of_a_screw_beside_the_middle_turns_the_hull_and_two_go_straight() {
    let turned = |places: &[f64]| {
        let mut yard = a_sea();

        let boat = hull(&mut yard, at([0.0, afloat(), 0.0]), Boat::default());

        for x in places {
            yard.put_in(boat, (at([*x, BELOW, ASTERN]), Screw::default()));
        }

        sails(&mut yard, boat, A_SECOND * 2, |driving| {
            driving.throttle = 1.0;
        });

        yard.place(boat).bearing
    };

    let by_the_left = turned(&[-0.6]);
    let by_both = turned(&[-0.6, 0.6]);

    assert!(by_the_left > 3.0, "{by_the_left}");
    assert!(by_both.abs() < 0.1, "{by_both}");
}

#[test]
fn a_boat_steered_a_little_goes_round_the_circle_its_keel_and_its_rudder_foretell() {
    let mut yard = a_sea();
    let boat = Boat::default();
    let rudder = Rudder::default();
    let steer = 0.15;

    let steered = f64::from(steer * boat.steers).to_radians();
    let aside = f64::from(boat.drags_aside);
    let blade = f64::from(rudder.wide * rudder.high);

    let hull = hull(&mut yard, at([0.0, afloat(), 0.0]), boat);

    for side in [-0.6, 0.6] {
        yard.put_in(hull, (at([side, BELOW, ASTERN]), Screw::default()));
    }

    yard.put_in(hull, (at([0.0, BELOW, RUDDER_ASTERN]), rudder));
    sails(&mut yard, hull, A_SECOND * 60, |driving| {
        driving.throttle = 0.5;
        driving.steer = steer;
    });

    let moves = moving(&yard, hull);
    let speed = f64::from(moves.velocity.with_y(0.0).length());

    let went_round = speed / f64::from(-moves.spin.y);

    let quarter = HULL[2] / 4.0;
    let holds = held_back(aside, speed) / speed;
    let turns = 0.5 * WATER * blade * 3.0 * speed;

    let sways = [holds + turns, KILOGRAMS * speed - turns * RUDDER_ASTERN];
    let yaws = [
        -turns * RUDDER_ASTERN,
        holds * quarter * quarter + turns * RUDDER_ASTERN * RUDDER_ASTERN,
    ];
    let by = [
        -turns * speed * steered,
        turns * speed * steered * RUDDER_ASTERN,
    ];

    let spins = (sways[0] * by[1] - yaws[0] * by[0]) / (sways[0] * yaws[1] - yaws[0] * sways[1]);
    let foretold = speed / spins;

    assert!(
        (went_round - foretold).abs() < 0.1 * foretold,
        "{went_round} {foretold}"
    );
}

#[test]
fn a_boat_turns_the_way_it_is_steered_wider_with_less_rudder_and_much_alike_at_any_speed() {
    let turned = [1.0, 0.6, 0.3].map(|steer| circle(2400.0, steer).0);

    for pair in turned.windows(2) {
        assert!(pair[1] > 1.2 * pair[0], "{turned:?}");
    }

    assert!(turned[0] > HULL[2], "{turned:?}");
    assert!((circle(2400.0, -0.6).0 + turned[1]).abs() < 0.05 * turned[1]);

    let (slowly, slow) = circle(1200.0, 0.6);

    assert!(slow < 4.0, "{slow}");
    assert!(
        (slowly - turned[1]).abs() < 0.2 * turned[1],
        "{slowly} {turned:?}"
    );
}

#[test]
fn an_outboard_turned_whole_turns_the_boat_as_a_rudder_does_and_backs_it_the_other_way() {
    let turned = |throttle: f32, place: f64| {
        let mut yard = a_sea();

        let boat = hull(&mut yard, at([0.0, afloat(), 0.0]), Boat::default());

        yard.put_in(
            boat,
            (
                at([0.0, BELOW, place]),
                Screw {
                    steers: true,
                    ..Screw::default()
                },
            ),
        );
        sails(&mut yard, boat, A_SECOND * 2, |driving| {
            driving.throttle = throttle;
            driving.steer = 0.5;
        });

        yard.place(boat).bearing
    };

    assert!(turned(1.0, 2.4) > 10.0);
    assert!(turned(1.0, -2.4) > 10.0);
    assert!(turned(-1.0, 2.4) < -10.0);
}

#[test]
fn a_rudder_turns_a_boat_that_drifts_and_not_one_that_rests() {
    let turned = |speed: f32| {
        let mut yard = a_sea();

        let boat = a_boat(&mut yard, Boat::default());

        yard.steps(2);
        sent(&mut yard, boat, [0.0, 0.0, -speed]);
        sails(&mut yard, boat, A_SECOND * 3, |driving| {
            driving.steer = 1.0;
        });

        yard.place(boat).bearing
    };

    assert!(turned(0.0).abs() < 1e-3, "{}", turned(0.0));
    assert!(turned(5.0) > 15.0, "{}", turned(5.0));
}

#[test]
fn the_wash_of_a_screw_turns_a_boat_by_its_rudder_before_it_has_any_way_on() {
    let turned = |beside: f64| {
        let mut yard = a_sea();

        let boat = hull(&mut yard, at([0.0, afloat(), 0.0]), Boat::default());

        for side in [-1.0, 1.0] {
            yard.put_in(boat, (at([side * 0.5, BELOW, ASTERN]), Screw::default()));
            yard.put_in(
                boat,
                (
                    at([side * (0.5 + beside), BELOW, RUDDER_ASTERN]),
                    Rudder::default(),
                ),
            );
        }

        sails(&mut yard, boat, A_SECOND, |driving| {
            driving.throttle = 1.0;
            driving.steer = 0.6;
        });

        f64::from(yard.place(boat).bearing)
    };

    let washed = turned(0.0);
    let beside = turned(0.4);

    assert!(washed > 2.0 * beside, "{washed} {beside}");
}

#[test]
fn a_hull_goes_on_ahead_and_is_soon_stopped_sideways() {
    let went = |velocity: [f32; 3]| {
        let mut yard = a_sea();

        let boat = hull(&mut yard, at([0.0, afloat(), 0.0]), Boat::default());

        yard.steps(2);
        sent(&mut yard, boat, velocity);
        yard.steps(A_SECOND * 2);

        yard.at(boat).with_y(0.0).length()
    };

    let foretold = |times: f64| {
        let (mut speed, mut gone) = (3.0, 0.0);

        for _ in 0..2000 {
            speed -= held_back(times, speed) / KILOGRAMS * 1e-3;
            gone += speed * 1e-3;
        }

        gone
    };

    let ahead = went([0.0, 0.0, -3.0]);
    let aside = went([3.0, 0.0, 0.0]);
    let [far, near] = [Boat::default().drags_ahead, Boat::default().drags_aside]
        .map(|times| foretold(f64::from(times)));

    assert!((ahead - far).abs() < 0.05 * far, "{ahead} {far}");
    assert!((aside - near).abs() < 0.2 * near, "{aside} {near}");
    assert!(ahead > 4.0 * aside, "{ahead} {aside}");
}

#[test]
fn a_hull_rights_itself_after_a_push_and_lies_still_again() {
    let mut yard = a_sea();

    let boat = a_boat(&mut yard, Boat::default());

    yard.steps(2);
    yard.world.get_mut::<Moving>(boat).expect("it moves").spin = Vec3::new(0.0, 0.0, 1.5);

    let mut furthest: f32 = 0.0;

    for _ in 0..A_SECOND * 20 {
        yard.steps(1);
        furthest = furthest.max(yard.place(boat).roll.abs());
    }

    assert!((5.0..80.0).contains(&furthest), "{furthest}");
    assert!(yard.place(boat).roll.abs() < 1.0, "{:?}", yard.place(boat));
    assert_eq!(moving(&yard, boat), Moving::default());
}

#[test]
fn a_stream_takes_a_boat_along_from_rest_and_is_taken_off_the_speed_of_one_that_sails_against_it() {
    let goes = |bearing: f32, throttle: f32| {
        let mut yard = Yard::empty();

        yard.put((
            Place {
                bearing,
                ..at([0.0, -10.0, 0.0])
            },
            slab([4000.0, 20.0, 4000.0]),
            Fluid {
                speed: 2.0,
                ..Fluid::default()
            },
        ));

        let boat = a_boat(&mut yard, Boat::default());

        sails(&mut yard, boat, A_SECOND * 40, |driving| {
            driving.throttle = throttle;
        });

        moving(&yard, boat).velocity.as_dvec3()
    };

    let drifts = goes(90.0, 0.0);
    let against = goes(180.0, 1.0);
    let foretold = 2.0 - top_speed(&Boat::default());

    assert!((drifts - DVec3::X * 2.0).length() < 0.1, "{drifts}");
    assert!(
        (against.z - foretold).abs() < 0.05 * foretold.abs(),
        "{against} {foretold}"
    );
}

#[test]
fn a_body_that_is_a_vehicle_as_well_is_no_boat() {
    let went = |is_a_vehicle: bool| {
        let mut yard = a_sea();

        let boat = a_boat(&mut yard, Boat::default());

        if is_a_vehicle {
            yard.world.entity_mut(boat).insert(Vehicle::default());
        }

        sails(&mut yard, boat, A_SECOND * 2, |driving| {
            driving.throttle = 1.0;
        });

        yard.at(boat).with_y(0.0).length()
    };

    assert!(went(false) > 1.0);
    assert!(went(true) < 0.01);
}

#[test]
fn a_blunt_thing_floats_as_it_did_with_a_boat_beside_it() {
    let went = |has_a_boat: bool| {
        let mut yard = a_sea();

        if has_a_boat {
            a_boat(&mut yard, Boat::default());
        }

        let raft = yard.put((at([30.0, 0.0, 0.0]), slab([2.0, 0.6, 5.0]), Body::default()));

        yard.steps(2);
        sent(&mut yard, raft, [2.0, 0.0, -2.0]);
        yard.steps(A_SECOND * 3);

        yard.at(raft) - DVec3::new(30.0, 0.0, 0.0)
    };

    let alone = went(false);

    assert!((alone.x + alone.z).abs() < 0.05 * alone.x, "{alone}");
    assert_eq!(alone, went(true));
}
