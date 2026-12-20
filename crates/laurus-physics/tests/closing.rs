use bevy_ecs::entity::Entity;
use glam::Vec3;
use laurus_physics::{Body, Hinge, Moving};
use laurus_scene::Place;

use crate::yard::{A_SECOND, Yard, at, slab};

const SHUT: f32 = 0.2;

struct Door {
    yard: Yard,
    hinge: Entity,
    leaf: Entity,
}

fn closed_by(slowed: f32) -> Hinge {
    Hinge {
        rests_at: Some(0.0),
        slowed,
        ..Hinge::default()
    }
}

fn weighing(kilograms: f32) -> Body {
    Body {
        kilograms: Some(kilograms),
        spin_drag: 0.0,
        ..Body::default()
    }
}

fn open_by(bearing: f32) -> Place {
    let (across, along) = f64::from(bearing).to_radians().sin_cos();

    Place {
        at: [along * 0.5, 0.0, across * 0.5],
        bearing,
        ..Place::default()
    }
}

impl Door {
    fn hung(hinge: Hinge, bearing: f32, leaf: Body) -> Self {
        let mut yard = Yard::with_ground();

        let hinge = yard.put((at([0.0, 1.1, 0.0]), hinge));
        let leaf = yard.put_in(hinge, (open_by(bearing), slab([1.0, 2.0, 0.05]), leaf));

        yard.steps(1);

        Self { yard, hinge, leaf }
    }

    fn pushed(self, spin: f32) -> Self {
        let spin = Vec3::NEG_Y * spin;
        let velocity = spin.cross(self.yard.at(self.leaf).as_vec3());

        self.moving_as(Moving { velocity, spin })
    }

    fn moving_as(mut self, moves: Moving) -> Self {
        *self
            .yard
            .world
            .get_mut::<Moving>(self.leaf)
            .expect("moving") = moves;
        self
    }

    fn stands(&self) -> f32 {
        self.yard.place(self.leaf).bearing
    }

    fn is_still(&self) -> bool {
        self.yard.world.get::<Moving>(self.leaf) == Some(&Moving::default())
    }

    fn swings_for(&mut self, seconds: usize) -> Vec<f32> {
        (0..seconds * A_SECOND)
            .map(|_| {
                self.yard.steps(1);
                self.stands()
            })
            .collect()
    }

    fn told(&mut self, change: impl FnOnce(&mut Hinge)) {
        change(
            &mut self
                .yard
                .world
                .get_mut::<Hinge>(self.hinge)
                .expect("a hinge"),
        );
    }
}

fn least(of: &[f32]) -> f32 {
    of.iter().copied().fold(f32::MAX, f32::min)
}

fn most(of: &[f32]) -> f32 {
    of.iter().copied().fold(f32::MIN, f32::max)
}

#[test]
fn a_door_with_a_closer_shuts_from_either_side_and_lies_still() {
    for bearing in [90.0, -90.0] {
        let mut door = Door::hung(closed_by(1.0), bearing, weighing(40.0));

        let went: Vec<f32> = door
            .swings_for(20)
            .iter()
            .map(|stands| stands * bearing.signum())
            .collect();

        assert!(least(&went) > -SHUT, "{}", least(&went));
        assert!(door.stands().abs() < SHUT, "{}", door.stands());
        assert!(door.is_still());
    }
}

#[test]
fn a_closer_slows_a_light_door_and_a_heavy_one_by_the_same_share() {
    let share_swung_past =
        |slowed: f64| (-slowed * std::f64::consts::PI / (1.0 - slowed * slowed).sqrt()).exp();

    for kilograms in [5.0, 50.0, 500.0] {
        for slowed in [0.1_f32, 0.3, 0.6] {
            let mut door = Door::hung(closed_by(slowed), 60.0, weighing(kilograms));

            let went = door.swings_for(12);
            let swung_past = f64::from(-least(&went) / 60.0);
            let expected = share_swung_past(f64::from(slowed));

            assert!(
                (swung_past - expected).abs() < 0.03,
                "{kilograms} kg slowed {slowed}: {swung_past} for {expected}"
            );
        }
    }
}

#[test]
fn a_saloon_door_swings_through_ever_less_and_comes_to_rest() {
    let mut door = Door::hung(closed_by(0.2), 0.0, weighing(20.0)).pushed(4.0);

    let first = door.swings_for(3);
    let then = door.swings_for(6);
    let at_last = door.swings_for(20);

    assert!(most(&first) > 40.0 && least(&first) < -20.0, "{first:?}");
    assert!(most(&then) < most(&first) / 2.0, "{}", most(&then));
    assert!(most(&at_last[A_SECOND * 10..]) < SHUT);
    assert!(least(&at_last[A_SECOND * 10..]) > -SHUT);
    assert!(door.is_still());
}

#[test]
fn a_closer_keeps_within_the_limits_and_presses_what_rests_past_them_against_its_stop() {
    for rests_at in [0.0, -30.0] {
        let hinge = Hinge {
            least: Some(0.0),
            most: Some(80.0),
            rests_at: Some(rests_at),
            ..closed_by(0.1)
        };

        let mut door = Door::hung(hinge, 40.0, weighing(40.0)).pushed(6.0);

        let went = door.swings_for(20);

        assert!((78.0..82.0).contains(&most(&went)), "{}", most(&went));
        assert!(least(&went) > -2.0, "{}", least(&went));
        assert!(door.stands().abs() < SHUT, "{}", door.stands());
        assert!(door.is_still());
    }
}

#[test]
fn a_motor_has_the_last_word_over_a_closer_while_it_has_any_strength() {
    let mut door = Door::hung(
        Hinge {
            most: Some(90.0),
            turns: 90.0,
            strength: 500.0,
            ..closed_by(1.0)
        },
        0.0,
        weighing(40.0),
    );

    door.swings_for(3);

    let driven_open = door.stands();

    door.told(|hinge| hinge.turns = 0.0);
    door.swings_for(5);

    let held_open = door.stands();

    door.told(|hinge| hinge.strength = 0.0);
    door.swings_for(20);

    assert!((driven_open - 90.0).abs() < 2.0, "{driven_open}");
    assert!((held_open - driven_open).abs() < 1.0, "{held_open}");
    assert!(door.stands().abs() < SHUT, "{}", door.stands());
}

#[test]
fn a_door_held_open_by_what_stands_in_its_way_shuts_once_that_is_gone() {
    let mut door = Door::hung(closed_by(1.0), 60.0, weighing(40.0));

    let crate_in_the_way =
        door.yard
            .put((at([0.9, 0.5, 0.25]), slab([0.3, 1.0, 0.3]), weighing(300.0)));

    door.swings_for(20);

    let held_at = door.stands();
    let was_still = door.is_still();

    door.yard.world.despawn(crate_in_the_way);
    door.swings_for(20);

    assert!(held_at > 10.0, "{held_at}");
    assert!(was_still);
    assert!(door.stands().abs() < SHUT, "{}", door.stands());
}

#[test]
fn a_door_put_back_half_way_shuts_as_the_one_that_went_on() {
    let hinge = Hinge {
        least: Some(-10.0),
        most: Some(100.0),
        ..closed_by(0.4)
    };
    let mut goes_on = Door::hung(hinge.clone(), 90.0, weighing(40.0));

    goes_on.swings_for(1);

    let stands = goes_on.stands();
    let moves = *goes_on
        .yard
        .world
        .get::<Moving>(goes_on.leaf)
        .expect("moving");

    let mut comes_back = Door::hung(hinge, stands, weighing(40.0)).moving_as(moves);

    let one = goes_on.swings_for(10);
    let other = comes_back.swings_for(10);

    assert!(stands > 20.0 && stands < 88.0, "{stands}");

    for (one, other) in one.iter().zip(&other) {
        assert!((one - other).abs() < 2.0, "{one} and {other}");
    }

    assert!((goes_on.stands() - comes_back.stands()).abs() < 0.01);
}
