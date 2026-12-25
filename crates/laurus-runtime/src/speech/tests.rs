use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
    process,
    time::{Duration, Instant},
};

use laurus_interface::{
    ENGLISH, Interface, KIND_OF_WORDS, MOST_BYTES_OF_WORDS, Panel, Speech, Values, Vocabulary,
    Words,
};
use laurus_scene::{Id, Known, Name, Registry, Scene};
use laurus_script::{Faults, Scripts};

use super::{
    Tells, WordFiles,
    engine::{in_english, said_by, tables},
    is_spoken_as_asked, is_spoken_in,
};
use crate::{
    game::{Bound, Game},
    preferences::Preferences,
    project::Opened,
    roots::Roots,
    settings::{
        Kind, LANGUAGE, LOUD_OF_ANOTHER, OF_THE_MICROPHONE, Page, SILENCES_EVERYONE, UPSCALER,
        capitalized, languages,
    },
    watch::Watcher,
};

const LONG_ENOUGH: Duration = Duration::from_secs(10);
const A_FRAME: Duration = Duration::from_millis(16);

pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new(named: &str) -> Self {
        let folder = env::temp_dir().join(format!("laurus-words-{named}-{}", process::id()));

        fs::create_dir_all(&folder).expect("a folder");

        Self(folder)
    }

    pub fn says(&self, file: &str, text: &str) {
        let path = self.0.join(file);

        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(path, text).expect("a file");
    }

    pub fn table(&self, file: &str, says: &str) {
        self.says(file, &format!("laurus = \"words\"\nversion = 1\n{says}"));
    }

    fn read(&self, scene: &str, watcher: impl Fn(Roots) -> Watcher) -> WordFiles {
        let scene = self.0.join(scene);
        let project = Opened::around(&scene);

        let roots = Roots::of(&scene, project.as_ref(), &self.0.join("sources"));

        WordFiles::within(
            roots.clone(),
            project.as_ref(),
            &watcher(roots),
            Tells::WhatIsWrong,
        )
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn unwatched(_: Roots) -> Watcher {
    Watcher::default()
}

fn says(speech: &Speech, key: &str) -> Option<String> {
    said_by(speech, key)
}

#[test]
fn every_table_of_the_engines_words_is_one_it_knows_and_none_lies_there_unread() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("words");
    let there: BTreeSet<String> = fs::read_dir(folder)
        .expect("a folder")
        .map(|entry| {
            entry
                .expect("a file")
                .file_name()
                .into_string()
                .expect("a name")
        })
        .collect();
    let known: BTreeSet<String> = tables()
        .iter()
        .map(|(language, _)| format!("{language}.toml"))
        .collect();

    assert_eq!(there, known);

    let english = Vocabulary::read(tables()[0].1).expect("words");

    for (language, text) in tables() {
        let words = Vocabulary::read(text).expect("words");

        assert!(languages().contains(language), "{language}");
        assert_eq!(words.faults(), [], "{language}");

        for key in words.keys() {
            assert!(english.says(key).is_some(), "{language} {key}");
        }
    }
}

#[test]
fn the_english_table_says_all_the_settings_and_actions_show_and_as_the_editor_does() {
    let english = in_english();
    let mut lacking = Vec::new();

    let mut unsaid = Vec::new();

    let mut held = |key: String, plainly: &str| {
        if says(english, &key).as_deref() != Some(plainly) {
            lacking.push(format!("{key} = {plainly:?}"));
        }
    };
    let slug = |named: &str| named.to_lowercase().replace(' ', "-");

    for page in Page::ALL {
        held(format!("engine.page.{}", slug(page.title())), page.title());
    }

    for settings in Page::ALL.map(Page::settings).into_iter().chain([
        OF_THE_MICROPHONE.to_vec(),
        vec![SILENCES_EVERYONE, LOUD_OF_ANOTHER],
    ]) {
        for setting in settings {
            held(
                format!("engine.setting.{}", setting.key),
                &capitalized(setting.label),
            );

            let Kind::Choice(names) = setting.kind else {
                continue;
            };

            let are_names = names
                .iter()
                .any(|name| name.starts_with(char::is_uppercase))
                && setting != UPSCALER;

            for (at, name) in names.iter().enumerate().filter(|_| are_names) {
                let is_a_word =
                    name.len() > 1 && !name.starts_with(|first: char| first.is_ascii_digit());

                if is_a_word {
                    held(
                        format!("engine.choice.{}.{}", setting.key, slug(name)),
                        name,
                    );
                }

                assert!(!setting.shown(at as f32).is_empty());
            }
        }
    }

    for binding in Game::default().world.resource::<Bound>().0.bindings() {
        let label = binding.label();

        held(
            format!("engine.context.{}", binding.context),
            &binding.context.to_uppercase(),
        );

        let key = format!("engine.action.{}.{}", binding.context, slug(&label));

        match says(english, &key) {
            None => unsaid.push(format!("{key} = {:?}", capitalized(&label))),

            Some(said) => assert!(
                !["less", "more", "nothing"]
                    .iter()
                    .any(|word| said.to_lowercase().split(' ').any(|said| said == *word)),
                "{key} is said as {said}"
            ),
        }
    }

    lacking.extend(unsaid);

    assert!(lacking.is_empty(), "{}", lacking.join("\n"));
    assert_eq!(LANGUAGE.shown(1.0), "English");
}

#[test]
fn a_table_beside_the_scene_is_heeded_before_its_projects_and_that_before_its_packs() {
    let scratch = Scratch::new("roots");

    scratch.says(
        "project.toml",
        "laurus = \"project\"\nversion = 2\nname = \"Words\"\nlanguage = \"pl\"\npacks = [\"more\"]\nsubtitle_font = \"film.ttf\"\nfonts = { arabic = \"a.ttf\", klingon = \"k.ttf\" }\n",
    );
    scratch.table("scenes/words/en.toml", "near = \"beside\"");
    scratch.table("words/en.toml", "near = \"project\"\nmiddle = \"project\"");
    scratch.table(
        "packs/more/words/en.toml",
        "near = \"pack\"\nmiddle = \"pack\"\nfar = \"pack\"",
    );
    scratch.table("words/pl.toml", "far = \"dalej\"");
    scratch.table("sources/words/pl.toml", "farthest = \"source\"");

    let files = scratch.read("scenes/scene.toml", unwatched);
    let speech = files.speech().speaking(Some("en"));

    assert_eq!(files.made_in(), "pl");
    assert_eq!(says(&speech, "near").as_deref(), Some("beside"));
    assert_eq!(says(&speech, "middle").as_deref(), Some("project"));
    assert_eq!(says(&speech, "far").as_deref(), Some("pack"));
    assert_eq!(speech.languages_of_the_game(), ["en", "pl"]);
    assert_eq!(speech.fonts().keys().collect::<Vec<_>>(), ["arabic"]);
    assert_eq!(files.subtitle_font(), "film.ttf");
    assert_eq!(says(files.speech(), "far").as_deref(), Some("dalej"));
    assert_eq!(says(files.speech(), "farthest"), None);
}

#[test]
fn a_table_that_makes_no_sense_or_is_too_large_is_left_out_and_the_others_are_read() {
    let scratch = Scratch::new("wrong");

    scratch.table("words/en.toml", "here = \"Here\"");
    scratch.says("words/pl.toml", "laurus = \"scene\"\nversion = 1\n");
    scratch.says("words/de.toml", &" ".repeat(MOST_BYTES_OF_WORDS + 1));

    let speech = scratch.read("scene.toml", unwatched).speech().clone();

    assert_eq!(speech.languages_of_the_game(), ["en"]);
    assert_eq!(says(&speech, "here").as_deref(), Some("Here"));
}

#[test]
fn a_table_written_again_or_anew_is_read_while_the_game_goes_on() {
    let scratch = Scratch::new("again");

    scratch.table("words/en.toml", "here = \"Here\"");

    let mut files = scratch.read("scene.toml", Watcher::within);

    let mut comes_to_say = |language, says: &str| {
        let began = Instant::now();

        while said_by(&files.speech().speaking(Some(language)), "here").as_deref() != Some(says) {
            assert!(began.elapsed() < LONG_ENOUGH, "{says}");

            std::thread::sleep(Duration::from_millis(10));
            files.follows_its_files();
        }
    };

    scratch.table("words/en.toml", "here = \"Over here\"");
    comes_to_say("en", "Over here");

    scratch.table("words/pl.toml", "here = \"Tutaj\"");
    comes_to_say("pl", "Tutaj");
}

#[test]
fn a_person_is_spoken_to_in_the_language_they_chose_and_else_in_that_of_their_system() {
    let scratch = Scratch::new("chosen");

    scratch.says(
        "preferences.toml",
        "laurus = \"preferences\"\nversion = 1\nlanguage = \"he\"\n",
    );

    let mut files = scratch.read("scene.toml", unwatched);

    files.of_the_system = Some("fr");

    assert_eq!(files.spoken_by(&Preferences::default()), Some("fr"));
    assert_eq!(
        files.spoken_by(&Preferences::of_this_person(&scratch.0)),
        Some("he")
    );
}

const PLAYED: &str = r#"laurus = "scene"
version = 1

[entities.hears]
script.file = "hears.rhai"

[entities.play]
panel = {}
words.key = "play"

[entities.coins]
panel = {}
words.key = "coins"
"#;
const HEARS: &str = r#"
let spoken = "";

fn begins() {
    let coins = find("coins");

    coins.words.given = given(#{ count: 3, who: "Ada" });
    spoken = language() + " " + words_of("play");
}

fn speaks(language) {
    spoken += ", " + language + " " + words_of("play") + " " + words_of("coins", #{ count: 1, who: "Ada" });
}

fn each_frame(seconds) {
    me.name = spoken;
}
"#;

fn spoken() -> Speech {
    let scratch = Scratch::new("played");

    scratch.table(
        "words/en.toml",
        "play = \"Play\"\ncoins = { one = \"{who}: {count} coin\", other = \"{who}: {count} coins\" }",
    );
    scratch.table(
        "words/pl.toml",
        "play = \"Graj\"\ncoins = { one = \"{who}: {count} moneta\", few = \"{who}: {count} monety\", many = \"{who}: {count} monet\", other = \"{who}: {count} monety\" }",
    );
    scratch.table(
        "words/ar.toml",
        "play = \"العب\"\ncoins.other = \"{count}\"",
    );

    scratch.read("scene.toml", unwatched).speech().clone()
}

fn played(speech: Speech) -> Game {
    let mut game = Game::default();

    game.world.insert_resource(speech);
    game.world
        .resource_mut::<Scripts>()
        .read("hears.rhai", HEARS)
        .expect("a script");

    let scene = Scene::read(PLAYED, game.world.resource::<Registry>()).expect("a scene");

    game.begin(&scene).expect("a scene");

    game
}

fn heard(game: &Game) -> String {
    let id = Id::new("hears").expect("an id");
    let entity = game.world.resource::<Known>().entity(&id).expect("it");

    game.world.get::<Name>(entity).expect("a name").0.clone()
}

fn is_laid(game: &Game, id: &str) -> f32 {
    let id = Id::new(id).expect("an id");
    let entity = game.world.resource::<Known>().entity(&id).expect("it");
    let interface = game.world.resource::<Interface>();

    interface.is_laid_in(entity).expect("a panel").size[0]
}

#[test]
fn a_language_changed_while_a_game_plays_is_shown_heard_by_its_scripts_and_replayed() {
    let mut game = played(spoken().speaking(Some("en")));

    game.record();
    game.advance(A_FRAME);
    game.advance(A_FRAME);

    let in_english = ["play", "coins"].map(|id| is_laid(&game, id));

    assert_eq!(heard(&game), "en Play");

    is_spoken_as_asked(&mut game.world, Some("pl"));
    game.advance(A_FRAME);
    game.advance(A_FRAME);

    let in_polish = ["play", "coins"].map(|id| is_laid(&game, id));

    assert_eq!(heard(&game), "en Play, pl Graj Ada: 1 moneta");
    assert!(
        in_english
            .iter()
            .zip(&in_polish)
            .all(|(one, other)| one != other)
    );

    is_spoken_as_asked(&mut game.world, Some("ja"));
    game.advance(A_FRAME);
    game.advance(A_FRAME);

    assert!(
        heard(&game).ends_with(", en Play Ada: 1 coin"),
        "{}",
        heard(&game)
    );
    assert!(game.world.resource::<Faults>().0.is_empty());

    let mut replayed = played(spoken().speaking(Some("en")));

    for taped in game.recorded() {
        replayed.replay(&taped);
    }

    assert_eq!(heard(&replayed), heard(&game));
}

#[test]
fn tables_written_again_are_heard_by_scripts_as_another_language_is() {
    let mut game = played(spoken().speaking(Some("en")));

    is_spoken_in(&mut game.world, spoken().speaking(Some("en")));
    game.advance(A_FRAME);
    game.advance(A_FRAME);

    assert_eq!(heard(&game), "en Play, en Play Ada: 1 coin");
}

#[test]
fn a_scene_written_before_there_were_tables_is_laid_as_it_was_in_every_language() {
    const BEFORE: &str = r#"laurus = "scene"
version = 1

[entities.menu]
panel = { stands = "left", holds = "across", gap = 8.0 }

[entities.first]
parent = "menu"
panel = { rank = 1 }
words = { says = "engine.on {coins}" }

[entities.second]
parent = "menu"
panel = { rank = 2 }
words = { says = "play" }
"#;

    let laid = |language| {
        let scratch = Scratch::new("before");
        let words = scratch.read("scene.toml", unwatched);
        let mut game = Game::default();

        game.world
            .insert_resource(words.speech().speaking(Some(language)));

        let scene = Scene::read(BEFORE, game.world.resource::<Registry>()).expect("a scene");

        game.begin(&scene).expect("a scene");

        let mut panels = game
            .world
            .query::<(bevy_ecs::entity::Entity, &Panel, &Words)>();

        let shown: Vec<_> = panels.iter(&game.world).map(|(of, ..)| of).collect();
        let interface = game.world.resource::<Interface>();

        shown
            .into_iter()
            .map(|of| interface.is_laid_in(of).expect("a panel"))
            .collect::<Vec<_>>()
    };

    let before = laid(ENGLISH);

    assert_eq!(before.len(), 2);
    assert_eq!(laid("ar"), before);
    assert_eq!(laid("pl"), before);
    assert_eq!(KIND_OF_WORDS, "words");
    assert_eq!(in_english().says("engine.on", &Values::new()).lacks, []);
}
