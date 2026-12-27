use std::fs;

use laurus_platform::{Key, Size};
use laurus_runtime::Opened;
use tracing::subscriber::with_default;
use tracing_subscriber::{layer::SubscriberExt as _, registry};

use super::{Driven, id};
use crate::{
    bench::Ask,
    lettering::{CHOOSES_A_FONT, LANGUAGE, NEW_FONT, OF_THE_ENGINE, SUBTITLE_FONT},
    log::Messages,
};

const SCENE: &str = "laurus = \"scene\"
version = 1

[entities.title]
panel = { stands = \"top\", wide = 400.0, high = 60.0 }
words = { key = \"stall.title\" }

[entities.coins]
panel = { stands = \"left\", wide = 400.0, high = 60.0 }
words = { key = \"coins\", given = \"coins = 2\" }

[entities.lost]
panel = { stands = \"right\", wide = 400.0, high = 60.0 }
words = { key = \"nowhere\" }

[entities.name]
panel = { stands = \"bottom\", wide = 400.0, high = 60.0 }
words = {}
field = { hint_key = \"only.english\" }

[entities.close]
panel = { shown = false, called_key = \"stall.leave\" }

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";
const PROJECT: &str = "laurus = \"project\"
version = 2
name = \"Market\"
opens = \"scene.toml\"
language = \"en\"
fonts.arabic = \"fonts/arabic.ttf\"
";
const IN_ENGLISH: &str = "laurus = \"words\"
version = 1

stall.title = \"Fruit\"
stall.leave = \"Leave the stall\"
coins = { one = \"{coins} coin\", other = \"{coins} coins\" }
only.english = \"Your name\"
";
const IN_ARABIC: &str = "laurus = \"words\"
version = 1

stall.title = \"فاكهة\"
stall.leave = \"مغادرة\"
coins = { zero = \"لا عملات\", one = \"عملة\", two = \"عملتان\", few = \"{coins} عملات\", many = \"{coins} عملة\", other = \"{coins} عملة\" }
";
const TALL_ENOUGH_FOR_THE_WHOLE_INSPECTOR: Size = Size {
    width: 1600,
    height: 2000,
};
const FEW_ARABIC: &[u8] =
    include_bytes!("../../../../laurus-interface/src/speech/fonts/few-arabic.ttf");

impl Driven {
    fn at_a_stall(named: &str) -> Option<Self> {
        Self::with(named, |folder| {
            for within in ["words", "fonts"] {
                fs::create_dir_all(folder.join(within)).expect("a folder");
            }

            for (file, says) in [
                ("scene.toml", SCENE),
                ("project.toml", PROJECT),
                ("words/en.toml", IN_ENGLISH),
                ("words/ar.toml", IN_ARABIC),
            ] {
                fs::write(folder.join(file), says).expect("a file");
            }

            fs::write(folder.join("fonts/arabic.ttf"), FEW_ARABIC).expect("a font");
        })
    }

    fn is_told_of(&mut self, word: &str) -> Vec<String> {
        self.editor.bench.choose(&id(word), false);

        for _ in 0..3 {
            self.frame_at(&[], TALL_ENOUGH_FOR_THE_WHOLE_INSPECTOR, 1.0);
        }

        let said = self.said().into_iter().map(str::to_owned).collect();

        self.frame(&[]);

        said
    }

    fn key_of(&self, word: &str) -> Option<String> {
        match self.document().scene().entities[&id(word)].parts["words"].get("key") {
            Some(key) => key.as_str().map(str::to_owned),
            None => None,
        }
    }
}

fn has(said: &[String], sought: &str) -> bool {
    said.iter().any(|said| said == sought)
}

#[test]
fn the_inspector_shows_what_a_key_says_in_the_language_the_view_is_looked_at_in() {
    let Some(mut driven) = Driven::at_a_stall("spoken") else {
        return;
    };

    assert!(has(&driven.is_told_of("title"), "Fruit"));

    driven.click_on("Panel");

    assert!(has(&driven.is_told_of("coins"), "2 coins"));
    assert!(has(
        &driven.is_told_of("lost"),
        "No table of words says this key"
    ));

    let of_the_field = driven.is_told_of("name");

    assert!(has(&of_the_field, "Your name"));

    driven.click_on("Display");
    driven.click_on("Language");

    assert!(driven.finds("1 lacking").is_some(), "{:?}", driven.said());

    driven.click_on("Arabic");

    assert_eq!(driven.editor.bench.speaking.looked_at_in, Some("ar"));

    let of_the_title = driven.is_told_of("title");
    let is_drawn = driven.editor.bench.speaking.drawn("فاكهة").is_some();

    assert!(has(&of_the_title, "فاكهة"), "{of_the_title:?}");
    assert!(is_drawn);
    assert_eq!(driven.stage.speech_as_asked().language(), "ar");

    assert!(has(&driven.is_told_of("coins"), "عملتان"));
    assert!(has(
        &driven.is_told_of("name"),
        "Not said in Arabic, shown in English"
    ));
}

#[test]
fn a_made_up_language_is_offered_after_those_there_are_and_shows_what_is_in_no_table() {
    let Some(mut driven) = Driven::at_a_stall("made-up") else {
        return;
    };

    driven.is_told_of("title");
    driven.click_on("Panel");
    driven.click_on("Display");
    driven.click_on("Language");
    driven.click_on("Made up, longer and accented");

    assert_eq!(driven.editor.bench.speaking.looked_at_in, Some("en-XA"));

    let of_the_title = driven.is_told_of("title");

    assert!(has(&of_the_title, "[Ƒŕûîţ öñé]"), "{of_the_title:?}");
    assert!(has(&driven.is_told_of("coins"), "[2 çöîñš öñé ţŵö]"));
    assert!(has(
        &driven.is_told_of("lost"),
        "No table of words says this key"
    ));
    assert_eq!(driven.editor.bench.speaking.looked_at_in, Some("en-XA"));
}

#[test]
fn what_a_screen_reader_calls_a_panel_is_shown_beside_its_key() {
    let Some(mut driven) = Driven::at_a_stall("called") else {
        return;
    };

    assert!(has(&driven.is_told_of("close"), "Leave the stall"));
}

#[test]
fn keys_are_offered_as_one_types_and_taken_by_a_press_or_by_the_keyboard() {
    let Some(mut driven) = Driven::at_a_stall("offered-keys") else {
        return;
    };

    driven.is_told_of("title");
    driven.click_on("Panel");
    driven.settles();
    driven.writes_over("stall.title", "stall.");

    let offered = driven.is_told_of("title");

    assert!(has(&offered, "stall.leave"), "{offered:?}");
    assert!(has(&offered, "Leave the stall"));
    assert!(!has(&offered, "only.english"));

    let at = driven.finds("stall.leave").expect("a key offered");

    driven.click(at);
    driven.frame(&[]);

    assert_eq!(driven.key_of("title").as_deref(), Some("stall.leave"));
    assert!(has(&driven.is_told_of("title"), "Leave the stall"));

    driven.writes_over("stall.leave", "only");
    driven.press(Key::ArrowDown);
    driven.press(Key::Enter);
    driven.frame(&[]);

    assert_eq!(driven.key_of("title").as_deref(), Some("only.english"));
}

#[test]
fn keys_missing_in_a_language_are_listed_among_the_messages() {
    let messages = Messages::default();
    let driven = with_default(registry().with(messages.clone()), || {
        Driven::at_a_stall("missing-keys")
    });

    if driven.is_none() {
        return;
    }

    let said: Vec<String> = messages
        .among(0..messages.count())
        .into_iter()
        .map(|message| message.said)
        .filter(|said| said.contains("only.english"))
        .collect();

    assert_eq!(said, ["`only.english` is said in `en` and not in `ar`"]);
}

#[test]
fn the_language_and_the_fonts_of_a_project_are_chosen_in_its_settings_and_spoken_at_once() {
    let Some(mut driven) = Driven::at_a_stall("lettering") else {
        return;
    };
    let folder = driven.folder.clone();
    let project = || Opened::at(&folder).expect("a project").project;
    let opens = |driven: &mut Driven| {
        driven.editor.bench.asks.push(Ask::OfTheProject);

        for _ in 0..16 {
            driven.frame(&[]);
        }
    };

    fs::write(folder.join("fonts/other.ttf"), FEW_ARABIC).expect("a font");
    fs::write(
        folder.join("words/pl.toml"),
        "laurus = \"words\"\nversion = 1\nstall.title = \"Owoce\"\n",
    )
    .expect("a table");
    driven.editor.bench.files.look_again();
    driven.settles();

    let before = driven.stage.speech_as_asked().language();

    opens(&mut driven);
    driven.click_beside(LANGUAGE, "English");
    driven.click_on("Polish");
    driven.click_beside("Arabic font", "fonts/arabic.ttf");
    driven.click_on("fonts/other.ttf");
    driven.click_beside(SUBTITLE_FONT, CHOOSES_A_FONT);
    driven.click_on("fonts/arabic.ttf");

    assert_eq!(project().language.as_deref(), Some("en"));

    driven.click_on("Save");
    driven.frame(&[]);

    assert_eq!(before, "en");
    assert_eq!(driven.stage.speech_as_asked().language(), "pl");
    assert_eq!(project().language.as_deref(), Some("pl"));
    assert_eq!(project().fonts["arabic"], "fonts/other.ttf");
    assert_eq!(project().subtitle_font.as_deref(), Some("fonts/arabic.ttf"));

    opens(&mut driven);
    driven.click_beside(SUBTITLE_FONT, OF_THE_ENGINE);
    driven.click_beside("Arabic font", "Leave Arabic without a font");
    driven.click_beside(NEW_FONT, "Arabic");
    driven.click_on("Hebrew");
    driven.click_beside(NEW_FONT, CHOOSES_A_FONT);
    driven.click_on("fonts/arabic.ttf");

    assert!(driven.finds("Hebrew font").is_some(), "{:?}", driven.said());

    driven.click_on("Save");

    assert_eq!(
        project().fonts,
        [("hebrew".to_owned(), "fonts/arabic.ttf".to_owned())].into()
    );
    assert_eq!(project().subtitle_font, None);
}

#[test]
fn a_language_and_a_font_a_project_cannot_have_are_shown_as_they_are_written() {
    let Some(mut driven) = Driven::at_a_stall("lettering-wrong") else {
        return;
    };

    fs::write(
        driven.folder.join("project.toml"),
        PROJECT
            .replace("\"en\"", "\"xx\"")
            .replace("arabic.ttf", "gone.ttf"),
    )
    .expect("a project");
    driven.editor.bench.asks.push(Ask::OfTheProject);

    for _ in 0..16 {
        driven.frame(&[]);
    }

    for said in [
        "xx is not known",
        "fonts/gone.ttf",
        "Not among the project's fonts",
    ] {
        driven.scrolls_to(said);

        assert!(driven.finds(said).is_some(), "{said}: {:?}", driven.said());
    }
}
