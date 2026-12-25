use std::collections::HashSet;

use bevy_ecs::{entity::Entity, world::World};
use laurus_scene::{Clock, Id};
use toml::Value;

use super::{MOST_ASKED_IN_A_STEP, Sheltered, whose_turn_it_is};

const MANY: usize = 50;
const TURNS: usize = MANY.div_ceil(MOST_ASKED_IN_A_STEP);

fn share(sheltered: &Sheltered) -> f64 {
    sheltered.share_of_the_wind().expect("it is known")
}

fn many() -> (World, Vec<Entity>) {
    let mut world = World::new();

    world.init_resource::<Clock>();

    let many = (0..MANY)
        .map(|number| {
            let id = Id::new(&format!("flag-{number}")).expect("an id");

            world.spawn(id).id()
        })
        .collect();

    (world, many)
}

#[test]
fn many_are_asked_about_in_turn_and_never_more_than_so_many_in_a_step() {
    let (mut world, many) = many();
    let mut backward = many.clone();
    let mut asked = HashSet::new();

    backward.reverse();

    for _ in 0..TURNS {
        let turn = whose_turn_it_is(&world, &many, MOST_ASKED_IN_A_STEP);

        assert!(turn.len() <= MOST_ASKED_IN_A_STEP);
        assert_eq!(
            whose_turn_it_is(&world, &backward, MOST_ASKED_IN_A_STEP),
            turn
        );

        asked.extend(turn);
        world.resource_mut::<Clock>().steps += 1;
    }

    assert_eq!(asked.len(), MANY);
}

#[test]
fn a_shelter_is_asked_of_again_only_once_what_is_upwind_changed_and_the_wind_comes_slowly() {
    let mut sheltered = Sheltered::default();
    let mut asked = 0;

    for (as_it_was, share) in [(1, 0.0), (1, 0.0), (2, 1.0), (2, 1.0)] {
        sheltered.is_told(as_it_was, || {
            asked += 1;
            share
        });
        sheltered.eases();
    }

    assert_eq!(asked, 2);
    assert!((share(&sheltered) - 2.0 / 60.0).abs() < 1e-3);

    for _ in 0..60 {
        sheltered.eases();
    }

    assert_eq!(share(&sheltered).to_bits(), 1.0_f64.to_bits());
}

#[test]
fn a_share_of_the_wind_is_read_back_as_it_was_written_and_none_that_is_broken() {
    let sheltered = Sheltered::read(&Value::Float(0.375)).expect("a share");

    assert_eq!(sheltered.written(), Some(Value::Float(0.375)));
    assert_eq!(Sheltered::default().written(), None);

    for broken in [-0.1, 1.1, f64::NAN, f64::INFINITY] {
        assert_eq!(Sheltered::read(&Value::Float(broken)), None, "{broken}");
    }

    assert_eq!(Sheltered::read(&Value::Boolean(true)), None);
}
