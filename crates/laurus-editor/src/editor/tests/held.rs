use std::fs;

use laurus_platform::{Key, Modifiers};
use laurus_runtime::Game;
use laurus_scene::Clock;

use super::{CONTROL, Driven, id};

const SCENE: &str = "laurus = \"scene\"
version = 1

[entities.cart]
script.file = \"cart.rhai\"

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";
const OTHER: &str = "laurus = \"scene\"
version = 1

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";
const COUNTS: &str = "let steps = 0;

fn each_step(seconds) {
    steps += 1;
    me.place = #{ at: vec(steps, 0, 0) };
}
";
const CONTROL_AND_SHIFT: Modifiers = Modifiers {
    shift: true,
    ..CONTROL
};

impl Driven {
    fn with_a_cart_that_counts(named: &str) -> Option<Self> {
        Self::with(named, |folder| {
            fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
            fs::write(folder.join("other.toml"), OTHER).expect("a scene");
            fs::write(folder.join("cart.rhai"), COUNTS).expect("a script");
        })
    }

    fn holds_or_lets_go(&mut self) {
        self.press_with(CONTROL, Key::F5);
    }

    fn leads_the_game_on(&mut self) {
        self.press_with(CONTROL_AND_SHIFT, Key::F5);
    }

    fn the_clock(&self) -> Clock {
        *self.stage.game.world.resource::<Clock>()
    }

    fn begins_to_play_and_is_held(named: &str) -> Option<Self> {
        let mut driven = Self::with_a_cart_that_counts(named)?;

        driven.press(Key::F5);
        driven.frame(&[]);
        driven.holds_or_lets_go();

        Some(driven)
    }
}

#[test]
fn a_game_held_goes_nowhere_is_led_on_by_one_step_and_goes_on_when_let_go() {
    let Some(mut driven) = Driven::begins_to_play_and_is_held("held-stepped") else {
        return;
    };

    let held = driven.the_clock();

    for _ in 0..10 {
        driven.frame(&[]);
    }

    assert_eq!(driven.the_clock(), held);
    assert!(!held.is_paused);
    assert!(!driven.editor.is_in_the_game);

    driven.leads_the_game_on();

    assert_eq!(driven.the_clock().steps, held.steps + 1);
    assert!(driven.stage.is_held());

    driven.holds_or_lets_go();
    driven.frame(&[]);

    assert!(!driven.stage.is_held());
    assert!(driven.editor.is_in_the_game);
    assert!(driven.the_clock().steps > held.steps + 1);
}

#[test]
fn a_game_that_is_held_is_stopped_and_played_again_let_go() {
    let Some(mut driven) = Driven::begins_to_play_and_is_held("held-stopped") else {
        return;
    };

    driven.press(Key::Escape);

    assert!(!driven.editor.bench.plays);
    assert!(!driven.stage.is_held());

    driven.press(Key::F5);

    assert!(driven.editor.bench.plays);
    assert!(!driven.editor.bench.is_held);
    assert!(!driven.stage.is_held());
}

#[test]
fn a_script_saved_while_the_game_is_held_is_taken_up_and_it_stays_held() {
    let Some(mut driven) = Driven::begins_to_play_and_is_held("held-rewritten") else {
        return;
    };

    let held = driven.the_clock();

    fs::write(
        driven.folder.join("cart.rhai"),
        COUNTS.replace("steps += 1", "steps += 10"),
    )
    .expect("a script");

    for _ in 0..10 {
        driven.frame(&[]);
    }

    assert!(driven.stage.is_held());
    assert_eq!(driven.the_clock(), held);
}

#[test]
fn a_scene_gone_over_to_while_held_begins_held() {
    let Some(mut driven) = Driven::begins_to_play_and_is_held("held-gone-over") else {
        return;
    };

    driven
        .stage
        .go_to("other.toml", Game::default())
        .expect("the other scene");

    for _ in 0..10 {
        driven.frame(&[]);
    }

    assert!(driven.stage.is_held());
    assert_eq!(driven.the_clock().steps, 0);

    driven.leads_the_game_on();

    assert_eq!(driven.the_clock().steps, 1);
}

#[test]
fn what_a_script_keeps_is_shown_of_the_one_chosen_while_it_is_held() {
    let Some(mut driven) = Driven::begins_to_play_and_is_held("held-kept") else {
        return;
    };

    driven.editor.bench.choose(&id("cart"), false);

    for _ in 0..30 {
        driven.frame(&[]);
    }

    let steps = driven.the_clock().steps;

    assert_eq!(
        driven.editor.bench.variables.rows(),
        [format!("steps: {steps}")]
    );
}
