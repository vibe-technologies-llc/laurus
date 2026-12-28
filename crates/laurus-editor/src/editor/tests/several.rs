use std::fs;

use egui::{Pos2, vec2};
use laurus_platform::Key;

use super::{
    Driven,
    aloud::{SHIFT, labels},
    dropped::dropped,
    id,
};
use crate::{dragging::Refused, files::Kind, look};

const TWO_STEPS: &str = "steps/one.ogg\nsteps/two.ogg";

impl Driven {
    fn with_a_sound(named: &str) -> Option<Self> {
        let mut driven = Self::in_a_project(named)?;

        let game = driven.folder.join("game");

        fs::create_dir_all(game.join("steps")).expect("a folder");
        fs::create_dir_all(game.join("feet")).expect("a folder");

        for file in ["steps/one.ogg", "steps/two.ogg", "feet/other.ogg"] {
            fs::write(game.join(file), file).expect("a sound");
        }

        driven.editor.bench.files.look_again();
        driven.until("all are listed", |driven| {
            driven.editor.bench.files.of(Kind::Sound).count() == 3
        });
        driven.editor.choose("lamp").expect("a lamp");

        let chosen = driven.editor.bench.chosen.clone();
        let document = driven.editor.bench.document.as_mut();

        document.expect("a document").put_part(&chosen, "sound");
        driven.frame(&[]);
        driven.frame(&[]);

        Some(driven)
    }

    fn files_named(&self) -> String {
        self.document().scene().entities[&id("lamp")]
            .parts
            .get("sound")
            .and_then(|sound| sound.get("file")?.as_str())
            .unwrap_or_default()
            .to_owned()
    }

    fn names_files(&mut self, files: &str) {
        let chosen = self.editor.bench.chosen.clone();
        let document = self.editor.bench.document.as_mut();

        document.expect("a document").set(
            &chosen,
            "sound",
            "file",
            &laurus_scene::Value::Text(files.to_owned()),
            None,
        );
        self.frame(&[]);
        self.frame(&[]);
    }

    fn row_of_a_file(&self, at: u8) -> Pos2 {
        let first = self.finds("File").expect("the row of the files");

        first + vec2(180.0, f32::from(at) * (look::CONTROL + look::SMALL))
    }
}

#[test]
fn files_dropped_on_the_file_of_a_sound_are_all_named_and_one_past_the_last_is_added() {
    let Some(mut driven) = Driven::with_a_sound("several-dropped") else {
        return;
    };

    let hums = driven.elsewhere("hums.ogg", b"hums");
    let hisses = driven.elsewhere("hisses.ogg", b"hisses");
    let hoots = driven.elsewhere("hoots.ogg", b"hoots");
    let first = driven.row_of_a_file(0);

    driven.frame(&[dropped(first, &[&hums, &hisses])]);
    driven.until("two sounds", |driven| {
        driven.files_named() == "sounds/hums.ogg\nsounds/hisses.ogg"
    });
    driven.frame(&[]);
    driven.frame(&[]);

    let past_the_last = driven.row_of_a_file(2);

    driven.frame(&[dropped(past_the_last, &[&hoots])]);
    driven.until("three sounds", |driven| {
        driven.files_named() == "sounds/hums.ogg\nsounds/hisses.ogg\nsounds/hoots.ogg"
    });

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.files_named(), "sounds/hums.ogg\nsounds/hisses.ogg");
}

#[test]
fn a_file_of_several_is_typed_and_taken_out_by_keys_and_each_row_has_a_name() {
    let Some(mut driven) = Driven::with_a_sound("several-typed") else {
        return;
    };

    driven.names_files(TWO_STEPS);

    let past_the_last = driven.row_of_a_file(2);

    driven.click(past_the_last);
    driven.types("feet/other.ogg");
    driven.press(Key::Enter);
    driven.frame(&[]);

    assert_eq!(driven.files_named(), format!("{TWO_STEPS}\nfeet/other.ogg"));

    let told = driven.reads();
    let said = labels(&told);

    for row in ["Sound 2", "Sound 3", "Sound 4", "Take out Sound 2"] {
        assert!(said.contains(&row), "{row} is not among {said:?}");
    }

    driven.click(driven.row_of_a_file(2));

    let mut stops = 0;

    while driven.stands_on() != "Take out Sound 2" {
        driven.press_with(SHIFT, Key::Tab);
        stops += 1;

        assert!(stops < 8, "{}", driven.stands_on());
    }

    driven.press(Key::Space);
    driven.frame(&[]);

    assert_eq!(driven.files_named(), "steps/one.ogg\nfeet/other.ogg");
}

#[test]
fn a_file_that_is_one_of_several_is_followed_where_it_is_moved() {
    let Some(mut driven) = Driven::with_a_sound("several-moved") else {
        return;
    };

    driven.names_files(TWO_STEPS);

    let moving = driven
        .editor
        .bench
        .would_move("steps/two.ogg", Some("feet"))
        .expect("it may move");

    driven.editor.bench.moves(&moving);
    driven.frame(&[]);

    assert_eq!(driven.files_named(), "steps/one.ogg\nfeet/two.ogg");
    assert!(driven.folder.join("game/feet/two.ogg").is_file());
}

#[test]
fn several_files_are_reordered_by_pointer_and_one_undo_takes_it_back() {
    let Some(mut driven) = Driven::with_a_sound("several-reordered-by-pointer") else {
        return;
    };

    driven.names_files("steps/one.ogg\nsteps/two.ogg\nfeet/other.ogg");

    let before = driven.files_named();

    driven.drag(driven.row_of_a_file(2), driven.row_of_a_file(0));
    driven.frame(&[]);

    assert_eq!(
        driven.files_named(),
        "feet/other.ogg\nsteps/one.ogg\nsteps/two.ogg"
    );

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.files_named(), before);
}

#[test]
fn several_files_are_reordered_by_control_arrows_and_one_undo_takes_it_back() {
    let Some(mut driven) = Driven::with_a_sound("several-reordered-by-keys") else {
        return;
    };

    driven.names_files(TWO_STEPS);
    driven.click(driven.row_of_a_file(1));
    driven.press_with_control(Key::ArrowUp);

    assert_eq!(driven.files_named(), "steps/two.ogg\nsteps/one.ogg");

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.files_named(), TWO_STEPS);
}

#[test]
fn gives_way_is_among_the_entities_one_can_add() {
    let Some(mut driven) = Driven::new("gives-way-addable") else {
        return;
    };

    driven.click_on("Add entity");
    driven.click_on("Gives way");
    driven.frame(&[]);

    assert!(
        driven
            .document()
            .scene()
            .entities
            .values()
            .any(|entity| entity.parts.contains_key("gives_way"))
    );
}

#[test]
fn a_file_another_scene_or_a_script_names_among_several_is_not_moved_from_under_it() {
    let Some(mut driven) = Driven::with_a_sound("several-elsewhere") else {
        return;
    };
    let game = driven.folder.join("game");
    let scene = game.join("cellar.toml");
    let script = game.join("knocks.rhai");

    let refused_by = |driven: &mut Driven| {
        driven.editor.bench.files.look_again();
        driven.frame(&[]);

        for _ in 0..60 {
            driven.frame(&[]);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        match driven
            .editor
            .bench
            .would_move("steps/two.ogg", Some("feet"))
        {
            Err(Refused::NamedBy(by)) => Some(by),
            _ => None,
        }
    };

    assert_eq!(refused_by(&mut driven), None);

    fs::write(
        &scene,
        "laurus = \"scene\"\nversion = 1\n\n[entities.steps]\nsound.file = \"\"\"\nsteps/one.ogg\nsteps/two.ogg\"\"\"\n",
    )
    .expect("a scene");

    assert_eq!(refused_by(&mut driven).as_deref(), Some("cellar.toml"));

    fs::remove_file(scene).expect("it is gone");
    fs::write(
        script,
        "fn begins() { play(\"steps/one.ogg\\nsteps/two.ogg\", stands_at(me), 0); }",
    )
    .expect("a script");

    assert_eq!(refused_by(&mut driven).as_deref(), Some("knocks.rhai"));
}
