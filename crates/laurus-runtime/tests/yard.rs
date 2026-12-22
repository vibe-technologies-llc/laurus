use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::Duration,
};

use bevy_ecs::{component::Component, entity::Entity};
use laurus_input::{Input, Now};
use laurus_physics::{Doing, Walking};
use laurus_runtime::{Folders, Game, Scenario, Taped};
use laurus_scene::{Flipbook, Id, Known, Place, Sprite, View};
use laurus_script::Faults;

const STEPS_A_SECOND: u32 = 60;
const A_STEP: Duration = Duration::from_nanos(1_000_000_000 / STEPS_A_SECOND as u64 + 1);
const LONGEST_RUN: usize = 60 * STEPS_A_SECOND as usize;
const STEPS_HELD_UP_BEFORE_A_LEAP: usize = 6;
const METRES_A_STEP_WHEN_HELD_UP: f64 = 0.01;
const THE_FAR_END: f64 = 31.0;
const THE_NEAR_END: f64 = -14.0;
const LOOSE: [&str; 4] = ["crate", "crate-atop", "barrel", "swing-plank"];

struct Yard {
    scenario: Scenario,
    held_up: usize,
    played: BTreeSet<String>,
}

fn folders() -> Folders {
    let nowhere = Path::new(env!("CARGO_TARGET_TMPDIR")).join("yard");

    Folders {
        sources: nowhere.join("sources"),
        library: nowhere.join("library"),
        saves: nowhere.join("saves"),
        packs: nowhere.join("packs"),
        settings: nowhere.join("settings"),
        upscalers: nowhere,
    }
}

fn the_yard() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/yard.toml")
}

impl Yard {
    fn begun() -> Self {
        let mut scenario =
            Scenario::open(&the_yard(), &folders(), Game::default()).expect("the yard opens");

        scenario.advance(A_STEP, &[]);

        Self {
            scenario,
            held_up: 0,
            played: BTreeSet::new(),
        }
    }

    fn entity(&self, id: &str) -> Entity {
        self.scenario
            .game
            .world
            .resource::<Known>()
            .entity(&Id::new(id).expect("an id"))
            .expect("known")
    }

    fn has<T: Component>(&self, id: &str) -> &T {
        self.scenario
            .game
            .world
            .get(self.entity(id))
            .expect("what has one")
    }

    fn at(&self) -> f64 {
        self.has::<Place>("runner").at[0]
    }

    fn high(&self) -> f32 {
        self.has::<View>("eyes").high.expect("a height of its own")
    }

    fn depths(&self) -> Vec<f64> {
        LOOSE
            .iter()
            .chain(&["runner"])
            .map(|id| self.has::<Place>(id).at[2])
            .collect()
    }

    fn goes(&mut self, across: f32) {
        let before = self.at();
        let leaps = self.held_up >= STEPS_HELD_UP_BEFORE_A_LEAP
            && self.has::<Walking>("runner").does() == Doing::OnFoot;

        let walks = Input::default().with(
            "walk",
            Now {
                held: true,
                by: [across, 0.0],
                ..Now::default()
            },
        );
        let input = if leaps {
            walks.with(
                "leap",
                Now {
                    held: true,
                    pressed: true,
                    ..Now::default()
                },
            )
        } else {
            walks
        };

        self.scenario.replay(&[Taped {
            passed: A_STEP,
            steps: vec![input; 2],
            ..Taped::default()
        }]);

        self.held_up = if !leaps && (self.at() - before).abs() < METRES_A_STEP_WHEN_HELD_UP {
            self.held_up + 1
        } else {
            0
        };

        let clip = self.has::<Flipbook>("runner").clip.clone();

        self.played.insert(clip);
    }

    fn nothing_is_amiss(&self) {
        let faults = &self.scenario.game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");
    }

    fn goes_until(&mut self, across: f32, is_there: impl Fn(f64) -> bool) {
        let mut steps = 0;

        while !is_there(self.at()) {
            self.goes(across);
            steps += 1;

            assert!(steps < LONGEST_RUN, "stuck at {}", self.at());
        }
    }
}

#[test]
fn the_yard_is_run_and_leapt_through_to_its_end_and_back_within_its_plane() {
    let mut yard = Yard::begun();

    let depths = yard.depths();
    let stood = yard.high();

    yard.goes_until(1.0, |at| at > THE_FAR_END);
    yard.nothing_is_amiss();

    assert!(!yard.has::<Sprite>("runner").flips_across);
    assert!(yard.high() > stood);
    assert_eq!(yard.depths(), depths);

    yard.goes_until(-1.0, |at| at < THE_NEAR_END);
    yard.nothing_is_amiss();

    assert!(yard.has::<Sprite>("runner").flips_across);
    assert_eq!(yard.depths(), depths);
    assert_eq!(
        yard.played.iter().map(String::as_str).collect::<Vec<_>>(),
        ["falls", "leaps", "stands", "walks"]
    );
}
