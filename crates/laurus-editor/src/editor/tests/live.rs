use std::{fs, thread, time::Duration};

use egui::{accesskit::Action, vec2};
use glam::DVec3;
use laurus_platform::{Key, Press};
use laurus_scene::{Id, Lamp, Place};

use super::{
    CONTROL, Driven,
    aloud::{labels, one_that_starts},
    button, id,
    looks::WINDOWS,
    moved,
};
use crate::panels::beside::TAKEN_AS_IT_RUNS_ON;

const YARD: &str = "laurus = \"scene\"
version = 1

[entities.ball]
place.at = [0.0, 100.0, 0.0]
solid = { size = [0.4, 0.4, 0.4], density = 100.0 }
body = {}

[entities.lamp]
place.at = [2.0, 100.0, 0.0]
lamp = { lumens = 500.0, kelvin = 3000.0 }
script.file = \"warms.rhai\"

[entities.post]
place.at = [-2.0, 100.0, 0.0]

[entities.view]
place.at = [0.0, 100.0, 6.0]
view = {}
";
const WARMS: &str = "let steps = 0;

fn begins() {
    me.lamp.kelvin = 2000.0;
    me.place.at = vec(2.0, 101.0, 0.0);
}

fn each_step(seconds) {
    steps += 1;
}
";
const WHERE_IT_COUNTS: usize = 9;

const LAND: &str = "laurus = \"scene\"
version = 1

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}

[entities.near]
from = \"village.toml\"
region.reach = 50.0

[entities.far]
from = \"village.toml\"
place.at = [5000.0, 0.0, 0.0]
region.reach = 50.0
";
const VILLAGE: &str = "laurus = \"scene\"
version = 1

[entities.lamp]
place.at = [0.0, 1.0, 0.0]
lamp.lumens = 40.0
";
const LONGEST_A_REGION_COMES_IN: usize = 500;

impl Driven {
    fn of_a_yard(named: &str) -> Option<Self> {
        Self::with(named, |folder| {
            fs::write(folder.join("scene.toml"), YARD).expect("a scene");
            fs::write(folder.join("warms.rhai"), WARMS).expect("a script");
        })
    }

    fn at_play_in_a_yard(named: &str) -> Option<Self> {
        let mut driven = Self::of_a_yard(named)?;

        driven.is_played_from_the_editor();

        Some(driven)
    }

    fn is_played_from_the_editor(&mut self) {
        self.press(Key::F5);
        self.press(Key::Escape);

        for _ in 0..4 {
            self.frame(&[]);
        }

        assert!(self.editor.bench.plays && !self.editor.is_in_the_game);
    }

    fn is_solid_in_the_game(&self, word: &str) -> bool {
        self.stage
            .held_in_the_game(&id(word))
            .is_some_and(|held| held.written.parts.contains_key("solid"))
    }

    fn stands_in_the_game_at(&self, word: &str) -> DVec3 {
        self.stage
            .standing_of(&id(word))
            .expect("it is in the game")
            .at
    }

    fn lit_in_the_game(&self, word: &str) -> [f32; 2] {
        let held = self.stage.held_in_the_game(&id(word));
        let lamp: Lamp = held.expect("a lamp").written.part().expect("a lamp");

        [lamp.lumens, lamp.kelvin]
    }

    fn waits_for_a_region(&mut self, holds: impl Fn(&Self) -> bool) {
        for _ in 0..LONGEST_A_REGION_COMES_IN {
            if holds(self) {
                return;
            }

            thread::sleep(Duration::from_millis(5));
            self.frame(&[]);
        }

        panic!("it never came to that");
    }
}

#[test]
fn a_lamp_dimmed_in_the_inspector_is_dimmed_in_the_game_and_the_rest_is_as_the_game_has_it() {
    let Some(mut driven) = Driven::at_play_in_a_yard("live-lamp") else {
        return;
    };
    let opened = driven.document().scene().clone();

    driven.editor.choose("lamp").expect("a lamp");
    driven.frame(&[]);

    assert_eq!(driven.lit_in_the_game("lamp"), [500.0, 2000.0]);

    driven.writes_over("500", "200");
    driven.press(Key::Enter);

    assert_eq!(driven.lit_in_the_game("lamp"), [200.0, 2000.0]);
    assert_eq!(driven.stands_in_the_game_at("lamp").y, 101.0);
    assert_eq!(driven.place("lamp").at, [2.0, 100.0, 0.0]);

    let lamp: Lamp = driven.document().scene().entities[&id("lamp")]
        .part()
        .expect("a lamp");

    assert_eq!([lamp.lumens, lamp.kelvin], [200.0, 3000.0]);

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.lit_in_the_game("lamp"), [500.0, 2000.0]);
    assert_eq!(driven.document().scene(), &opened);

    driven.press_with_control(Key::KeyY);
    driven.press_with_control(Key::KeyZ);
    driven.press(Key::Escape);

    assert!(!driven.editor.bench.plays);
    assert_eq!(driven.document().scene(), &opened);
    assert!(!driven.document().is_unsaved());
}

#[test]
fn a_thing_dragged_as_it_falls_is_held_there_and_falls_on_once_it_is_let_go() {
    let Some(mut driven) = Driven::at_play_in_a_yard("live-falls") else {
        return;
    };
    let opened = driven.document().scene().clone();

    driven.editor.choose("ball").expect("a ball");
    driven.frame(&[]);

    let falls_from = driven.stands_in_the_game_at("ball");
    let grip = driven.shown(falls_from) + vec2(60.0, 0.0);
    let pointer = laurus_platform::Button::Left;

    assert!(falls_from.y < 100.0);

    driven.frame(&[moved(grip)]);
    driven.frame(&[button(pointer, Press::Pressed)]);

    assert!(!driven.editor.is_in_the_game);

    driven.frame(&[moved(grip + vec2(60.0, 0.0))]);
    driven.frame(&[moved(grip + vec2(120.0, 0.0))]);
    driven.frame(&[]);

    let held = driven.stands_in_the_game_at("ball");

    for _ in 0..20 {
        driven.frame(&[]);
    }

    assert!(held.x > 0.3, "{held}");
    assert_eq!(driven.stands_in_the_game_at("ball"), held);

    let written = DVec3::from(driven.place("ball").at);

    assert!(written.distance(held) < 1e-3, "{written} for {held}");

    driven.frame(&[button(pointer, Press::Released)]);

    for _ in 0..20 {
        driven.frame(&[]);
    }

    let fallen = driven.stands_in_the_game_at("ball");

    assert!(fallen.y < held.y - 0.1, "{fallen} after {held}");
    assert!((fallen.x - held.x).abs() < 1e-3);

    driven.press_with_control(Key::KeyZ);

    let back = driven.stands_in_the_game_at("ball");

    assert!(back.x.abs() < 1e-3, "{back}");
    assert_eq!(driven.document().scene(), &opened);
}

#[test]
fn what_is_turned_as_it_falls_goes_on_falling_and_only_its_turn_is_written() {
    let Some(mut driven) = Driven::at_play_in_a_yard("live-turned") else {
        return;
    };

    driven.editor.choose("ball").expect("a ball");
    driven.asks_of("View, playing, ball", Action::Focus);
    driven.press(Key::KeyE);

    let fell_to = driven.stands_in_the_game_at("ball").y;

    driven.press_with(CONTROL, Key::ArrowRight);

    let place = driven.place("ball");
    let falls = driven.stands_in_the_game_at("ball").y;

    assert_eq!(place.at, [0.0, 100.0, 0.0]);
    assert_ne!(place.bearing, 0.0);
    assert!(falls < fell_to, "{falls} after {fell_to}");
    assert!(falls > fell_to - 0.2, "{falls} after {fell_to}");
}

#[test]
fn nothing_is_framed_while_the_games_own_eye_is_looked_through() {
    let Some(mut driven) = Driven::at_play_in_a_yard("live-framing") else {
        return;
    };

    driven.editor.choose("lamp").expect("a lamp");
    driven.frame(&[]);
    driven.press(Key::KeyF);

    let said = driven.editor.bench.messages.last().expect("a word").said;

    assert!(said.contains("nothing is framed"), "{said}");
}

#[test]
fn what_the_game_has_is_whole_in_the_narrowest_window() {
    let Some(mut driven) = Driven::at_play_in_a_yard("live-narrow") else {
        return;
    };

    driven.editor.choose("ball").expect("a ball");
    driven
        .editor
        .bench
        .document
        .as_mut()
        .expect("a document")
        .edit("move", None, |editing| {
            let ball = editing.entity(&id("ball")).expect("a ball");

            ball.put(&Place {
                at: [-12.567, 987.543, -43.987],
                ..Place::default()
            });
        });

    let mut seen_in = 0;

    for (size, scale) in WINDOWS {
        for _ in 0..3 {
            driven.frame_at(&[], size, scale);
        }

        let cut_short = &driven.editor.face.cut_short;

        assert!(
            cut_short.is_empty(),
            "{cut_short:?} at {size:?} times {scale}"
        );

        seen_in += usize::from(driven.finds("In the game").is_some());
    }

    assert!(seen_in >= WINDOWS.len() - 1, "{seen_in}");
}

#[test]
fn a_drag_given_up_in_the_game_goes_back_and_the_game_goes_on() {
    let Some(mut driven) = Driven::at_play_in_a_yard("live-given-up") else {
        return;
    };
    let opened = driven.document().scene().clone();

    driven.editor.choose("post").expect("a post");
    driven.frame(&[]);

    let grip = driven.shown(driven.stands_in_the_game_at("post")) + vec2(60.0, 0.0);

    driven.frame(&[moved(grip)]);
    driven.frame(&[button(laurus_platform::Button::Left, Press::Pressed)]);
    driven.frame(&[moved(grip + vec2(80.0, 0.0))]);

    assert!(driven.stands_in_the_game_at("post").x > -1.9);

    driven.press(Key::Escape);

    assert!(driven.editor.bench.plays);
    assert_eq!(driven.stands_in_the_game_at("post").x, -2.0);
    assert_eq!(driven.document().scene(), &opened);
}

#[test]
fn a_part_added_an_entity_made_and_one_taken_away_are_so_in_the_game_and_come_back_undone() {
    let Some(mut driven) = Driven::at_play_in_a_yard("live-made") else {
        return;
    };
    let opened = driven.document().scene().clone();

    driven.editor.choose("post").expect("a post");
    driven.frame(&[]);
    driven.click_on("Add part");
    driven.frame(&[]);
    driven.types("solid");
    driven.frame(&[]);
    driven.press(Key::Enter);
    driven.frame(&[]);

    assert!(driven.is_solid_in_the_game("post"));

    driven.asks_of("View, playing", Action::Focus);
    driven.press_with_control(Key::KeyD);

    let made = driven.editor.bench.foremost.clone().expect("it is chosen");

    assert_ne!(made, id("post"));
    assert!(driven.is_solid_in_the_game(made.as_str()));

    driven.press(Key::Delete);

    assert!(driven.stage.held_in_the_game(&made).is_none());

    driven.press_with_control(Key::KeyZ);

    assert!(driven.stage.held_in_the_game(&made).is_some());

    driven.press_with_control(Key::KeyZ);
    driven.press_with_control(Key::KeyZ);

    assert!(driven.stage.held_in_the_game(&made).is_none());
    assert!(!driven.is_solid_in_the_game("post"));
    assert_eq!(driven.document().scene(), &opened);
}

#[test]
fn what_is_kept_from_the_game_stays_in_the_game_as_that_is_undone() {
    let Some(mut driven) = Driven::at_play_in_a_yard("live-kept") else {
        return;
    };
    let opened = driven.document().scene().clone();

    driven.editor.choose("lamp").expect("a lamp");
    driven.frame(&[]);
    driven.keeps_beside("2000 K");

    let kept: Lamp = driven.document().scene().entities[&id("lamp")]
        .part()
        .expect("a lamp");

    assert_eq!(kept.kelvin, 2000.0);
    assert_eq!(driven.place("lamp").at, [2.0, 100.0, 0.0]);

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.lit_in_the_game("lamp"), [500.0, 2000.0]);
    assert_eq!(driven.document().scene(), &opened);

    driven.press(Key::Escape);

    assert!(!driven.editor.bench.plays);
    assert!(!driven.document().is_unsaved());
}

#[test]
fn a_game_is_changed_by_keys_alone_and_what_became_of_it_is_said() {
    let Some(mut driven) = Driven::of_a_yard("live-keys") else {
        return;
    };
    let opened = driven.document().scene().clone();

    driven.reads();
    driven.is_played_from_the_editor();
    driven.asks_of("lamp, lamp", Action::Focus);
    driven.press(Key::Home);

    while driven.editor.bench.foremost != Some(id("post")) {
        driven.press(Key::ArrowDown);
    }

    driven.asks_of("View, playing, post selected", Action::Focus);

    one_that_starts(
        &driven.reads(),
        "View, playing, post selected, post is at -2, 100, 0 in the game. Enter goes into",
    );

    driven.press_with(CONTROL, Key::ArrowRight);
    driven.press_with(CONTROL, Key::PageUp);

    assert_eq!(
        driven.stands_in_the_game_at("post"),
        DVec3::new(-1.75, 100.25, 0.0)
    );
    assert_eq!(driven.place("post").at, [-1.75, 100.25, 0.0]);

    let told = driven.reads();

    assert!(
        labels(&told).contains(&"post is at -1.75, 100.25, 0 in the game"),
        "{:?}",
        labels(&told)
    );

    driven.press_with_control(Key::KeyD);

    let made = driven.editor.bench.foremost.clone().expect("it is chosen");

    assert!(driven.stage.held_in_the_game(&made).is_some());

    driven.press(Key::Delete);

    assert!(driven.stage.held_in_the_game(&made).is_none());

    for _ in 0..4 {
        driven.press_with_control(Key::KeyZ);
    }

    assert_eq!(driven.stands_in_the_game_at("post").x, -2.0);

    driven.editor.choose("lamp").expect("a lamp");
    driven.frame(&[]);
    driven.asks_of("Brightness", Action::Focus);
    driven.press_with_control(Key::KeyA);
    driven.types("80");
    driven.press(Key::Enter);

    assert_eq!(driven.lit_in_the_game("lamp"), [80.0, 2000.0]);

    driven.asks_of("Add part", Action::Focus);
    driven.press(Key::Enter);
    driven.frame(&[]);
    driven.types("solid");
    driven.frame(&[]);
    driven.press(Key::Enter);
    driven.frame(&[]);

    assert!(driven.is_solid_in_the_game("lamp"));

    driven.press_with_control(Key::KeyZ);
    driven.asks_of("Keep", Action::Focus);
    driven.press(Key::Space);

    assert_ne!(driven.document().scene(), &opened);
    assert_eq!(driven.lit_in_the_game("lamp"), [80.0, 2000.0]);

    driven.press_with_control(Key::KeyZ);
    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.lit_in_the_game("lamp"), [500.0, 2000.0]);
    assert_eq!(driven.document().scene(), &opened);

    driven.asks_of("View, playing", Action::Focus);
    driven.press(Key::Enter);

    assert!(driven.editor.is_in_the_game);
}

#[test]
fn a_change_to_what_has_not_been_loaded_waits_for_it_and_what_is_there_takes_it_at_once() {
    let Some(mut driven) = Driven::with("live-regions", |folder| {
        fs::write(folder.join("scene.toml"), LAND).expect("a scene");
        fs::write(folder.join("village.toml"), VILLAGE).expect("a village");
    }) else {
        return;
    };

    driven.is_played_from_the_editor();
    driven.waits_for_a_region(|driven| driven.stage.standing_of(&id("near/lamp")).is_some());

    for (word, lumens) in [("near/lamp", "60"), ("far/lamp", "70")] {
        driven.editor.choose(word).expect("a lamp");
        driven.frame(&[]);

        assert_eq!(
            driven.finds("Not in the game now.").is_some(),
            word == "far/lamp"
        );

        driven.writes_over("40", lumens);
        driven.press(Key::Enter);
    }

    assert_eq!(driven.lit_in_the_game("near/lamp")[0], 60.0);
    assert!(driven.stage.held_in_the_game(&id("far/lamp")).is_none());
    assert!(
        one_that_starts(&driven.reads(), "View, playing, far/lamp selected")
            .1
            .label()
            .is_some_and(|said| said.contains("is not in the game now"))
    );

    driven.stage.looks_from(DVec3::new(5000.0, 1.0, 6.0));
    driven.waits_for_a_region(|driven| driven.stage.standing_of(&id("far/lamp")).is_some());

    assert_eq!(driven.lit_in_the_game("far/lamp")[0], 70.0);

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.lit_in_the_game("far/lamp")[0], 40.0);
}

#[test]
fn a_change_made_while_a_game_stands_at_a_mark_is_said_to_wait_and_goes_in_as_it_runs_on() {
    let Some(mut driven) = Driven::of_a_yard("live-mark") else {
        return;
    };

    driven
        .editor
        .opens_a_script("warms.rhai")
        .expect("a script");
    driven.frame(&[]);
    driven.marks_line(WHERE_IT_COUNTS);
    driven.plays_until_it_stands();
    driven.editor.choose("lamp").expect("a lamp");
    driven.frame(&[]);

    assert!(driven.finds(TAKEN_AS_IT_RUNS_ON).is_none());

    driven.writes_over("500", "200");
    driven.press(Key::Enter);

    assert!(driven.finds(TAKEN_AS_IT_RUNS_ON).is_some());

    one_that_starts(
        &driven.reads(),
        "View, playing, lamp selected, lamp is taken into the game as it runs on",
    );
}

#[test]
fn what_the_game_cannot_take_is_said_with_whose_it_is() {
    let Some(mut driven) = Driven::with("live-refused", |folder| {
        fs::write(folder.join("scene.toml"), YARD).expect("a scene");
        fs::write(
            folder.join("warms.rhai"),
            "fn begins() { me.parent = find(\"post\"); }",
        )
        .expect("a script");
    }) else {
        return;
    };
    let hangs = |driven: &mut Driven, id: &Id, from: &str| {
        driven.editor.choose(id.as_str()).expect("it is there");
        driven.frame(&[]);
        driven
            .editor
            .bench
            .document
            .as_mut()
            .expect("a document")
            .hang(&[id.clone()].into(), Some(&super::id(from)));
        driven.frame(&[]);
    };

    driven.is_played_from_the_editor();
    hangs(&mut driven, &id("post"), "lamp");

    let said = driven.editor.bench.messages.last().expect("a message").said;

    assert!(said.contains("post"), "{said}");
}
