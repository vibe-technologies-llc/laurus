use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_physics::{Boat, Body, Driving, Fluid, Rolling, Rudder, Screw, Solid, Vehicle, Wheel};
use laurus_scene::{Flat, Place, Tilemap, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

const FALLS: f64 = 9.81;
const KILOGRAMS: f64 = 900.0;
const HUB_BELOW: f64 = 0.25;
const ALONG: f64 = 1.1;
const STIFFNESS: f64 = 60_000.0;
const DRAUGHT_OF_A_HULL: f64 = 0.25;
const HULL: [f64; 3] = [4.0, 0.8, 1.5];

fn flat(falls: bool) -> Yard {
    let mut yard = Yard::empty();

    yard.put((
        Whole,
        Flat {
            falls,
            ..Flat::default()
        },
    ));
    yard
}

fn weighing(kilograms: f64) -> Body {
    Body {
        kilograms: Some(kilograms as f32),
        ..Body::default()
    }
}

fn a_car(yard: &mut Yard, place: Place, size: [f64; 3], hubs: &[[f64; 3]]) -> Entity {
    let car = yard.put((
        place,
        slab(size),
        weighing(KILOGRAMS),
        Vehicle::default(),
        Driving::default(),
    ));

    for (nth, hub) in hubs.iter().enumerate() {
        yard.put_in(
            car,
            (
                at(*hub),
                Wheel {
                    stiffness: STIFFNESS as f32,
                    damping: 4000.0,
                    steers: nth * 2 < hubs.len(),
                    drives: true,
                    ..Wheel::default()
                },
            ),
        );
    }

    car
}

fn a_car_seen_from_the_side(yard: &mut Yard, place: Place) -> Entity {
    a_car(
        yard,
        place,
        [3.2, 0.5, 1.6],
        &[[ALONG, -HUB_BELOW, 0.0], [-ALONG, -HUB_BELOW, 0.0]],
    )
}

fn asks(yard: &mut Yard, craft: Entity, steps: usize, throttle: f32, steer: f32) {
    for _ in 0..steps {
        let mut driving = yard.world.get_mut::<Driving>(craft).expect("it is driven");

        driving.throttle = throttle;
        driving.steer = steer;
        yard.steps(1);
    }
}

fn speed(yard: &Yard, craft: Entity) -> f32 {
    yard.world
        .get::<Driving>(craft)
        .expect("it is driven")
        .speed
}

fn mirrored(place: Place) -> Place {
    Place {
        bearing: 180.0,
        ..place
    }
}

fn tiles(rows: &str, feels: &str) -> (Tilemap, Solid) {
    let tilemap = Tilemap {
        tiles: rows.to_owned(),
        feels: feels.to_owned(),
        ..Tilemap::default()
    };
    let solid = Solid {
        shape: "mesh".to_owned(),
        ..Solid::default()
    };

    (tilemap, solid)
}

fn ride_height() -> f64 {
    let sags = KILOGRAMS * FALLS / (2.0 * STIFFNESS);

    f64::from(Wheel::default().radius) + HUB_BELOW - sags
}

#[test]
fn a_car_seen_from_the_side_stands_on_its_springs_and_drives_the_way_it_is_made_or_mirrored() {
    for (place, way) in [
        (at([0.0, 0.6, 0.5]), 1.0),
        (mirrored(at([0.0, 0.6, 0.5])), -1.0),
    ] {
        let mut yard = flat(true);

        yard.put((at([-60.0, 0.0, 0.0]), tiles(&vec!["1"; 120].join(" "), "")));

        let car = a_car_seen_from_the_side(&mut yard, place);

        yard.steps(A_SECOND * 2);

        let stood = yard.at(car);

        asks(&mut yard, car, A_SECOND * 3, 1.0, 0.0);

        let ahead = yard.at(car);
        let gathered = speed(&yard, car);

        asks(&mut yard, car, A_SECOND * 8, -1.0, 0.0);

        assert!((stood.y - ride_height()).abs() < 0.01, "{stood}");
        assert!((ahead.x - stood.x) * way > 8.0, "{way} {ahead}");
        assert!(gathered > 5.0, "{gathered}");
        assert!(speed(&yard, car) < -1.0, "{}", speed(&yard, car));
        assert!((ahead.z - 0.5).abs() < 1e-9, "{ahead}");
    }
}

#[test]
fn steering_right_drives_a_car_seen_from_the_side_to_the_right_whichever_way_it_faces() {
    for place in [at([0.0, 0.6, 0.0]), mirrored(at([0.0, 0.6, 0.0]))] {
        let mut yard = flat(true);

        yard.put((at([-60.0, 0.0, 0.0]), tiles(&vec!["1"; 120].join(" "), "")));

        let car = a_car_seen_from_the_side(&mut yard, place);

        asks(&mut yard, car, A_SECOND * 3, 0.0, 1.0);

        let right = yard.at(car).x;

        asks(&mut yard, car, A_SECOND * 6, 0.0, -1.0);

        assert!(right > 5.0, "{right}");
        assert!(yard.at(car).x < right, "{}", yard.at(car));
    }
}

#[test]
fn a_car_drives_over_seams_and_up_and_down_a_hill_of_tiles_with_its_wheels_on_the_ground() {
    let mut yard = flat(true);
    let level = |many: usize, tile: &str| vec![tile; many].join(" ");

    yard.put((
        at([0.0, 1.0, 0.0]),
        tiles(
            &format!("{} 4 5 1 1 6 7\n{}", level(30, "."), level(80, "1")),
            "slope 0 0.5 4\nslope 0.5 1 5\nslope 1 0.5 6\nslope 0.5 0 7",
        ),
    ));

    let car = a_car_seen_from_the_side(&mut yard, at([3.0, 0.6, 0.0]));

    yard.steps(A_SECOND);

    let mut off_the_ground = 0;
    let mut highest: f64 = 0.0;

    while yard.at(car).x < 60.0 {
        let throttle = if speed(&yard, car) < 6.0 { 0.6 } else { 0.0 };

        asks(&mut yard, car, 1, throttle, 0.0);
        highest = highest.max(yard.at(car).y);

        let touching = yard
            .world
            .get::<Driving>(car)
            .expect("it is driven")
            .touching;

        off_the_ground = if touching == 0 { off_the_ground + 1 } else { 0 };

        assert!(off_the_ground < A_SECOND / 6, "{}", yard.at(car));
    }

    assert!(highest > ride_height() + 0.9, "{highest}");
}

#[test]
fn a_car_drives_under_a_platform_it_would_only_brush_and_is_borne_by_one_it_falls_onto() {
    let mut yard = flat(true);

    yard.put((at([-10.0, 0.0, 0.0]), tiles(&vec!["1"; 60].join(" "), "")));

    let low = yard.put((
        at([12.0, 0.45, 0.0]),
        Solid {
            is_a_platform: true,
            ..slab([4.0, 0.1, 1.0])
        },
    ));

    yard.put((
        at([-6.0, 4.0, 0.0]),
        Solid {
            is_a_platform: true,
            ..slab([6.0, 0.2, 1.0])
        },
    ));

    let below = a_car_seen_from_the_side(&mut yard, at([3.0, 0.6, 0.0]));
    let above = a_car_seen_from_the_side(&mut yard, at([-6.0, 6.0, 0.0]));

    yard.steps(A_SECOND);

    let mut highest: f64 = 0.0;

    while yard.at(below).x < 20.0 {
        asks(&mut yard, below, 1, 1.0, 0.0);
        highest = highest.max(yard.at(below).y);

        assert!(yard.world.resource::<laurus_scene::Clock>().steps < 1000);
    }

    let borne = yard.at(above);

    assert!(highest < ride_height() + 0.2, "{highest} {low}");
    assert!((borne.y - 4.1 - ride_height()).abs() < 0.02, "{borne}");
}

#[test]
fn a_car_seen_from_above_turns_the_way_it_is_steered_and_stays_when_it_has_stopped() {
    for steer in [1.0_f32, -1.0] {
        let mut yard = flat(false);
        let [side, along] = [0.8, 1.3];

        let car = a_car(
            &mut yard,
            at([0.0; 3]),
            [1.7, 4.0, 1.0],
            &[
                [-side, along, 0.0],
                [side, along, 0.0],
                [-side, -along, 0.0],
                [side, -along, 0.0],
            ],
        );

        asks(&mut yard, car, A_SECOND * 2, 0.6, 0.0);

        let straight = yard.at(car);

        asks(&mut yard, car, A_SECOND * 2, 0.3, steer);

        let turned = yard.at(car);

        for _ in 0..A_SECOND * 6 {
            let mut driving = yard.world.get_mut::<Driving>(car).expect("it is driven");

            driving.lets_go();
            driving.brake = 1.0;
            yard.steps(1);
        }

        let stopped = yard.at(car);

        yard.steps(A_SECOND);

        assert!(straight.y > 4.0 && straight.x.abs() < 1e-2, "{straight}");
        assert!((turned.x - straight.x) * f64::from(steer) > 2.0, "{turned}");
        assert!(yard.at(car).distance(stopped) < 1e-3, "{stopped}");
        assert_eq!(turned.z, 0.0);
    }
}

fn a_boat(yard: &mut Yard, place: Place, size: [f64; 3], kilograms: f64, stern: DVec3) -> Entity {
    let boat = yard.put((
        place,
        slab(size),
        weighing(kilograms),
        Boat::default(),
        Driving::default(),
    ));

    yard.put_in(boat, (at(stern.to_array()), Screw::default()));
    yard.put_in(boat, (at((stern * 1.2).to_array()), Rudder::default()));
    boat
}

#[test]
fn a_boat_seen_from_the_side_floats_level_goes_ahead_and_comes_back() {
    let mut yard = flat(true);

    yard.put((
        at([0.0, -5.0, 0.0]),
        slab([400.0, 10.0, 10.0]),
        Fluid::default(),
    ));

    let boat = a_boat(
        &mut yard,
        at([0.0, 0.3, 0.2]),
        HULL,
        1000.0 * HULL[0] * HULL[2] * DRAUGHT_OF_A_HULL,
        DVec3::new(-1.7, -0.5, 0.0),
    );

    yard.steps(A_SECOND * 12);

    let lies = yard.at(boat);

    asks(&mut yard, boat, A_SECOND * 6, 1.0, 0.0);

    let ahead = yard.at(boat);
    let roll = yard.place(boat).roll;

    asks(&mut yard, boat, A_SECOND * 20, 0.0, -1.0);

    let afloat = HULL[1] / 2.0 - DRAUGHT_OF_A_HULL;

    assert!(
        (lies.y - afloat).abs() < 0.03 && lies.x.abs() < 0.2,
        "{lies}"
    );
    assert!(ahead.x > lies.x + 5.0, "{ahead}");
    assert!(roll.abs() < 20.0, "{roll}");
    assert!(yard.at(boat).x < ahead.x, "{}", yard.at(boat));
    assert_eq!(ahead.z, 0.2);
}

#[test]
fn a_boat_seen_from_above_answers_its_rudder_and_drifts_where_it_floats_and_not_ashore() {
    let mut yard = flat(false);

    yard.put((at([0.0; 3]), slab([400.0, 400.0, 4.0]), Fluid::default()));

    let sails = |yard: &mut Yard, across: f64| {
        a_boat(
            yard,
            at([across, 0.0, 0.0]),
            [1.6, 4.4, 0.8],
            1500.0,
            DVec3::new(0.0, -2.0, 0.0),
        )
    };
    let boat = sails(&mut yard, 0.0);
    let ashore = sails(&mut yard, 1000.0);

    asks(&mut yard, boat, A_SECOND * 4, 1.0, 0.0);

    let straight = yard.at(boat);

    asks(&mut yard, boat, A_SECOND * 6, 1.0, 1.0);

    let turned = yard.at(boat);

    asks(&mut yard, boat, 1, 0.0, 0.0);
    asks(&mut yard, ashore, A_SECOND * 2, 1.0, 0.0);

    let drifts = speed(&yard, boat);
    let screw = yard
        .world
        .get::<Rolling>(
            yard.world
                .get::<bevy_ecs::hierarchy::Children>(boat)
                .expect("fittings")[0],
        )
        .expect("a screw");

    assert!(screw.touches);
    assert!(straight.y > 3.0 && straight.x.abs() < 1e-3, "{straight}");
    assert!(turned.x > straight.x + 1.0, "{turned}");
    assert!(drifts > 0.5, "{drifts}");
    assert!((yard.at(ashore).x - 1000.0).abs() < 1e-6 && yard.at(ashore).y == 0.0);
}
