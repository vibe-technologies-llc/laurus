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
