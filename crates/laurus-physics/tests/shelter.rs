use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_physics::{Body, Physics, Solid};
use laurus_scene::Place;

use crate::yard::{Yard, at, slab};

const EASTWARD: DVec3 = DVec3::new(9.0, 0.0, 0.0);
const SOUTHWARD: DVec3 = DVec3::new(0.0, 0.0, 9.0);
const BREAST_HIGH: DVec3 = DVec3::new(0.0, 1.5, 0.0);

fn share(yard: &Yard, at: DVec3, wind: DVec3) -> f32 {
    yard.world
        .resource::<Physics>()
        .upwind_of(at, wind)
        .share_of_the_wind_that_reaches()
}

fn as_it_was(yard: &Yard, wind: DVec3) -> u64 {
    yard.world
        .resource::<Physics>()
        .upwind_of(BREAST_HIGH, wind)
        .as_it_was()
}

fn is_moved(yard: &mut Yard, entity: Entity, to: [f64; 3]) {
    yard.world.get_mut::<Place>(entity).expect("a place").at = to;
    yard.steps(1);
}

fn a_wall_off_to_the_west(metres: f64) -> Yard {
    let mut yard = Yard::with_ground();

    yard.put((at([-metres, 1.5, 0.0]), slab([0.2, 3.0, 6.0])));
    yard.steps(1);
    yard
}

fn a_house() -> (Yard, Entity) {
    let mut yard = Yard::with_ground();

    for (place, size) in [
        ([4.0, 1.5, 0.0], [0.2, 3.0, 8.0]),
        ([0.0, 1.5, 4.0], [8.0, 3.0, 0.2]),
        ([0.0, 1.5, -4.0], [8.0, 3.0, 0.2]),
        ([0.0, 3.1, 0.0], [8.2, 0.2, 8.2]),
        ([-4.0, 1.5, 2.3], [0.2, 3.0, 3.4]),
        ([-4.0, 1.5, -2.3], [0.2, 3.0, 3.4]),
        ([-4.0, 2.6, 0.0], [0.2, 0.8, 1.2]),
    ] {
        yard.put((at(place), slab(size)));
    }

    let door = yard.put((
        at([-4.0, 1.1, 0.0]),
        slab([0.05, 2.2, 1.2]),
        Body {
            moves: "led".to_owned(),
            ..Body::default()
        },
    ));

    yard.steps(1);
    (yard, door)
}

#[test]
fn a_wind_reaches_whole_where_nothing_that_shelters_stands_upwind() {
    let mut yard = Yard::with_ground();

    let ramp = Place {
        pitch: -20.0,
        bearing: 90.0,
        ..at([-10.0, 0.0, 0.0])
    };

    yard.put((ramp, slab([20.0, 1.0, 12.0])));
    yard.put((at([3.0, 1.5, 0.0]), slab([0.2, 3.0, 20.0])));
    yard.put((at([-40.0, 1.5, 0.0]), slab([0.2, 30.0, 60.0])));
    yard.put((
        at([-1.0, 1.5, 0.0]),
        Solid {
            shape: "cylinder".to_owned(),
            ..slab([0.2, 3.0, 0.2])
        },
    ));
    yard.put((
        at([-2.0, 1.5, 0.0]),
        Solid {
            lets_through: true,
            ..slab([0.2, 3.0, 20.0])
        },
    ));
    yard.steps(1);

    assert_eq!(
        share(&yard, BREAST_HIGH, EASTWARD).to_bits(),
        1.0_f32.to_bits()
    );
    assert!(share(&yard, BREAST_HIGH, -EASTWARD) < 0.3);
}

#[test]
fn a_wall_takes_the_wind_behind_it_and_the_less_the_further_off_it_stands() {
    let shares = [2.0, 5.0, 10.0, 16.0, 30.0]
        .map(|metres| share(&a_wall_off_to_the_west(metres), BREAST_HIGH, EASTWARD));

    assert!(shares[0].abs() < 1e-6, "{shares:?}");
    assert!(shares.is_sorted_by(|near, far| near < far), "{shares:?}");
    assert_eq!(shares[4].to_bits(), 1.0_f32.to_bits());
}

#[test]
fn a_wall_the_place_lies_within_is_no_shelter_to_it() {
    let mut yard = Yard::with_ground();

    yard.put((at([0.0, 1.5, 0.0]), slab([0.4, 3.0, 6.0])));
    yard.steps(1);

    assert_eq!(
        share(&yard, BREAST_HIGH, EASTWARD).to_bits(),
        1.0_f32.to_bits()
    );
}

#[test]
fn a_house_keeps_the_wind_out_until_its_door_opens_to_it() {
    let (mut yard, door) = a_house();

    let shut = [EASTWARD, SOUTHWARD, -EASTWARD].map(|wind| share(&yard, BREAST_HIGH, wind));

    is_moved(&mut yard, door, [-4.0, 1.1, 1.3]);

    let open = share(&yard, BREAST_HIGH, EASTWARD);
    let open_on_another_side = share(&yard, BREAST_HIGH, SOUTHWARD);

    assert!(shut.iter().all(|share| share.abs() < 1e-6), "{shut:?}");
    assert!((0.2..0.8).contains(&open), "{open}");
    assert!(open_on_another_side.abs() < 1e-6, "{open_on_another_side}");
}

#[test]
fn what_stands_upwind_is_as_it_was_until_it_the_wind_or_the_place_moves() {
    let (mut yard, door) = a_house();

    let crate_ = yard.put((at([30.0, 0.5, 0.0]), slab([1.0, 1.0, 1.0])));

    yard.steps(1);

    let before = as_it_was(&yard, EASTWARD);

    is_moved(&mut yard, crate_, [32.0, 0.5, 0.0]);

    assert_eq!(as_it_was(&yard, EASTWARD), before);
    assert_eq!(as_it_was(&yard, EASTWARD * 3.0), before);
    assert_ne!(as_it_was(&yard, SOUTHWARD), before);

    is_moved(&mut yard, door, [-4.0, 1.1, 0.3]);

    assert_ne!(as_it_was(&yard, EASTWARD), before);
}
