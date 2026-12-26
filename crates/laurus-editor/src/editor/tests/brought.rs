use std::fs;

use egui::accesskit::Action;
use laurus_asset::{BROUGHT, Field, Rules, Tailored};
use laurus_platform::Key;

use super::Driven;
use crate::{
    bench::Ask,
    panels::{
        files::SAYS_WHAT_IS_ASKED,
        inspector::brought::{CLOSES_IT, TITLE, asks_here},
    },
};

const HUM: &str = "hum.wav";

#[test]
fn a_sound_is_asked_to_be_mono_from_the_files_without_a_pointer_and_undo_takes_it_back() {
    let Some(mut driven) = Driven::in_a_project("brought") else {
        return;
    };
    let game = driven.folder.join("game");

    fs::write(game.join(HUM), b"a hum").expect("a sound");
    driven.until("the sound is listed", |driven| driven.finds(HUM).is_some());

    let at = driven.finds(HUM).expect("the sound");

    driven.right_click(at);
    driven.asks_of(SAYS_WHAT_IS_ASKED, Action::Click);

    assert!(driven.said().contains(&TITLE));

    driven.asks_of(&asks_here(Field::Mono), Action::Click);
    driven.editor.bench.asks.push(Ask::Save);
    driven.until("it is saved", |driven| !driven.document().is_unsaved());

    let rules = Rules::at(&game.join(BROUGHT)).expect("rules");

    assert_eq!(
        rules.say_of(HUM),
        Tailored {
            mono: Some(true),
            ..Tailored::default()
        }
    );

    driven.press_with_control(Key::KeyZ);

    assert!(driven.document().is_unsaved());

    driven.stops_only_at_what_has_a_name("what is asked of a file");
    driven.asks_of(CLOSES_IT, Action::Click);

    assert!(!driven.said().contains(&TITLE));
}

#[test]
fn a_picture_is_asked_for_its_rules_from_the_files_and_undo_takes_them_back() {
    const BUMPS: &str = "bumps.png";

    let Some(mut driven) = Driven::in_a_project("brought-picture") else {
        return;
    };
    let game = driven.folder.join("game");

    fs::write(game.join(BUMPS), b"a picture").expect("a picture");
    driven.until("the picture is listed", |driven| {
        driven.finds(BUMPS).is_some()
    });

    let at = driven.finds(BUMPS).expect("the picture");

    driven.right_click(at);
    driven.asks_of(SAYS_WHAT_IS_ASKED, Action::Click);

    assert!(driven.said().contains(&TITLE));

    for field in [Field::TurnsGreen, Field::AsNumbers, Field::Packs] {
        driven.asks_of(&asks_here(field), Action::Click);
    }

    driven.editor.bench.asks.push(Ask::Save);
    driven.until("it is saved", |driven| !driven.document().is_unsaved());

    let rules = Rules::at(&game.join(BROUGHT)).expect("rules");

    assert_eq!(
        rules.say_of(BUMPS),
        Tailored {
            turns_green: Some(true),
            as_numbers: Some(true),
            packs: Some(false),
            ..Tailored::default()
        }
    );

    driven.press_with_control(Key::KeyZ);

    assert!(driven.document().is_unsaved());
    assert_eq!(
        driven
            .editor
            .bench
            .what_is_asked()
            .expect("asked")
            .of_the_file
            .packs,
        None
    );
}

#[test]
fn a_model_is_asked_for_its_rules_from_the_files_and_undo_takes_them_back() {
    const HERO: &str = "hero.glb";

    let Some(mut driven) = Driven::in_a_project("brought-model") else {
        return;
    };
    let game = driven.folder.join("game");

    fs::write(game.join(HERO), b"a model").expect("a model");
    driven.until("the model is listed", |driven| driven.finds(HERO).is_some());

    let at = driven.finds(HERO).expect("the model");

    driven.right_click(at);
    driven.asks_of(SAYS_WHAT_IS_ASKED, Action::Click);

    assert!(driven.said().contains(&TITLE));

    for field in [
        Field::Scale,
        Field::Turned,
        Field::LeavesOut,
        Field::ClipsASecond,
    ] {
        driven.asks_of(&asks_here(field), Action::Click);
    }

    driven.editor.bench.asks.push(Ask::Save);
    driven.until("it is saved", |driven| !driven.document().is_unsaved());

    let rules = Rules::at(&game.join(BROUGHT)).expect("rules");

    assert_eq!(
        rules.say_of(HERO),
        Tailored {
            scale: Some(1.0),
            turned: Some([0.0; 3]),
            leaves_out: Some(Vec::new()),
            clips_a_second: Some(30),
            ..Tailored::default()
        }
    );

    driven.press_with_control(Key::KeyZ);

    assert!(driven.document().is_unsaved());
    assert_eq!(
        driven
            .editor
            .bench
            .what_is_asked()
            .expect("asked")
            .of_the_file
            .clips_a_second,
        None
    );
}
