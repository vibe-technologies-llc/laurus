use std::{collections::BTreeSet, fs, thread, time::Duration};

use egui::accesskit::Action;
use laurus_platform::Key;
use laurus_runtime::{Layout, Shipping};
use tracing::Level;

use super::{Driven, id};
use crate::{dock::Pane, exporting::Exporting};

const SCENE: &str = "laurus = \"scene\"
version = 1

[entities.greets]
sound = { file = \"voices/hello.ogg\", group = \"voices\", plays = false }

[entities.leaves]
sound = { file = \"voices/bye.ogg\", group = \"voices\", plays = false }

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";
const PROJECT: &str = "laurus = \"project\"
version = 2
name = \"Voiced\"
opens = \"scene.toml\"
language = \"en\"
";
const MOST_FRAMES: usize = 1000;
const BETWEEN_FRAMES: Duration = Duration::from_millis(5);

impl Driven {
    fn among_voices(named: &str) -> Option<Self> {
        Self::with(named, |folder| {
            fs::create_dir_all(folder.join("voices")).expect("a folder");

            for (file, says) in [
                ("scene.toml", SCENE),
                ("project.toml", PROJECT),
                ("voices/hello.ogg", "hello"),
                ("voices/hello.de.ogg", "hallo"),
                ("voices/hello.fr.ogg", "salut"),
                ("voices/bye.ogg", "bye"),
                ("voices/bye.fr.ogg", "au revoir"),
            ] {
                fs::write(folder.join(file), says).expect("a file");
            }
        })
    }

    fn comes_to(&mut self, holds: impl Fn(&Self) -> bool) {
        for _ in 0..MOST_FRAMES {
            self.frame(&[]);

            if holds(self) {
                return;
            }

            thread::sleep(BETWEEN_FRAMES);
        }

        panic!("it never came");
    }

    fn shows_the_words(&self, sought: &str) -> bool {
        self.said().contains(&sought)
    }
}

#[test]
fn the_inspector_and_the_files_say_what_languages_lie_beside_a_voice() {
    let Some(mut driven) = Driven::among_voices("voiced-files") else {
        return;
    };

    driven.editor.bench.choose(&id("greets"), false);
    driven.settles();

    assert!(
        driven.shows_the_words("Also in German, French"),
        "{:?}",
        driven.said()
    );

    driven.editor.bench.choose(&id("leaves"), false);
    driven.settles();

    assert!(driven.shows_the_words("Also in French, not in German"));

    driven.brings_up(Pane::Files);
    driven.opens_among_the_files("voices");
    driven.asks_of("Files here", Action::Focus);
    driven.press(Key::Home);

    assert_eq!(
        driven.stands_on(),
        "bye.fr.ogg, sound, Heard for voices/bye.ogg in French"
    );

    driven.press(Key::End);

    assert_eq!(
        driven.stands_on(),
        "hello.ogg, sound, Also in German, French"
    );
}

#[test]
fn the_view_is_heard_in_a_language_of_its_own_and_offers_those_there_are() {
    let Some(mut driven) = Driven::among_voices("voiced-view") else {
        return;
    };

    driven.comes_to(|driven| {
        driven.editor.bench.speaking.voices == BTreeSet::from(["de", "en", "fr"])
    });
    driven.click_on("Display");
    driven.click_on("Voices");

    assert!(driven.shows_the_words("Like the words"));

    driven.click_on("German");
    driven.frame(&[]);

    assert_eq!(driven.editor.bench.speaking.voiced_in, Some("de"));
    assert_eq!(driven.stage.voices_in().asked, Some("de"));
    assert_eq!(driven.stage.speech_as_asked().language(), "en");
}

#[test]
fn an_export_warns_once_for_each_language_some_voices_lack() {
    let Some(mut driven) = Driven::among_voices("voiced-export") else {
        return;
    };

    let program = driven.folder.join("laurus-game");
    let folder = driven.folder.clone();

    fs::write(&program, "a program").expect("a program");
    driven.editor.bench.exporting = Exporting::of(Some(program));

    let folders = driven.editor.bench.folders.clone();
    let shipping = Shipping {
        layout: Layout::Kept,
        anyway: false,
        one_file: false,
    };

    let begun =
        driven
            .editor
            .bench
            .exporting
            .begins(folder.clone(), folder.join("out"), folders, shipping);

    assert!(begun.is_ok());

    driven.comes_to(|driven| driven.editor.bench.exporting.going_into().is_none());

    let messages = &driven.editor.bench.messages;
    let warned: Vec<String> = messages
        .among(0..messages.count())
        .into_iter()
        .filter(|message| message.level == Level::WARN)
        .map(|message| message.said)
        .collect();

    assert_eq!(warned, ["Not heard in German: voices/bye.ogg"]);
}
