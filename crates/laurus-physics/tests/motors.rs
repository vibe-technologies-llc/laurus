use bevy_ecs::{
    component::{Component, Mutable},
    entity::Entity,
};
use laurus_physics::{Body, Hinge, Moving, Rail};

use crate::yard::{A_SECOND, Yard, at, slab};

const A_MINUTE: usize = 60 * A_SECOND;
const A_CLOCK_HAND: [f64; 3] = [0.2, 0.01, 0.01];
const A_LEAF: [f64; 3] = [1.0, 2.0, 0.05];
const AN_HOUR_HAND_TURNS: f32 = 360.0 / (12.0 * 3600.0);

struct Driven {
    yard: Yard,
    joint: Entity,
    held: Entity,
}

fn turning(turns: f32, most: f32) -> Hinge {
    Hinge {
        least: Some(0.0),
        most: Some(most),
        turns,
        strength: 500.0,
        ..Hinge::default()
    }
}

fn going(goes: f32, most: f32) -> Rail {
    Rail {
        least: Some(0.0),
        most: Some(most),
        goes,
        strength: 1e4,
        ..Rail::default()
    }
}

impl Driven {
    fn by(joint: impl Component, size: [f64; 3], gravity: f32) -> Self {
        let mut yard = Yard::empty();

        let body = Body {
            kilograms: Some(40.0),
            gravity,
            ..Body::default()
        };
        let joint = yard.put((at([0.0, 1.1, 0.0]), joint));

        let held = yard.put_in(joint, (at([size[0] / 2.0, 0.0, 0.0]), slab(size), body));

        Self { yard, joint, held }
    }

    fn turned(&self) -> f32 {
        self.yard.place(self.held).bearing
    }

    fn risen(&self) -> f64 {
        self.yard.at(self.held).y
    }

    fn sleeps(&self) -> bool {
        self.yard.world.get::<Moving>(self.held) == Some(&Moving::default())
    }

    fn told<T: Component<Mutability = Mutable>>(&mut self, change: impl FnOnce(&mut T)) {
        change(&mut self.yard.world.get_mut::<T>(self.joint).expect("the joint"));
    }
}

#[test]
fn a_slow_hinge_goes_on_for_a_minute_and_sleeps_at_its_limit() {
    for (turns, size) in [
        (1.0, A_LEAF),
        (0.1, A_CLOCK_HAND),
        (AN_HOUR_HAND_TURNS, A_CLOCK_HAND),
    ] {
        let mut driven = Driven::by(turning(turns, turns * 65.0), size, 1.0);

        driven.yard.steps(A_MINUTE);

        let after_a_minute = driven.turned() / turns;
        let went_on = !driven.sleeps();

        driven.yard.steps(A_MINUTE / 4);

        let at_its_limit = driven.turned() / turns;

        assert!((after_a_minute - 60.0).abs() < 1.0, "{after_a_minute}");
        assert!(went_on, "{turns}");
        assert!((at_its_limit - 65.0).abs() < 1.0, "{at_its_limit}");
        assert!(driven.sleeps(), "{turns}");
    }
}

#[test]
fn a_slow_rail_goes_on_for_a_minute_and_sleeps_at_its_limit() {
    for (goes, gravity) in [(0.04, 1.0), (0.04, 0.0), (0.001, 0.0), (0.000_05, 0.0)] {
        let mut driven = Driven::by(going(goes, goes * 65.0), A_LEAF, gravity);

        driven.yard.steps(A_MINUTE);

        let after_a_minute = driven.risen() / f64::from(goes);
        let went_on = !driven.sleeps();

        driven.yard.steps(A_MINUTE / 4);

        let at_its_limit = driven.risen() / f64::from(goes);

        assert!((after_a_minute - 60.0).abs() < 1.5, "{after_a_minute}");
        assert!(went_on, "{goes}");
        assert!((at_its_limit - 65.0).abs() < 1.0, "{at_its_limit}");
        assert!(driven.sleeps(), "{goes}");
    }
}

#[test]
fn a_brake_sleeps_and_a_motor_that_becomes_one_does_too() {
    let mut door = Driven::by(turning(0.0, 90.0), A_LEAF, 1.0);
    let mut lift = Driven::by(going(0.0, 3.0), A_LEAF, 1.0);

    door.yard.steps(A_SECOND * 2);
    lift.yard.steps(A_SECOND * 2);

    let slept = [door.sleeps(), lift.sleeps()];

    door.told::<Hinge>(|hinge| hinge.turns = 3.0);
    lift.told::<Rail>(|rail| rail.goes = 0.04);
    door.yard.steps(A_SECOND * 10);
    lift.yard.steps(A_SECOND * 10);

    let turned = door.turned();
    let risen = lift.risen();
    let awoke = [!door.sleeps(), !lift.sleeps()];

    door.told::<Hinge>(|hinge| hinge.turns = 0.0);
    lift.told::<Rail>(|rail| rail.goes = 0.0);
    door.yard.steps(A_SECOND * 2);
    lift.yard.steps(A_SECOND * 2);

    assert_eq!(slept, [true; 2]);
    assert!((turned - 30.0).abs() < 1.0, "{turned}");
    assert!((risen - 0.4).abs() < 0.02, "{risen}");
    assert_eq!(awoke, [true; 2]);
    assert_eq!([door.sleeps(), lift.sleeps()], [true; 2]);
    assert!((door.turned() - turned).abs() < 0.5, "{}", door.turned());
    assert!((lift.risen() - risen).abs() < 0.01, "{}", lift.risen());
}
