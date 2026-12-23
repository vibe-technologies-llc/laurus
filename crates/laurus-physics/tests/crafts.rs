use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_physics::{
    Again, Beside, Boat, Body, Driving, Fluid, Hands, Moving, Rolling, Rope, Rudder, Screw, Solid,
    Underway, Vehicle, Wheel, drives_again, underway,
};
use laurus_scene::{Flat, Place, Tilemap, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

const METRES_OFF_HOWEVER_THE_TWO_ARE_NUMBERED: f64 = 0.055;
const FALLS: f64 = 9.81;
const KILOGRAMS: f64 = 900.0;
const HUB_BELOW: f64 = 0.25;
const ALONG: f64 = 1.1;
const BEHIND_THE_CAR: f64 = -1.6;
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
        tiles: rows.into(),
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

const STEPS_AT_A_DELAY_OF_150_MILLISECONDS: usize = 24;

fn there_and_back(steps: usize) -> Vec<Hands> {
    (0..steps)
        .map(|step| Hands {
            throttle: if step % 200 < 150 { 0.9 } else { -0.5 },
            steer: if step % 80 < 50 { 0.3 } else { -0.2 },
            ..Hands::default()
        })
        .collect()
}

fn driven_through(yard: &mut Yard, train: &[Entity], hands: &[Hands]) -> Vec<Vec<Underway>> {
    let head = train[0];

    hands
        .iter()
        .map(|hands| {
            let vehicle = yard.world.get::<Vehicle>(head).cloned();

            yard.world
                .get_mut::<Driving>(head)
                .expect("it is driven")
                .is_handled(hands, vehicle.as_ref());
            yard.steps(1);
            train
                .iter()
                .map(|one| underway(&yard.world, *one).expect("under way"))
                .collect()
        })
        .collect()
}

fn farthest_off_driven_again(
    yard: &Yard,
    [train, beside]: [&[Entity]; 2],
    (gone, hands): (&[Vec<Underway>], &[Hands]),
    from: usize,
) -> f64 {
    let steps = from + 1..from + 1 + STEPS_AT_A_DELAY_OF_150_MILLISECONDS;
    let again: Vec<Again> = train
        .iter()
        .enumerate()
        .map(|(which, entity)| Again {
            entity: *entity,
            from: gone[from][which].clone(),
            hands: if which == 0 {
                hands[steps.clone()].to_vec()
            } else {
                Vec::new()
            },
        })
        .collect();
    let beside: Vec<Beside> = beside
        .iter()
        .zip(&gone[from][train.len()..])
        .map(|(entity, was)| Beside {
            entity: *entity,
            place: was.place.clone(),
            moving: was.moving,
        })
        .collect();

    let again = drives_again(&yard.world, &again, &beside);

    assert_eq!(again.len(), STEPS_AT_A_DELAY_OF_150_MILLISECONDS);

    again
        .iter()
        .zip(&gone[steps])
        .flat_map(|(again, gone)| again.iter().zip(gone))
        .map(|(is, was)| {
            assert_eq!(is.place.at[2], was.place.at[2]);

            DVec3::from(is.place.at).distance(DVec3::from(was.place.at))
        })
        .fold(0.0, f64::max)
}

fn a_car_seen_from_above(yard: &mut Yard, place: Place) -> Entity {
    let [side, along] = [0.8, 1.3];

    a_car(
        yard,
        place,
        [1.7, 4.0, 1.0],
        &[
            [-side, along, 0.0],
            [side, along, 0.0],
            [-side, -along, 0.0],
            [side, -along, 0.0],
        ],
    )
}

#[test]
fn a_car_driven_again_in_a_plane_ends_where_the_world_had_it_over_hills_and_platforms() {
    let level = |many: usize, tile: &str| vec![tile; many].join(" ");

    for (place, way) in [
        (at([3.0, 0.6, 0.4]), 1.0),
        (mirrored(at([3.0, 0.6, 0.4])), -1.0),
    ] {
        let mut yard = flat(true);

        yard.put((
            at([-60.0, 1.0, 0.0]),
            tiles(
                &format!(
                    "{} 4 5 1 1 6 7 . . . . 8 8 8\n{}",
                    level(70, "."),
                    level(200, "1")
                ),
                "slope 0 0.5 4\nslope 0.5 1 5\nslope 1 0.5 6\nslope 0.5 0 7\nplatform 8",
            ),
        ));

        let car = a_car_seen_from_the_side(&mut yard, place);

        yard.steps(A_SECOND);

        let hands: Vec<Hands> = there_and_back(5 * A_SECOND)
            .into_iter()
            .map(|hands| Hands {
                steer: hands.steer * way,
                ..hands
            })
            .collect();
        let gone = driven_through(&mut yard, &[car], &hands);

        for from in [30, 100, 160, 220] {
            let off = farthest_off_driven_again(&yard, [&[car], &[]], (&gone, &hands), from);

            assert!(off < 0.02, "{way} {from} {off}");
        }
    }
}

#[test]
fn a_car_seen_from_above_shoves_a_crate_again_that_lies_on_the_ground_as_it_did() {
    let mut yard = flat(false);

    let car = a_car_seen_from_above(&mut yard, at([0.0, 0.0, 0.3]));
    let ahead = yard.put((
        at([0.3, 8.0, -0.2]),
        Solid {
            friction: 0.6,
            ..slab([1.0; 3])
        },
        weighing(80.0),
    ));

    yard.steps(A_SECOND);

    let hands = there_and_back(4 * A_SECOND);
    let gone = driven_through(&mut yard, &[car, ahead], &hands);

    let met = gone
        .iter()
        .position(|all| all[1].moving.velocity.length() > 1.0)
        .expect("it is hit");
    let slid = gone.last().expect("a step")[1].place.at[1];

    assert!(slid > 9.0, "{slid}");

    for from in [met - 40, met - 10, met + 10, met + 60] {
        let off = farthest_off_driven_again(&yard, [&[car], &[ahead]], (&gone, &hands), from);

        assert!(
            off < METRES_OFF_HOWEVER_THE_TWO_ARE_NUMBERED,
            "{from} {off}"
        );
    }
}

#[test]
fn a_car_seen_from_the_side_shoves_crates_again_over_a_floor_as_it_did() {
    let mut yard = flat(true);

    yard.put((at([0.0, -0.5, 0.0]), slab([600.0, 1.0, 1.0])));

    let car = a_car_seen_from_the_side(&mut yard, at([0.0, ride_height(), 0.3]));
    let [ahead, atop] = [(0.5, 1.0), (1.3, 0.6)].map(|(high, size)| {
        let crate_of_wood = Solid {
            friction: 0.6,
            ..slab([size; 3])
        };

        yard.put((at([8.0, high, -0.2]), crate_of_wood, weighing(60.0)))
    });

    yard.steps(A_SECOND);

    let hands = there_and_back(4 * A_SECOND);
    let gone = driven_through(&mut yard, &[car, ahead, atop], &hands);

    let met = gone
        .iter()
        .position(|all| all[1].moving.velocity.length() > 1.0)
        .expect("it is hit");
    let slid = gone.last().expect("a step")[1].place.at[0];

    assert!(slid > 9.0, "{slid}");

    for from in [met - 40, met - 5, met + 10, met + 60] {
        let off = farthest_off_driven_again(&yard, [&[car], &[ahead, atop]], (&gone, &hands), from);

        assert!(off < 0.05, "{from} {off}");
    }
}

#[test]
fn a_boat_sailed_again_in_a_plane_ends_where_the_world_had_it_from_the_side_and_from_above() {
    for falls in [true, false] {
        let mut yard = flat(falls);
        let (water, size, stands, screw) = if falls {
            ([0.0, -5.0], [1000.0, 10.0, 1.0], [0.0, 0.2], [-2.0, -0.45])
        } else {
            ([0.0, 0.0], [1000.0, 1000.0, 1.0], [0.0, 0.0], [0.0, -2.0])
        };
        let hull = if falls { HULL } else { [1.5, 4.0, 0.8] };

        yard.put((at([water[0], water[1], 0.0]), slab(size), Fluid::default()));

        let boat = yard.put((
            at([stands[0], stands[1], 0.2]),
            slab(hull),
            weighing(KILOGRAMS),
            Boat::default(),
            Driving::default(),
        ));

        yard.put_in(
            boat,
            (
                at([screw[0], screw[1], 0.0]),
                Screw::default(),
                Rudder::default(),
            ),
        );
        yard.steps(A_SECOND);

        let hands = there_and_back(4 * A_SECOND);
        let gone = driven_through(&mut yard, &[boat], &hands);
        let went = DVec3::from(gone.last().expect("a step")[0].place.at)
            .distance(DVec3::from(gone[0][0].place.at));

        assert!(went > 2.0, "{falls} {went}");

        for from in [20, 100, 200] {
            let off = farthest_off_driven_again(&yard, [&[boat], &[]], (&gone, &hands), from);

            assert!(off < 0.02, "{falls} {from} {off}");
        }
    }
}

#[test]
fn what_a_car_seen_from_the_side_tows_is_dragged_over_the_floor_and_lies_where_it_stops() {
    let mut yard = flat(true);

    yard.put((at([0.0, -0.5, 0.0]), slab([600.0, 1.0, 1.0])));

    let car = a_car_seen_from_the_side(&mut yard, at([0.0, ride_height(), 0.3]));
    let rope = yard.put_in(
        car,
        (
            at([BEHIND_THE_CAR, 0.0, 0.0]),
            Rope {
                length: 2.0,
                ..Rope::default()
            },
        ),
    );
    let sledge = yard.put_in(
        rope,
        (
            at([-2.0, 0.25 - ride_height(), 0.0]),
            slab([1.0, 0.5, 1.0]),
            weighing(150.0),
        ),
    );

    yard.steps(A_SECOND);
    asks(&mut yard, car, 2 * A_SECOND, 0.5, 0.0);

    let stands = |yard: &Yard| yard.at(car).x + BEHIND_THE_CAR + yard.at(sledge).x;
    let left_at = stands(&yard);

    assert!(left_at > 1.0, "{left_at}");
    assert!((yard.at(sledge).x + 2.0).abs() < 0.3, "{}", yard.at(sledge));

    yard.world.get_mut::<Rope>(rope).expect("it tows").is_broken = true;

    yard.steps(5 * A_SECOND);

    let slid = stands(&yard) - left_at;
    let moving = yard.world.get::<Moving>(sledge).copied();

    assert!((0.1..12.0).contains(&slid), "{slid}");
    assert_eq!(moving, Some(Moving::default()));
}
