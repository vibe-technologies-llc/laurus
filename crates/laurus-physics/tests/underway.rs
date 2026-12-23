use std::time::Instant;

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    hierarchy::ChildOf,
    world::World,
};
use glam::DVec3;
use laurus_physics::{
    Again, Beside, Boat, Body, Driving, Fluid, Hands, Rolling, Rudder, Screw, Seating, Socket,
    Solid, Underway, Vehicle, WalkedApart, Walker, Walking, Wheel, all_go_on_as, bodies_about,
    drives_again, goes_on_as, seems_driven, tied_to, underway, walks_over_again,
};
use laurus_scene::{Place, Standing, Tilemap, truly_standing};

use crate::{
    fluids::{blown, lake},
    rivers::a_river,
    yard::{A_SECOND, Yard, at, slab},
};

const STEPS_AT_A_DELAY_OF_150_MILLISECONDS: usize = 24;

fn a_car(yard: &mut Yard, stands: [f64; 3]) -> Entity {
    let car = yard.put((
        at(stands),
        slab([1.7, 0.5, 4.0]),
        Body {
            kilograms: Some(1200.0),
            ..Body::default()
        },
        Vehicle::default(),
        Driving::default(),
    ));

    for (across, along) in [(-0.8, -1.3), (0.8, -1.3), (-0.8, 1.3), (0.8, 1.3)] {
        yard.put_in(
            car,
            (
                at([across, -0.25, along]),
                Wheel {
                    steers: along < 0.0,
                    drives: along < 0.0,
                    held_by_hand: along > 0.0,
                    ..Wheel::default()
                },
            ),
        );
    }

    car
}

fn a_boat(yard: &mut Yard, stands: [f64; 3]) -> Entity {
    let boat = yard.put((
        at(stands),
        slab([1.8, 0.8, 4.8]),
        Body {
            kilograms: Some(1500.0),
            ..Body::default()
        },
        Boat::default(),
        Driving::default(),
    ));

    yard.put_in(boat, (at([0.0, -0.45, 2.0]), Screw::default()));
    yard.put_in(boat, (at([0.0, -0.45, 2.5]), Rudder::default()));
    boat
}

fn goes(yard: &mut Yard, driven: Entity, all: &[Hands]) -> Vec<Underway> {
    all.iter()
        .map(|hands| {
            let vehicle = yard.world.get::<Vehicle>(driven).cloned();

            yard.world
                .get_mut::<Driving>(driven)
                .expect("it is driven")
                .is_handled(hands, vehicle.as_ref());
            yard.steps(1);
            underway(&yard.world, driven).expect("under way")
        })
        .collect()
}

fn driven_again(
    world: &World,
    entity: Entity,
    from: &Underway,
    hands: &[Hands],
    beside: &[Beside],
) -> Vec<Underway> {
    let alone = [Again {
        entity,
        from: from.clone(),
        hands: hands.to_vec(),
    }];

    drives_again(world, &alone, beside)
        .into_iter()
        .flatten()
        .collect()
}

fn round_a_bend(steps: usize) -> Vec<Hands> {
    (0..steps)
        .map(|step| Hands {
            throttle: 0.8,
            steer: if step % 90 < 45 { 0.4 } else { -0.2 },
            handbrake: false,
            shifts: 0,
        })
        .collect()
}

fn stands_at(yard: &Yard, entity: Entity) -> DVec3 {
    truly_standing(
        entity,
        |entity| yard.world.get::<Place>(entity).cloned(),
        |entity| yard.world.get::<ChildOf>(entity).map(ChildOf::parent),
    )
    .at
}

fn far_apart(one: &Underway, other: &Underway) -> f64 {
    DVec3::from(one.place.at).distance(DVec3::from(other.place.at))
}

#[test]
fn a_car_driven_again_from_where_it_was_ends_where_the_world_had_it() {
    let mut yard = Yard::with_ground();

    for ahead in 1..20 {
        yard.put((
            at([0.0, 0.0, f64::from(ahead) * -7.0]),
            slab([12.0, 0.08, 0.6]),
        ));
    }

    let car = a_car(&mut yard, [0.0, 0.6, 30.0]);

    yard.steps(A_SECOND);

    let all = round_a_bend(3 * A_SECOND);
    let gone = goes(&mut yard, car, &all);
    let from = all.len() - STEPS_AT_A_DELAY_OF_150_MILLISECONDS - 1;

    let again = driven_again(&yard.world, car, &gone[from], &all[from + 1..], &[]);

    let [was, is] = [&gone, &again].map(|gone| gone.last().expect("a step"));

    assert_eq!(again.len(), STEPS_AT_A_DELAY_OF_150_MILLISECONDS);
    assert!(was.moving.velocity.length() > 6.0);
    assert!(far_apart(was, is) < 0.02, "{}", far_apart(was, is));
    assert!((was.place.bearing - is.place.bearing).abs() < 0.2);
    assert_eq!(was.driving.gear, is.driving.gear);
}

fn a_car_with_a_trailer(yard: &mut Yard, stands: [f64; 3]) -> [Entity; 2] {
    let car = a_car(yard, stands);
    let hitch = yard.put_in(car, (at([0.0, -0.1, 2.4]), Socket::default()));
    let trailer = yard.put_in(
        hitch,
        (
            at([0.0, 0.1, 2.2]),
            slab([1.6, 0.5, 3.0]),
            Body {
                kilograms: Some(900.0),
                ..Body::default()
            },
            Vehicle::default(),
            Driving::default(),
        ),
    );

    for across in [-0.8, 0.8] {
        yard.put_in(
            trailer,
            (
                at([across, -0.25, 0.4]),
                Wheel {
                    held_by_hand: false,
                    ..Wheel::default()
                },
            ),
        );
    }

    [car, trailer]
}

#[test]
fn a_car_driven_again_takes_its_trailer_with_it_and_both_end_where_the_world_had_them() {
    let mut yard = Yard::with_ground();

    let [car, trailer] = a_car_with_a_trailer(&mut yard, [0.0, 0.6, 30.0]);

    yard.steps(A_SECOND);

    let all = round_a_bend(3 * A_SECOND);
    let gone: Vec<[Underway; 2]> = all
        .iter()
        .map(|hands| {
            let car = goes(&mut yard, car, std::slice::from_ref(hands)).remove(0);

            [car, underway(&yard.world, trailer).expect("under way")]
        })
        .collect();
    let from = all.len() - STEPS_AT_A_DELAY_OF_150_MILLISECONDS - 1;

    let train = [
        Again {
            entity: car,
            from: gone[from][0].clone(),
            hands: all[from + 1..].to_vec(),
        },
        Again {
            entity: trailer,
            from: gone[from][1].clone(),
            hands: Vec::new(),
        },
    ];
    let again = drives_again(&yard.world, &train, &[]);
    let alone = driven_again(&yard.world, car, &gone[from][0], &all[from + 1..], &[]);

    let was = gone.last().expect("a step");
    let is = again.last().expect("a step");
    let alone = alone.last().expect("a step");

    assert_eq!(tied_to(&yard.world, car, |_| true), [car, trailer]);
    assert_eq!(tied_to(&yard.world, car, |_| false), [car]);
    assert_eq!(again.len(), STEPS_AT_A_DELAY_OF_150_MILLISECONDS);
    assert!(was[0].moving.velocity.length() > 3.0, "{was:?}");
    assert!(far_apart(&was[0], &is[0]) < 0.02, "{was:?} {is:?}");
    assert!(far_apart(&was[1], &is[1]) < 0.02, "{was:?} {is:?}");
    assert!(
        (was[1].place.bearing - is[1].place.bearing).abs() < 0.3,
        "{was:?} {is:?}"
    );
    assert!(far_apart(&was[0], alone) > 0.1, "{was:?} {alone:?}");
}

#[test]
fn a_car_and_its_trailer_set_elsewhere_go_on_together_from_there() {
    let mut yard = Yard::with_ground();

    let [car, trailer] = a_car_with_a_trailer(&mut yard, [0.0, 0.6, 30.0]);

    yard.steps(A_SECOND);

    let stood = [car, trailer].map(|entity| stands_at(&yard, entity));
    let mut there =
        [car, trailer].map(|entity| (entity, underway(&yard.world, entity).expect("under way")));

    there[0].1.place.at[0] += 1.5;
    all_go_on_as(&mut yard.world, &there);
    yard.steps(1);

    let stands = [car, trailer].map(|entity| stands_at(&yard, entity));

    for (was, is) in stood.into_iter().zip(stands) {
        assert!((is - was).distance(DVec3::X * 1.5) < 5e-3, "{was} {is}");
    }

    yard.steps(A_SECOND);

    let rests = stands_at(&yard, trailer);

    assert!(rests.distance(stands[1]) < 0.05, "{rests} {}", stands[1]);
}

fn a_lake_in_one_box() -> Yard {
    let mut yard = Yard::empty();

    yard.put((
        at([0.0, -10.0, 0.0]),
        slab([4000.0, 20.0, 4000.0]),
        Fluid::default(),
    ));
    yard
}

fn a_lake_of_tiles() -> Yard {
    let mut yard = Yard::empty();

    yard.put((
        at([-256.0, 0.0, 0.0]),
        Tilemap {
            tiles: vec!["1 ".repeat(512); 20].join("\n").as_str().into(),
            ..Tilemap::default()
        },
        Solid {
            shape: "mesh".to_owned(),
            ..slab([1.0, 1.0, 4000.0])
        },
        Fluid::default(),
    ));
    yard
}

#[test]
fn a_boat_sailed_again_from_where_it_was_ends_where_the_world_had_it() {
    is_sailed_again_as_it_was(a_lake_in_one_box());
}

#[test]
fn a_boat_sailed_again_over_the_borders_of_a_pool_of_tiles_ends_where_the_world_had_it() {
    is_sailed_again_as_it_was(a_lake_of_tiles());
}

fn is_sailed_again_as_it_was(mut yard: Yard) {
    let boat = a_boat(&mut yard, [0.0, 0.2, 0.0]);

    yard.steps(A_SECOND);

    let all = round_a_bend(4 * A_SECOND);
    let gone = goes(&mut yard, boat, &all);
    let from = all.len() - STEPS_AT_A_DELAY_OF_150_MILLISECONDS - 1;

    let again = driven_again(&yard.world, boat, &gone[from], &all[from + 1..], &[]);

    let [was, is] = [&gone, &again].map(|gone| gone.last().expect("a step"));

    assert!(was.moving.velocity.length() > 2.0);
    assert!(far_apart(was, is) < 0.02, "{}", far_apart(was, is));
}

#[test]
fn a_boat_sailed_again_over_waves_meets_each_of_them_as_it_did_the_first_time() {
    let mut yard = Yard::empty();

    yard.put(blown(12.0));
    lake(&mut yard, 1.0);

    let boat = a_boat(&mut yard, [0.0, 0.2, 0.0]);

    yard.steps(A_SECOND);

    let all = round_a_bend(4 * A_SECOND);
    let gone = goes(&mut yard, boat, &all);
    let from = all.len() - STEPS_AT_A_DELAY_OF_150_MILLISECONDS - 1;

    let again = driven_again(&yard.world, boat, &gone[from], &all[from + 1..], &[]);
    let farthest = again
        .iter()
        .zip(&gone[from + 1..])
        .map(|(is, was)| far_apart(was, is))
        .fold(0.0, f64::max);
    let [highest, lowest] = [f64::max, f64::min].map(|most| {
        gone.iter()
            .map(|gone| gone.place.at[1])
            .reduce(most)
            .expect("it sails")
    });

    assert!(highest - lowest > 0.3, "it rides {lowest} to {highest}");
    assert!(farthest < 0.02, "{farthest}");
}

#[test]
fn a_boat_adrift_in_a_river_is_carried_again_as_far_as_it_was() {
    let mut yard = Yard::empty();

    a_river(&mut yard, 3.0);

    let boat = a_boat(&mut yard, [12.0, 5.4, 1.8]);

    yard.steps(A_SECOND);

    let all = vec![Hands::default(); 2 * A_SECOND];
    let gone = goes(&mut yard, boat, &all);
    let from = all.len() - STEPS_AT_A_DELAY_OF_150_MILLISECONDS - 1;

    let again = driven_again(&yard.world, boat, &gone[from], &all[from + 1..], &[]);

    let [was, is] = [&gone, &again].map(|gone| gone.last().expect("a step"));

    assert!(
        far_apart(&gone[0], was) > 2.0,
        "{}",
        far_apart(&gone[0], was)
    );
    assert!(far_apart(was, is) < 0.02, "{}", far_apart(was, is));
}

#[test]
fn what_a_car_shoves_is_shoved_again_as_it_is_driven_again() {
    let mut yard = Yard::with_ground();

    let car = a_car(&mut yard, [0.0, 0.6, 20.0]);
    let crate_ahead = yard.put((
        at([0.0, 0.5, 0.0]),
        slab([1.0, 1.0, 1.0]),
        Body {
            kilograms: Some(80.0),
            ..Body::default()
        },
    ));

    yard.steps(A_SECOND);

    let straight = vec![
        Hands {
            throttle: 1.0,
            ..Hands::default()
        };
        4 * A_SECOND
    ];
    let mut beside = Vec::new();
    let mut gone = Vec::new();

    for hands in &straight {
        gone.extend(goes(&mut yard, car, std::slice::from_ref(hands)));
        beside.push(underway(&yard.world, crate_ahead).expect("a crate"));
    }

    let met = beside
        .iter()
        .position(|crate_ahead| crate_ahead.moving.velocity.length() > 1.0)
        .expect("it is hit");
    let from = met - 10;

    let steps = from + 1..met + 10;
    let there = [Beside {
        entity: crate_ahead,
        place: beside[from].place.clone(),
        moving: beside[from].moving,
    }];
    let slowed = |beside: &[Beside]| {
        let again = driven_again(
            &yard.world,
            car,
            &gone[from],
            &straight[steps.clone()],
            beside,
        );

        far_apart(again.last().expect("a step"), &gone[met + 9])
    };

    assert!(slowed(&there) < 0.05, "{}", slowed(&there));
    assert!(slowed(&[]) > slowed(&there));
}

#[test]
fn driving_again_costs_by_what_is_near_and_not_by_the_world() {
    let mut yard = Yard::with_ground();

    for across in 0..60 {
        for along in 0..60 {
            yard.put((
                at([
                    f64::from(across) * 20.0 - 600.0,
                    1.0,
                    f64::from(along) * 20.0 - 595.0,
                ]),
                slab([0.5, 2.0, 0.5]),
            ));
        }
    }

    let car = a_car(&mut yard, [10.0, 0.6, 20.0]);

    yard.steps(A_SECOND);

    let all = round_a_bend(2 * A_SECOND);
    let gone = goes(&mut yard, car, &all);
    let from = all.len() - STEPS_AT_A_DELAY_OF_150_MILLISECONDS - 1;

    let mut took: Vec<_> = (0..20)
        .map(|_| {
            let began = Instant::now();
            let again = driven_again(&yard.world, car, &gone[from], &all[from + 1..], &[]);

            assert_eq!(again.len(), STEPS_AT_A_DELAY_OF_150_MILLISECONDS);
            began.elapsed()
        })
        .collect();

    took.sort();
    println!(
        "{STEPS_AT_A_DELAY_OF_150_MILLISECONDS} steps again: {:?}",
        took[10]
    );

    assert!(took[0].as_millis() < 50, "{:?}", took[0]);
}

#[test]
#[ignore = "a measure"]
fn what_driving_again_costs_with_a_trailer_and_without() {
    let mut yard = Yard::with_ground();

    let [car, trailer] = a_car_with_a_trailer(&mut yard, [0.0, 0.6, 30.0]);

    yard.steps(2 * A_SECOND);

    let hands = round_a_bend(STEPS_AT_A_DELAY_OF_150_MILLISECONDS);
    let again = |entity, hands: &[Hands]| Again {
        entity,
        from: underway(&yard.world, entity).expect("under way"),
        hands: hands.to_vec(),
    };

    let alone = [again(car, &hands)];
    let both = [again(car, &hands), again(trailer, &[])];

    let mut took = [Vec::new(), Vec::new()];

    for _ in 0..200 {
        for (train, took) in [&alone[..], &both[..]].into_iter().zip(&mut took) {
            let began = Instant::now();

            assert_eq!(
                drives_again(&yard.world, train, &[]).len(),
                STEPS_AT_A_DELAY_OF_150_MILLISECONDS
            );

            took.push(began.elapsed());
        }
    }

    for took in &mut took {
        took.sort();
        println!("{:?} to {:?}", took[20], took[100]);
    }
}

#[test]
fn what_goes_on_as_told_goes_on_from_there() {
    let mut yard = Yard::with_ground();

    let car = a_car(&mut yard, [0.0, 0.6, 20.0]);

    yard.steps(A_SECOND);

    let all = round_a_bend(2 * A_SECOND);
    let gone = goes(&mut yard, car, &all);
    let halfway = gone[A_SECOND].clone();

    goes_on_as(&mut yard.world, car, &halfway);

    let again = goes(&mut yard, car, &all[A_SECOND + 1..]);
    let [was, is] = [&gone, &again].map(|gone| gone.last().expect("a step"));

    assert!(far_apart(was, is) < 0.05, "{}", far_apart(was, is));
}

fn led() -> Body {
    Body::default().led()
}

#[test]
fn the_wheels_of_a_car_led_past_roll_as_far_as_it_goes_and_steer_and_lock_as_told() {
    let mut yard = Yard::with_ground();

    let car = a_car(&mut yard, [0.0, 0.5, 0.0]);

    yard.world.entity_mut(car).insert(led());
    yard.steps(2);

    let steered = Driving::resumed(1, 2000.0, 1.0);
    let held = {
        let mut held = steered;

        held.handbrake = true;
        held
    };
    let mut wheels = yard.world.query::<(&Wheel, &Rolling)>();
    let went = 0.2;

    let mut goes = |yard: &mut Yard, driving: Driving| {
        let before = Standing::default().with(yard.place(car));

        yard.world.get_mut::<Place>(car).expect("a car").at[2] -= went;
        seems_driven(&mut yard.world, car, driving, &before, 1.0 / 60.0);
        wheels
            .iter(&yard.world)
            .map(|(wheel, rolling)| (wheel.held_by_hand, *rolling))
            .collect::<Vec<_>>()
    };

    let rolled = goes(&mut yard, Driving::resumed(1, 2000.0, 0.0));

    assert_eq!(rolled.len(), 4);

    for (_, rolling) in &rolled {
        assert!((rolling.turned - went / f64::from(Wheel::default().radius)).abs() < 1e-3);
        assert!(rolling.touches && rolling.sunk > 0.0);
    }

    let locked = goes(&mut yard, held);

    for ((is_held, now), (_, before)) in locked.iter().zip(&rolled) {
        assert_eq!(now.turned == before.turned, *is_held);
        assert_eq!(now.steered != 0.0, !is_held);
    }

    let driving = yard.world.get::<Driving>(car).expect("driven");

    assert_eq!((driving.gear, driving.touching), (1, 4));
    assert!((driving.speed - 12.0).abs() < 0.1, "{}", driving.speed);
}

#[test]
fn what_is_loose_is_found_before_it_is_met_and_what_is_far_is_not() {
    let mut yard = Yard::with_ground();

    let car = a_car(&mut yard, [0.0, 0.6, 20.0]);
    let near = yard.put((at([1.8, 0.5, 20.0]), slab([1.0; 3]), Body::default()));
    let far = yard.put((at([30.0, 0.5, 20.0]), slab([1.0; 3]), Body::default()));

    yard.steps(2);

    assert_eq!(bodies_about(&yard.world, &[car], 0.6), [near]);
    assert_eq!(bodies_about(&yard.world, &[car], 40.0).len(), 2);
    assert!(!bodies_about(&yard.world, &[car], 40.0).contains(&car));
    assert!(bodies_about(&yard.world, &[far], 0.6).is_empty());
}

#[test]
fn one_walked_apart_is_out_of_the_way_in_a_seat_and_back_as_they_get_out() {
    let mut yard = Yard::with_ground();

    let car = a_car(&mut yard, [0.0, 0.6, 0.0]);
    let seat = yard.put_in(car, (at([0.0, 0.3, 0.0]), Seating::default()));
    let sitting = yard.put_in(
        seat,
        (
            at([0.0; 3]),
            Walker::default(),
            Walking::default(),
            WalkedApart,
        ),
    );

    yard.steps(2 * A_SECOND);

    let rested = yard.at(car);

    assert!(rested.y < 0.7 && rested.x.abs() < 0.05, "{rested}");

    yard.world
        .entity_mut(sitting)
        .remove::<bevy_ecs::hierarchy::ChildOf>()
        .insert(at([0.0, 0.0, 4.0]));
    yard.steps(2);

    let ball = yard.put((at([0.0, 0.3, 4.3]), slab([0.3; 3]), Body::default()));

    yard.steps(5);

    assert!((yard.at(ball) - DVec3::new(0.0, 0.3, 4.3)).length() > 0.05);
}

#[test]
fn a_walk_taken_again_meets_what_was_shoved_where_it_stood_and_not_where_it_is() {
    const STEPS: usize = 40;

    let mut yard = Yard::with_ground();

    let shoved = yard.put((
        at([1.1, 0.4, 0.0]),
        slab([0.8, 0.8, 1.2]),
        Body {
            kilograms: Some(30.0),
            ..Body::default()
        },
    ));
    let walker = yard.put((at([0.0; 3]), Walker::default()));

    yard.walks(walker, [1.5, 0.0, 0.0], A_SECOND);

    let from = yard.place(walker).clone();
    let went = *yard.world.get::<Walking>(walker).expect("it walks");

    let taken: Vec<(DVec3, Place)> = (0..STEPS)
        .map(|_| {
            yard.walks(walker, [1.5, 0.0, 0.0], 1);

            (yard.at(walker), yard.place(shoved).clone())
        })
        .collect();
    let stands = yard.place(shoved).clone();

    let mut taken_again = |stood: &dyn Fn(&Place) -> EntityHashMap<Place>| -> Vec<DVec3> {
        yard.world.entity_mut(walker).insert((from.clone(), went));

        taken
            .iter()
            .map(|(_, crate_stood)| {
                walks_over_again(&mut yard.world, walker, &stood(crate_stood));
                yard.at(walker)
            })
            .collect()
    };

    let as_it_stood = taken_again(&|stood| [(shoved, stood.clone())].into_iter().collect());
    let as_it_stands = taken_again(&|_| EntityHashMap::default());

    for ((first, _), again) in taken.iter().zip(&as_it_stood) {
        assert!(first.distance(*again) < 1e-9, "{first} {again}");
    }

    assert!(as_it_stands[STEPS / 2].x > taken[STEPS / 2].0.x + 0.02);
    assert_eq!(*yard.place(shoved), stands);
}
