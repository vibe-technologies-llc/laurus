use laurus_physics::Breaks;
use laurus_scene::{Hidden, Resting};

use super::{begun, entity, mind, put, steps};
use crate::game::Game;

const A_LOOKOUT: &str = r#"
[entities.lookout]
place.at = [0.0, 0.02, 0.0]
walker = {}
mind = { view = 360.0, sight = 40.0, watches_all = "thief" }

[entities.lookout-waits]
parent = "lookout"
intent = { name = "waits", begins = true }

[entities.near]
place.at = [0.0, 0.02, -6.0]
walker = {}
known_as.names = ["thief"]

[entities.middle]
place.at = [7.5, 0.02, 0.0]
walker = {}
known_as.names = ["guest", "thief"]

[entities.far]
place.at = [0.0, 0.02, 9.0]
walker = {}
known_as.names = ["thief"]

[entities.bystander]
place.at = [-6.0, 0.02, -2.0]
walker = {}
person = { is_played = true }
"#;

const A_SCREEN_BEFORE_THE_NEAR: &str = r#"
[entities.screen]
place.at = [0.0, 1.0, -3.5]
solid.size = [4.0, 4.0, 0.5]
"#;

fn has(game: &mut Game) -> String {
    steps(game, 3);

    mind(game, "lookout").has
}

#[test]
fn the_nearest_of_all_of_a_name_that_is_seen_is_had_and_another_once_it_is_hidden_or_gone() {
    let mut game = begun(A_LOOKOUT);

    assert_eq!(has(&mut game), "near");

    let near = entity(&game, "near");

    game.world
        .entity_mut(near)
        .insert(Hidden { is_hidden: true });

    assert_eq!(has(&mut game), "middle");

    let middle = entity(&game, "middle");

    game.world.entity_mut(middle).insert(Resting::default());

    assert_eq!(has(&mut game), "far");

    game.world.entity_mut(middle).remove::<Resting>();

    assert_eq!(has(&mut game), "far");

    let far = entity(&game, "far");

    game.world.despawn(far);

    assert_eq!(has(&mut game), "middle");

    game.world.entity_mut(middle).insert(Breaks {
        is_broken: true,
        ..Breaks::default()
    });

    assert_eq!(has(&mut game), "");
}

#[test]
fn a_farther_one_that_is_seen_is_had_before_a_nearer_one_that_is_not() {
    let mut game = begun(&format!("{A_LOOKOUT}{A_SCREEN_BEFORE_THE_NEAR}"));

    assert_eq!(has(&mut game), "middle");
}

#[test]
fn two_that_are_as_near_as_each_other_do_not_take_turns_at_being_had() {
    let mut game = begun(A_LOOKOUT);

    put(&mut game, "far", [0.0, 0.02, 6.2]);

    let first = has(&mut game);

    for round in 0..20 {
        let near = if round % 2 == 0 { 6.4 } else { 5.8 };

        put(&mut game, "near", [0.0, 0.02, -near]);

        assert_eq!(has(&mut game), first);
    }

    put(&mut game, "far", [0.0, 0.02, 3.0]);

    assert_eq!(has(&mut game), "far");
}

#[test]
fn a_name_that_nobody_is_known_as_watches_nobody_and_one_named_alone_wins_over_it() {
    let mut game = begun(&A_LOOKOUT.replace("watches_all = \"thief\"", "watches_all = \"nobody\""));

    assert_eq!(has(&mut game), "");
    assert_eq!(mind(&game, "lookout").seen_at, None);

    let mut game = begun(&A_LOOKOUT.replace(
        "watches_all = \"thief\"",
        "watches_all = \"thief\", watches = \"far\"",
    ));

    steps(&mut game, 3);

    assert_eq!(mind(&game, "lookout").has, "");
    assert!(mind(&game, "lookout").seen_at.is_some_and(|at| at[2] > 8.0));
}
