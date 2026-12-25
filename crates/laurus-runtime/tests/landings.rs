use std::{path::Path, time::Duration};

use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_runtime::{Game, Motion, Scenario};
use laurus_scene::{Id, Known, Standing};
use laurus_script::Faults;

use crate::staging::Scratch;

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const FRAMES_OF_A_ROUND: usize = 6 * 60;
const FRAMES_UNTIL_ALL_HAVE_LANDED: usize = 4 * 60;
const METRES_OFF_AT_MOST: f64 = 0.03;

fn named(scenario: &Scenario, name: &str) -> Entity {
    scenario
        .game
        .world
        .resource::<Known>()
        .entity(&Id::new(name).expect("an id"))
        .expect("an entity")
}

fn stands(scenario: &Scenario, name: &str) -> DVec3 {
    scenario
        .game
        .world
        .get::<Standing>(named(scenario, name))
        .expect("it stands somewhere")
        .at
}

#[test]
fn everyone_of_the_sample_comes_to_what_they_step_up_to_round_after_round() {
    let scratch = Scratch::with_a_scene();
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/touches.toml");

    let mut scenario = Scenario::open_undrawn(&sample, &scratch.folders(), None, Game::default())
        .expect("the sample plays");

    for round in 0..3 {
        for _ in 0..FRAMES_UNTIL_ALL_HAVE_LANDED {
            scenario.advance(A_SIXTIETH, &[]);
        }

        let faults = &scenario.game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");

        for (walker, model, target) in [
            ("walker", "walks", "mark"),
            ("climber", "climbs", "top"),
            ("boarder", "boards", "deck"),
        ] {
            let off = stands(&scenario, walker) - stands(&scenario, target);
            let model = named(&scenario, model);
            let clip = scenario
                .game
                .world
                .get::<Motion>(model)
                .map(|motion| motion.clip.as_str());

            assert!(off.length() < METRES_OFF_AT_MOST, "{round}: {walker} {off}");
            assert_eq!(clip, Some("stand"));
        }

        for _ in FRAMES_UNTIL_ALL_HAVE_LANDED..FRAMES_OF_A_ROUND {
            scenario.advance(A_SIXTIETH, &[]);
        }
    }
}
