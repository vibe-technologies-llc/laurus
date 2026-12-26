use std::{fs, path::PathBuf};

use egui::{Context, Shape};
use laurus_asset::{BROUGHT, Field, Pack, Packing, Pattern, Rules, Tailored};
use laurus_fuzz::Scratch;
use laurus_runtime::{Folders, Opened, PrefabFiles, Template};
use laurus_scene::Registry;

use super::NotAsked;
use crate::{
    bench::Bench,
    document::{Document, Hand},
    log::Messages,
    look,
    panels::inspector::brought,
};

const OF_THE_WHOLE: &str = r#"laurus = "brought"
version = 1

[[files]]
named = "sounds/*.wav"
mono = true
silence_under = -50.0
"#;
const HUM: &str = "sounds/hum.wav";
const RULES: &str = "sounds/brought.toml";

struct Benched {
    scratch: Scratch,
    bench: Bench,
}

impl Benched {
    fn set_up() -> Self {
        let scratch = Scratch::made();
        let game = scratch.path("game");
        let scene = game.join("scene.toml");

        let folders = Folders {
            sources: scratch.path("sources"),
            library: scratch.path("library"),
            settings: scratch.path("settings"),
            saves: scratch.path("saves"),
            upscalers: scratch.path("upscalers"),
            packs: scratch.path("packs"),
        };

        Opened::begun(&game, "game", Template::Walk).expect("a project");
        fs::create_dir_all(game.join("sounds")).expect("a folder");
        fs::create_dir_all(&folders.sources).expect("a folder");
        fs::write(&scene, "laurus = \"scene\"\nversion = 1\n").expect("a scene");
        fs::write(game.join(HUM), b"a hum").expect("a sound");
        fs::write(folders.sources.join("far.wav"), b"far away").expect("a sound");
        fs::write(game.join(BROUGHT), OF_THE_WHOLE).expect("rules");

        let registry = Registry::default();
        let mut prefabs = PrefabFiles::beside(&scene, &folders);

        let read = prefabs.opened(&scene, &registry).expect("a scene");
        let mut bench = Bench::new(Messages::default(), folders);

        bench.document = Some(Document::of(&scene, read, prefabs, registry));
        bench.project = Some(Opened::at(&game).expect("a project"));

        Self { scratch, bench }
    }

    fn rules(&self) -> PathBuf {
        self.scratch.path("game").join(RULES)
    }

    fn document(&mut self) -> &mut Document {
        self.bench.document.as_mut().expect("a scene")
    }

    fn says(&mut self) -> Tailored {
        self.bench.what_is_asked().expect("a file").of_the_file
    }

    fn who_says(&mut self, field: Field) -> Option<PathBuf> {
        let stands = self.bench.what_is_asked().expect("a file");

        stands.who_says(field).map(|by| by.file.clone())
    }
}

#[test]
fn what_is_asked_of_one_file_is_one_deed_written_beside_it_as_the_scene_is_saved() {
    let mut benched = Benched::set_up();

    let of_the_whole = benched.scratch.path("game").join(BROUGHT);
    let quieter = Tailored {
        silence_under: Some(-70.0),
        ..Tailored::default()
    };

    benched.bench.opens_what_is_asked_of(HUM);

    assert_eq!(benched.says(), Tailored::default());
    assert_eq!(
        benched.who_says(Field::SilenceUnder).as_ref(),
        Some(&of_the_whole)
    );
    assert!(!benched.document().is_unsaved());

    benched.bench.asks_of_the_file(quieter.clone(), None);

    let beside = benched.rules();

    assert_eq!(benched.says(), quieter);
    assert_eq!(
        benched.who_says(Field::SilenceUnder).as_ref(),
        Some(&beside)
    );
    assert_eq!(benched.who_says(Field::Mono).as_ref(), Some(&of_the_whole));
    assert!(!beside.exists());

    benched.document().save().expect("it is saved");

    assert_eq!(
        Rules::at(&beside).expect("rules").say_of("hum.wav"),
        quieter
    );
    assert!(!benched.document().is_unsaved());

    benched.document().undo();

    assert_eq!(benched.says(), Tailored::default());
    assert_eq!(
        benched.who_says(Field::SilenceUnder).as_ref(),
        Some(&of_the_whole)
    );
}

#[test]
fn a_value_drawn_out_by_one_hand_is_taken_back_whole() {
    let mut benched = Benched::set_up();

    benched.bench.opens_what_is_asked_of(HUM);

    for over in [0.1, 0.2, 0.3] {
        let says = Tailored {
            loops_over: Some(over),
            ..Tailored::default()
        };

        benched.bench.asks_of_the_file(says, Some(Hand(7)));
    }

    assert_eq!(benched.says().loops_over, Some(0.3));

    benched.document().undo();

    assert_eq!(benched.says().loops_over, None);
}

#[test]
fn a_file_of_a_pack_or_out_of_the_project_is_only_told_about() {
    let mut benched = Benched::set_up();

    let game = benched.scratch.path("game");
    let packed = Packing {
        name: "hum.wav".to_owned(),
        from: game.join(HUM),
    };

    Pack::written(&game.join("yard.laurus"), &[packed]).expect("a pack");

    for (file, why_not) in [
        ("yard.laurus/hum.wav", NotAsked::OfAPack),
        ("far.wav", NotAsked::LiesOutside),
    ] {
        benched.bench.opens_what_is_asked_of(file);

        let asked = benched.bench.asked.as_ref().expect("a file");

        assert_eq!((asked.file.as_str(), asked.why_not), (file, Some(why_not)));

        benched.bench.asks_of_the_file(
            Tailored {
                mono: Some(true),
                ..Tailored::default()
            },
            None,
        );

        assert!(!benched.document().is_unsaved());
    }
}

#[test]
fn the_inspector_says_what_holds_for_a_file_and_by_which_file_of_rules() {
    let mut benched = Benched::set_up();

    benched.bench.opens_what_is_asked_of(HUM);

    let stands = benched.bench.what_is_asked().expect("a file");
    let project = benched.scratch.path("game");

    let told = |field| brought::told_of(&stands, field, Some(&project));

    assert_eq!(told(Field::SilenceUnder), "-50 dB, by brought.toml");
    assert_eq!(told(Field::Mono), "yes, by brought.toml");
    assert_eq!(told(Field::LoopsOver), "nothing asks for it");
}

fn words_in(shape: &Shape, words: &mut Vec<String>) {
    match shape {
        Shape::Text(text) => words.push(text.galley.text().to_owned()),
        Shape::Vec(shapes) => shapes.iter().for_each(|shape| words_in(shape, words)),
        _ => {}
    }
}

#[test]
fn the_page_of_a_sound_shows_what_suits_a_sound_and_changes_nothing_by_being_shown() {
    let mut benched = Benched::set_up();
    let context = Context::default();
    let mut words = Vec::new();

    look::dressed(&context);
    benched.bench.opens_what_is_asked_of(HUM);

    for _ in 0..3 {
        let bench = &mut benched.bench;
        let mut shown = context.run_ui(egui::RawInput::default(), |ui| brought::show(ui, bench));

        words.clear();
        shown.textures_delta.clear();

        for clipped in &shown.shapes {
            words_in(&clipped.shape, &mut words);
        }
    }

    let shows = |said: &str| words.iter().any(|word| word == said);

    assert!(shows(brought::TITLE), "{words:?}");
    assert!(shows("-50 dB, by brought.toml"), "{words:?}");
    assert!(shows(brought::said_of(Field::LoopsOver)), "{words:?}");
    assert!(!shows(brought::said_of(Field::MostAcross)), "{words:?}");
    assert!(!shows(brought::said_of(Field::TurnsGreen)), "{words:?}");
    assert!(!shows(brought::said_of(Field::AsNumbers)), "{words:?}");
    assert!(!shows(brought::said_of(Field::Packs)), "{words:?}");
    assert!(!benched.document().is_unsaved());
}

#[test]
fn the_page_of_a_picture_shows_its_four_fields_and_writes_and_undoes_them() {
    const ROCKS: &str = "sounds/rocks.png";

    let mut benched = Benched::set_up();
    let context = Context::default();
    let mut words = Vec::new();
    let game = benched.scratch.path("game");

    fs::write(game.join(ROCKS), b"a picture").expect("a picture");
    look::dressed(&context);
    benched.bench.opens_what_is_asked_of(ROCKS);

    for _ in 0..3 {
        let bench = &mut benched.bench;
        let mut shown = context.run_ui(egui::RawInput::default(), |ui| brought::show(ui, bench));

        words.clear();
        shown.textures_delta.clear();

        for clipped in &shown.shapes {
            words_in(&clipped.shape, &mut words);
        }
    }

    let shows = |said: &str| words.iter().any(|word| word == said);

    for field in [
        Field::MostAcross,
        Field::TurnsGreen,
        Field::AsNumbers,
        Field::Packs,
    ] {
        assert!(shows(brought::said_of(field)), "{field:?}: {words:?}");
    }

    assert!(!shows(brought::said_of(Field::Mono)), "{words:?}");

    let asked = Tailored {
        turns_green: Some(true),
        as_numbers: Some(false),
        packs: Some(false),
        ..Tailored::default()
    };

    benched.bench.asks_of_the_file(asked.clone(), None);
    benched.document().save().expect("it is saved");

    let beside = benched.rules();

    assert_eq!(
        Rules::at(&beside).expect("rules").say_of("rocks.png"),
        asked
    );

    benched.document().undo();

    assert_eq!(benched.says(), Tailored::default());
    assert!(benched.document().is_unsaved());
}

#[test]
fn the_page_of_a_model_shows_its_four_fields_and_writes_and_undoes_them() {
    const HERO: &str = "sounds/hero.glb";

    let mut benched = Benched::set_up();
    let context = Context::default();
    let mut words = Vec::new();
    let game = benched.scratch.path("game");

    fs::write(game.join(HERO), b"a model").expect("a model");
    look::dressed(&context);
    benched.bench.opens_what_is_asked_of(HERO);

    for _ in 0..3 {
        let bench = &mut benched.bench;
        let mut shown = context.run_ui(egui::RawInput::default(), |ui| brought::show(ui, bench));

        words.clear();
        shown.textures_delta.clear();

        for clipped in &shown.shapes {
            words_in(&clipped.shape, &mut words);
        }
    }

    let shows = |said: &str| words.iter().any(|word| word == said);

    for field in [
        Field::Scale,
        Field::Turned,
        Field::LeavesOut,
        Field::ClipsASecond,
    ] {
        assert!(shows(brought::said_of(field)), "{field:?}: {words:?}");
    }

    assert!(!shows(brought::said_of(Field::Mono)), "{words:?}");
    assert!(!shows(brought::said_of(Field::MostAcross)), "{words:?}");

    let asked = Tailored {
        scale: Some(0.5),
        turned: Some([0.0, 90.0, 0.0]),
        leaves_out: Some(vec![
            Pattern::read("Helper").expect("a pattern"),
            Pattern::read("LOD*").expect("a pattern"),
        ]),
        clips_a_second: Some(15),
        ..Tailored::default()
    };

    benched.bench.asks_of_the_file(asked.clone(), None);

    let stands = benched.bench.what_is_asked().expect("a file");

    assert_eq!(
        brought::told_of(&stands, Field::Scale, Some(&game)),
        "0.5 ×, by sounds/brought.toml"
    );
    assert_eq!(
        brought::told_of(&stands, Field::Turned, Some(&game)),
        "0°, 90°, 0°, by sounds/brought.toml"
    );
    assert_eq!(
        brought::told_of(&stands, Field::LeavesOut, Some(&game)),
        "Helper, LOD*, by sounds/brought.toml"
    );
    assert_eq!(
        brought::told_of(&stands, Field::ClipsASecond, Some(&game)),
        "15 /s, by sounds/brought.toml"
    );

    benched.document().save().expect("it is saved");

    let beside = benched.rules();

    assert_eq!(Rules::at(&beside).expect("rules").say_of("hero.glb"), asked);

    benched.document().undo();

    assert_eq!(benched.says(), Tailored::default());
    assert!(benched.document().is_unsaved());
}
