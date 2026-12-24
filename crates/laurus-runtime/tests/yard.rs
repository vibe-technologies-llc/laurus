use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::Duration,
};

use bevy_ecs::{component::Component, entity::Entity};
use laurus_input::{Input, Now};
use laurus_physics::{Doing, Moving, Walker, Walking};
use laurus_runtime::{Folders, Game, Scenario, Taped};
use laurus_scene::{Clock, Flipbook, Id, Known, Place, Sprite, View};
use laurus_script::Faults;

const STEPS_A_SECOND: u32 = 60;
const A_STEP: Duration = Duration::from_nanos(1_000_000_000 / STEPS_A_SECOND as u64 + 1);
const LONGEST_RUN: usize = 60 * STEPS_A_SECOND as usize;
const STEPS_HELD_UP_BEFORE_A_LEAP: usize = 6;
const METRES_A_STEP_WHEN_HELD_UP: f64 = 0.01;
const THE_FAR_END: f64 = 31.0;
const THE_NEAR_END: f64 = -14.0;
const THE_LEFT_OF_THE_GROUND: f64 = -16.0;
const THE_BOTTOM_OF_THE_GROUND: f64 = -7.0;
const THE_FOOT_OF_THE_LADDER: [f64; 3] = [30.4, -4.0, 0.4];
const BESIDE_THE_CART: [f64; 3] = [37.2, -4.0, 0.4];
const ABOARD_THE_BOAT: [f64; 3] = [54.2, -3.75, 0.4];
const ROUND_OF_A_PORTER: [[f64; 2]; 4] = [[27.5, -1.0], [35.0, -4.0], [21.5, -2.0], [33.0, -4.0]];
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

    fn feet(&self) -> [f64; 2] {
        let [across, up, _] = self.has::<Place>("runner").at;

        [across, up]
    }

    fn does(&self) -> Doing {
        self.has::<Walking>("runner").does()
    }

    fn asks(&mut self, frames_a_second: u32, by: [f32; 2], leaps: bool) {
        let walks = Input::default().with(
            "walk",
            Now {
                held: true,
                by,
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
            passed: Duration::from_secs(1) / frames_a_second,
            steps: vec![input; 3],
            ..Taped::default()
        }]);
    }

    fn puts_the_runner_at(&mut self, at: [f64; 3]) {
        let runner = self.entity("runner");

        self.scenario
            .game
            .world
            .get_mut::<Place>(runner)
            .expect("a place")
            .at = at;
    }

    fn steps(&self) -> u64 {
        self.scenario.game.world.resource::<Clock>().steps
    }

    fn plays_steps(&mut self, frames_a_second: u32, steps: u64, asks: impl Fn(u64) -> Input) {
        let begins = self.steps();

        while self.steps() < begins + steps {
            let gone = self.steps() - begins;

            self.scenario.replay(&[Taped {
                passed: Duration::from_secs(1) / frames_a_second,
                steps: (gone..gone + 4).map(&asks).collect(),
                ..Taped::default()
            }]);
        }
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

#[test]
fn the_eyes_of_the_yard_show_the_runner_all_the_way_and_nothing_past_the_ends_of_the_ground() {
    let mut yard = Yard::begun();
    let mut last: Option<f64> = None;

    let mut looks = |yard: &Yard| {
        let view = yard.scenario.seen_from().expect("it is watched");
        let high = f64::from(view.flat.expect("it is flat").high);
        let half = high * 0.5 * 16.0 / 9.0;
        let [across, up] = yard.feet();

        let off = across - view.position.x;

        assert!(view.position.x - half >= THE_LEFT_OF_THE_GROUND - 1e-6);
        assert!(view.position.y - high * 0.5 >= THE_BOTTOM_OF_THE_GROUND - 1e-6);
        assert!(off.abs() < half - 0.5, "{off}");
        assert!((up - view.position.y).abs() < high * 0.5 - 0.4);

        if let Some(last) = last.replace(view.position.x) {
            assert!((view.position.x - last).abs() < 0.3);
        }

        view.position.x - half
    };

    looks(&yard);

    while yard.at() < THE_FAR_END {
        yard.goes(1.0);
        looks(&yard);
    }

    while yard.at() > THE_NEAR_END {
        yard.goes(-1.0);
        looks(&yard);
    }

    assert!((looks(&yard) - THE_LEFT_OF_THE_GROUND).abs() < 1e-6);
}

#[test]
fn the_ladder_of_the_yard_is_climbed_to_its_walkway_and_that_dropped_through_alike_at_any_rate() {
    for frames_a_second in [30, 60, 240] {
        let mut yard = Yard::begun();

        let runner = yard.entity("runner");
        let entities = &mut yard.scenario.game.world;

        entities.get_mut::<Place>(runner).expect("a place").at = THE_FOOT_OF_THE_LADDER;

        for _ in 0..frames_a_second / 4 {
            yard.asks(frames_a_second, [0.0; 2], false);
        }

        let mut climbs = 0;

        while yard.does() != Doing::OnFoot || climbs == 0 {
            yard.asks(frames_a_second, [0.0, 1.0], false);
            climbs += 1;

            assert!(climbs < frames_a_second * 4, "{:?}", yard.feet());
        }

        let seconds = f64::from(climbs) / f64::from(frames_a_second);
        let [across, atop] = yard.feet();

        assert!((atop + 1.0).abs() < 0.02, "{frames_a_second}: {atop}");
        assert!(
            (across - THE_FOOT_OF_THE_LADDER[0]).abs() < 0.01,
            "{across}"
        );
        assert!(
            (seconds - 1.35).abs() < 0.05,
            "{frames_a_second}: {seconds}"
        );

        while yard.at() > 28.5 {
            yard.asks(frames_a_second, [-1.0, 0.0], false);
        }

        for _ in 0..frames_a_second / 2 {
            yard.asks(frames_a_second, [0.0; 2], false);
        }

        let [_, on_the_walkway] = yard.feet();

        while yard.does() == Doing::OnFoot {
            yard.asks(frames_a_second, [0.0, -1.0], true);
        }

        while yard.does() != Doing::OnFoot {
            yard.asks(frames_a_second, [0.0; 2], false);
        }

        let [_, on_the_plank_below] = yard.feet();

        assert!((on_the_walkway + 1.0).abs() < 0.02, "{on_the_walkway}");
        assert!(
            (on_the_plank_below + 2.0).abs() < 0.02,
            "{on_the_plank_below}"
        );

        yard.nothing_is_amiss();
    }
}

fn drives(step: u64) -> Input {
    let pressed = |is_pressed: bool| Now {
        held: is_pressed,
        pressed: is_pressed,
        ..Now::default()
    };
    let steer = match step {
        20..200 => 1.0,
        250..440 => -1.0,
        _ => 0.0,
    };

    Input::default()
        .with("get-in", pressed(step == 10))
        .with("get-out", pressed(step == 580))
        .with(
            "handbrake",
            pressed((200..250).contains(&step) || step >= 440),
        )
        .with(
            "steer",
            Now {
                held: steer != 0.0,
                by: [steer, 0.0],
                ..Now::default()
            },
        )
}

#[test]
fn the_cart_of_the_yard_is_driven_and_its_boat_sailed_there_and_back_alike_at_any_rate() {
    for (craft, begins, far) in [
        ("cart", BESIDE_THE_CART, 3.0),
        ("boat", ABOARD_THE_BOAT, 2.0),
    ] {
        let ends = [30, 60, 240].map(|frames_a_second| {
            let mut yard = Yard::begun();

            let stood = yard.has::<Place>(craft).at;

            yard.puts_the_runner_at(begins);
            yard.plays_steps(frames_a_second, 200, drives);

            let gone = yard.has::<Place>(craft).at;

            assert!(gone[0] > stood[0] + far, "{craft} {gone:?}");
            assert!(!yard.has::<Sprite>(craft).flips_across);

            yard.plays_steps(frames_a_second, 240, |step| drives(step + 200));

            let back = yard.has::<Place>(craft).at;

            assert!(back[0] < gone[0] - 1.0, "{craft} {gone:?} {back:?}");
            assert!(yard.has::<Sprite>(craft).flips_across);

            yard.plays_steps(frames_a_second, 200, |step| drives(step + 440));
            yard.nothing_is_amiss();

            (
                yard.has::<Place>(craft).clone(),
                yard.has::<Place>("runner").clone(),
            )
        });
        let [cart, runner] = [&ends[0].0, &ends[0].1];

        assert!(
            (cart.at[0] - runner.at[0]).abs() < 2.6,
            "{cart:?} {runner:?}"
        );
        assert_eq!(ends[0], ends[1], "{craft}");
        assert_eq!(ends[1], ends[2], "{craft}");
    }
}

fn shoves_what_lies_there(step: u64) -> Input {
    Input::default().with(
        "walk",
        Now {
            held: step < 150,
            by: [if step < 150 { 1.0 } else { 0.0 }, 0.0],
            ..Now::default()
        },
    )
}

#[test]
fn the_crates_of_the_yard_are_shoved_along_and_come_to_rest_alike_at_any_rate() {
    let ends = [30, 60, 240].map(|frames_a_second| {
        let mut yard = Yard::begun();

        yard.plays_steps(frames_a_second, 60, |_| Input::default());

        let stood = yard.has::<Place>("crate").at;

        yard.plays_steps(frames_a_second, 510, shoves_what_lies_there);
        yard.nothing_is_amiss();

        let shoved = yard.has::<Place>("crate").at;

        assert!(shoved[0] > stood[0] + 0.5, "{stood:?} {shoved:?}");
        assert_eq!(shoved[2], stood[2]);

        for id in ["crate", "crate-atop", "barrel"] {
            assert_eq!(yard.has::<Moving>(id), &Moving::default(), "{id}");
        }

        ["crate", "crate-atop", "barrel", "runner"].map(|id| yard.has::<Place>(id).clone())
    });

    assert_eq!(ends[0], ends[1]);
    assert_eq!(ends[1], ends[2]);
}

#[test]
fn the_porters_of_the_yard_make_their_rounds_by_the_ladder_and_down_through_the_walkway_past_one_another()
 {
    let mut yard = Yard::begun();
    let mut played = BTreeSet::new();
    let mut have_made_room = false;
    let mut left = ["porter", "other-porter"].map(|id| (id, ROUND_OF_A_PORTER.to_vec()));

    for _ in 0..2 * LONGEST_RUN {
        yard.asks(STEPS_A_SECOND, [0.0; 2], false);

        for (id, left) in &mut left {
            played.insert(yard.has::<Flipbook>(id).clip.clone());
            have_made_room |= yard.has::<Walker>(id).lets_by;

            let at = yard.has::<Place>(id).at;

            left.retain(|[across, up]| (at[0] - across).abs() >= 0.4 || (at[1] - up).abs() >= 0.05);
        }

        if have_made_room && left.iter().all(|(_, left)| left.is_empty()) {
            break;
        }
    }

    yard.nothing_is_amiss();

    assert!(have_made_room);
    assert!(left.iter().all(|(_, left)| left.is_empty()), "{left:?}");
    assert_eq!(
        played.iter().map(String::as_str).collect::<Vec<_>>(),
        ["falls", "leaps", "stands", "walks"]
    );
}
