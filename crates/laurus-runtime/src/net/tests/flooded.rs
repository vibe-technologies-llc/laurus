use laurus_physics::Basins;
use laurus_scene::Place;

use super::{
    middle::FOUL,
    played::{Played, someone},
};
use crate::{
    breaking::tests::{entity, scene_of},
    flooding::tests::{A_LOCK, begun, holds, level},
    game::Game,
};

fn a_lock_for_two() -> Game {
    let mut scene = scene_of(A_LOCK);

    scene.entities.extend(
        someone(1, [12.0, 0.0, 0.0])
            .into_iter()
            .chain(someone(2, [12.0, 0.0, 3.0])),
    );
    begun(&scene, "")
}

#[test]
fn who_joined_sees_the_levels_of_the_host_and_runs_no_water_of_their_own() {
    let mut played = Played::by(a_lock_for_two(), a_lock_for_two(), FOUL);

    played.is_seated();

    let theirs = entity(&played.guest, "gate");

    played
        .guest
        .world
        .get_mut::<Place>(theirs)
        .expect("a place")
        .at[1] = 3.5;
    played.frames(20);

    assert_eq!(holds(&played.guest, "cellar"), 0.0);

    let gate = entity(&played.host, "gate");

    played
        .host
        .world
        .get_mut::<Place>(gate)
        .expect("a place")
        .at[1] = 3.5;

    let mut furthest: f64 = 0.0;

    for _ in 0..300 {
        played.frame();

        let apart = level(&played.host, "cellar") - level(&played.guest, "cellar");

        furthest = furthest.max(apart.abs());
    }

    let runs = |game: &Game| {
        game.world
            .resource::<Basins>()
            .runs_through(entity(game, "doorway"))
            .map(|ran| ran.metres_a_second)
    };

    assert!(level(&played.host, "cellar") > 0.5);
    assert!(furthest < 0.12, "{furthest}");
    assert!(runs(&played.guest).is_some());

    played.frames(1500);

    let [host, guest] = [&played.host, &played.guest].map(|game| holds(game, "cellar"));

    assert!((host - guest).abs() < 1e-3, "{host} and {guest}");
}
