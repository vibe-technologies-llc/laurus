use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::Duration,
};

use laurus_runtime::{Game, Scenario, Systems};
use laurus_scene::{Id, Standing};
use laurus_script::Faults;

use crate::staging::Scratch;

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const FRAMES_PLAYED: usize = 10 * 60;
const SAMPLES: [&str; 14] = [
    "arrival.toml",
    "breaking.toml",
    "car.toml",
    "cloths.toml",
    "crowd.toml",
    "fabrics.toml",
    "gale.toml",
    "lock.toml",
    "polished.toml",
    "ragdoll.toml",
    "rubble.toml",
    "watch.toml",
    "weather.toml",
    "wreck.toml",
];

fn the_sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scenes")
        .join(name)
}

fn where_all_stands_once(systems: Systems, sample: &str) -> BTreeMap<Id, Standing> {
    let scratch = Scratch::with_a_scene();
    let mut game = Game::default();

    game.runs_systems(systems);

    let mut scenario =
        Scenario::open(&the_sample(sample), &scratch.folders(), game).expect("the sample plays");

    for _ in 0..FRAMES_PLAYED {
        scenario.advance(A_SIXTIETH, &[]);
    }

    let world = &mut scenario.game.world;
    let faults = &world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{sample}: {faults:?}");

    world
        .query::<(&Id, &Standing)>()
        .iter(world)
        .map(|(id, standing)| (id.clone(), *standing))
        .collect()
}

#[test]
fn systems_that_run_side_by_side_make_the_world_they_make_in_turn() {
    for sample in SAMPLES {
        let [side_by_side, in_turn] = [Systems::SideBySide, Systems::InTurn]
            .map(|systems| where_all_stands_once(systems, sample));

        assert!(!in_turn.is_empty(), "{sample}");
        assert_eq!(side_by_side, in_turn, "{sample}");
    }
}
