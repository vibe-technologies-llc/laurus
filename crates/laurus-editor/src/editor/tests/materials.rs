use std::fs;

use egui::{DragAndDrop, Pos2, vec2};
use glam::Vec3;
use laurus_platform::{Button, Event, Key, Modifiers, Position, Press, Size};
use laurus_runtime::{MaterialDrafts, Opened, Pointed, Roots, as_png, material_among};
use laurus_scene::{Kind as Field, MaterialFile, Model, Value};

use super::{Driven, button, id, moved};
use crate::{
    bench::Ask,
    dock::Pane,
    dragging::Load,
    files::{Found, Kind},
    panels::{
        files::{IS_WORN_BY_THE_CHOSEN, MAKES_ONE_AFTER_IT, MAKES_ONE_OF_IT},
        inspector::OPENS_THE_MATERIAL,
        tree::{AS_IT_WAS_MADE, WEARS},
    },
    pictured::Look,
};

const OAK: &str = "materials/oak.toml";
const SAID_OF_OAK: &str = "laurus = \"material\"\nversion = 1\n\nroughness = 0.8\n";
const SHIFT: Modifiers = Modifiers {
    shift: true,
    control: false,
    alt: false,
    logo: false,
};
const A_CHAIR: &str = "laurus = \"scene\"
version = 1

[entities.chair]
model = { file = \"models/chair.glb\", wears = \"materials/oak.toml\" }

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";

fn a_picture() -> Vec<u8> {
    let pixels = [[0.8, 0.4, 0.2, 1.0]; 64];
    let size = Size {
        width: 8,
        height: 8,
    };

    as_png(&pixels, size, false).expect("a picture")
}

impl Driven {
    fn with_oak(named: &str) -> Option<Self> {
        let mut driven = Self::in_a_project(named)?;

        let game = driven.folder.join("game");
        let scene = game.join("scenes/scene.toml");

        fs::create_dir_all(game.join("materials")).expect("a folder");
        fs::create_dir_all(game.join("models")).expect("a folder");
        fs::write(game.join(OAK), SAID_OF_OAK).expect("a material");
        fs::write(
            game.join("models/chair.glb"),
            laurus_asset::Plain::Ball.as_glb(),
        )
        .expect("a model");
        fs::write(game.join("materials/brick wall.png"), a_picture()).expect("a picture");
        fs::write(&scene, A_CHAIR).expect("a scene");

        driven.opens(&scene);
        driven.stage.wait_for_what_is_coming();
        driven.editor.bench.files.look_again();
        driven.until("oak among the files", |driven| driven.lists(OAK));

        Some(driven)
    }

    fn lists(&self, file: &str) -> bool {
        self.editor
            .bench
            .files
            .all()
            .any(|found| found.file == file)
    }

    fn material(&self, file: &str) -> MaterialFile {
        let path = self.folder.join("game").join(file);

        MaterialFile::read(&fs::read_to_string(path).expect("a file")).expect("a material")
    }

    fn opens_the_material(&mut self, file: &str) {
        self.editor
            .bench
            .asks
            .push(Ask::OpenMaterial(file.to_owned()));

        for _ in 0..3 {
            self.frame(&[]);
        }
    }

    fn shows_the_folder(&mut self, folder: &str) {
        self.brings_up(Pane::Files);
        self.opens_among_the_files(folder);
        self.frame(&[]);
    }

    fn chooses_from_the_menu_of(&mut self, file: &str, said: &str) {
        self.frame(&[]);

        let at = self.finds(file).expect("it is among the files");

        self.right_click(at);
        self.click_on(said);

        for _ in 0..3 {
            self.frame(&[]);
        }
    }

    fn says_of(&self, file: &str, field: &str) -> Option<Value> {
        self.document().material(file)?.said(field)
    }

    fn wears(&self, word: &str) -> String {
        self.document().scene().entities[&id(word)]
            .part::<Model>()
            .expect("a model")
            .wears
    }
}

#[test]
fn a_material_is_changed_in_the_inspector_and_shown_worn_before_it_is_saved() {
    let Some(mut driven) = Driven::with_oak("material-inspector") else {
        return;
    };

    driven.opens_the_material(OAK);

    let said = driven.said();

    for row in [
        "Made after",
        "Roughness",
        "Metal",
        "Glow",
        "Transparency",
        "oak",
    ] {
        assert!(said.contains(&row), "{row} is not among {said:?}");
    }

    driven.editor.bench.has_the_material_say(
        OAK,
        "colour",
        Some(&Value::Three([0.0, 0.0, 1.0])),
        None,
    );
    driven.frame(&[]);
    driven.stage.wait_for_what_is_coming();

    assert!(
        driven
            .editor
            .bench
            .document
            .as_ref()
            .expect("a document")
            .is_unsaved()
    );
    assert_eq!(driven.material(OAK).said("colour"), None);

    driven.editor.bench.asks.push(Ask::Save);
    driven.until("it is saved", |driven| !driven.document().is_unsaved());

    assert_eq!(
        driven.material(OAK).said("colour"),
        Some(Value::Three([0.0, 0.0, 1.0]))
    );
}

#[test]
fn a_value_of_a_material_dragged_along_its_row_is_one_deed() {
    let Some(mut driven) = Driven::with_oak("material-dragged") else {
        return;
    };

    driven.opens_the_material(OAK);

    let row = driven.finds("0.8").expect("the row of its roughness");
    let rough = |driven: &Driven| match driven.says_of(OAK, "roughness") {
        Some(Value::Number(share)) => share,
        said => panic!("{said:?}"),
    };

    driven.drag(row, row - vec2(60.0, 0.0));

    assert!(rough(&driven) < 0.7, "{}", rough(&driven));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(rough(&driven), 0.8);
    assert!(!driven.document().is_unsaved());
}

#[test]
fn a_picture_that_waits_for_a_value_is_given_it_in_the_same_deed() {
    let Some(mut driven) = Driven::with_oak("material-waits") else {
        return;
    };
    let picture = Value::Text("materials/worn.png".to_owned());

    driven.opens_the_material(OAK);

    for (field, brings) in [
        ("finish_picture", "metal"),
        ("glow_picture", "nits"),
        ("sheen_picture", "sheen"),
        ("seeps_picture", "seeps"),
        ("seeps_forward_picture", "seeps_forward"),
        ("coat_picture", "coat"),
        ("coat_relief_picture", "coat"),
        ("grain_picture", "grain"),
    ] {
        driven
            .editor
            .bench
            .has_the_material_say(OAK, field, Some(&picture), None);

        assert_eq!(driven.says_of(OAK, field).as_ref(), Some(&picture));
        assert!(driven.says_of(OAK, brings).is_some());

        driven.press_with_control(Key::KeyZ);

        assert_eq!(driven.says_of(OAK, field), None);
        assert_eq!(driven.says_of(OAK, brings), None);
    }
}

#[test]
fn a_material_is_made_plain_of_a_picture_and_after_another() {
    let Some(mut driven) = Driven::with_oak("material-made") else {
        return;
    };

    driven.editor.bench.makes_a_plain_material(None);
    driven.until("it is open", |driven| {
        driven.editor.bench.material.as_deref() == Some("materials/material.toml")
    });

    assert_eq!(
        driven.material("materials/material.toml"),
        MaterialFile::default()
    );

    driven.shows_the_folder("materials");
    driven.chooses_from_the_menu_of("brick wall.png", MAKES_ONE_OF_IT);

    let of_the_picture = driven.editor.bench.material.clone().expect("one is open");

    assert!(
        of_the_picture.starts_with("materials/brick"),
        "{of_the_picture}"
    );
    assert_eq!(
        driven.material(&of_the_picture).files().collect::<Vec<_>>(),
        ["materials/brick wall.png"]
    );

    driven.chooses_from_the_menu_of("oak.toml", MAKES_ONE_AFTER_IT);

    let made = driven.editor.bench.material.clone().expect("one is open");

    assert_ne!(made, OAK);
    assert_eq!(driven.material(&made), MaterialFile::after(OAK));
    assert_eq!(
        driven
            .editor
            .bench
            .material_in_whole()
            .and_then(|known| known.is.as_ref().ok())
            .map(|resolved| resolved.material.roughness),
        Some(0.8)
    );
}

#[test]
fn a_material_moved_among_the_files_is_named_where_it_went_by_all_that_names_it() {
    let Some(mut driven) = Driven::with_oak("material-moved") else {
        return;
    };
    let game = driven.folder.join("game");
    let after = "materials/waxed.toml";

    fs::write(
        game.join(after),
        format!("{SAID_OF_OAK}\n").replace("roughness = 0.8", "after = \"materials/oak.toml\""),
    )
    .expect("a material");
    fs::create_dir_all(game.join("wood")).expect("a folder");
    fs::write(game.join("wood/plank.ogg"), []).expect("a file");
    driven.editor.bench.files.look_again();
    driven.until("all are listed", |driven| {
        driven.lists(after) && driven.lists("wood/plank.ogg")
    });
    driven.opens_the_material(OAK);

    let moving = driven
        .editor
        .bench
        .would_move(OAK, Some("wood"))
        .expect("it may move");

    driven.editor.bench.moves(&moving);
    driven.frame(&[]);
    driven.frame(&[]);

    assert!(game.join("wood/oak.toml").is_file());
    assert_eq!(driven.wears("chair"), "wood/oak.toml");
    assert_eq!(
        driven.editor.bench.material.as_deref(),
        Some("wood/oak.toml")
    );
    assert_eq!(
        driven.says_of(after, "after"),
        Some(Value::Text("wood/oak.toml".to_owned()))
    );
}

#[test]
fn what_a_thing_wears_is_a_row_a_slot_and_opens_the_material() {
    let Some(mut driven) = Driven::with_oak("material-rows") else {
        return;
    };

    driven.editor.choose("chair").expect("a chair");

    for _ in 0..3 {
        driven.frame(&[]);
    }

    let slots = driven.editor.bench.slots.clone();

    assert!(!slots.is_empty());

    driven.scrolls_to("All of it");

    for slot in &slots {
        assert!(driven.said().contains(&slot.as_str()), "{slot} has no row");
    }

    driven.click_on(OPENS_THE_MATERIAL);
    driven.frame(&[]);

    assert_eq!(driven.editor.bench.material.as_deref(), Some(OAK));

    driven.editor.bench.choose(&id("chair"), false);

    assert_eq!(driven.editor.bench.material, None);
}

#[test]
fn a_material_among_the_files_is_a_ball_that_wears_it_and_one_click_opens_it() {
    let Some(mut driven) = Driven::with_oak("material-tile") else {
        return;
    };

    driven.shows_the_folder("materials");
    driven.until("a ball", |driven| {
        matches!(
            driven.editor.panels.files.drawn_as.get(OAK),
            Some(Look::Picture { .. })
        )
    });
    driven.click_on("oak.toml");
    driven.until("the ball in the inspector", |driven| {
        !driven.editor.is_picturing()
    });

    assert_eq!(driven.editor.bench.material.as_deref(), Some(OAK));
    assert!(driven.said().contains(&"oak on a ball"));
    assert!(!driven.document().is_unsaved());
}

#[test]
fn every_picture_of_a_material_takes_a_picture_and_no_other_kind() {
    use laurus_scene::{Material, Part as _};

    use crate::panels::inspector::names_a_file;

    for field in Material::FIELDS
        .iter()
        .filter(|field| field.kind == Field::Text)
    {
        let takes = names_a_file(Material::NAME, field.name);

        let is_to_take = match field.name {
            "after" => Kind::Material,
            "code" => Kind::Shader,
            _ => Kind::Picture,
        };

        assert_eq!(takes, Some(is_to_take), "{}", field.name);
    }
}

#[test]
fn the_files_of_music_are_offered_among_the_sounds_and_its_words_are_no_files() {
    use crate::panels::inspector::names_a_file;

    assert_eq!(names_a_file("layer", "file"), Some(Kind::Sound));
    assert_eq!(names_a_file("music", "stinger"), Some(Kind::Sound));
    assert_eq!(names_a_file("music", "comes"), None);
    assert_eq!(names_a_file("layer", "state"), None);
}

fn the_seat_of_the_chair() -> Option<Option<Pointed>> {
    Some(Some(Pointed {
        id: id("chair"),
        metres_ahead: 5.0,
        facing: Vec3::Z,
        slot: Some("seat".to_owned()),
    }))
}

impl Driven {
    fn begins_to_carry(&mut self, file: &str) {
        let load = Load::File(Found {
            kind: Kind::Material,
            file: file.to_owned(),
        });

        DragAndDrop::set_payload(&self.editor.face.context, load);
    }

    fn over_the_chair(&mut self) -> Pos2 {
        let at = self.editor.panels.viewport.shown_in.center();

        self.frame(&[moved(at)]);
        self.frame(&[button(Button::Left, Press::Pressed)]);
        self.begins_to_carry(OAK);
        self.frame(&[moved(at + vec2(1.0, 0.0))]);
        self.found = the_seat_of_the_chair();
        self.frame(&[moved(at)]);
        self.frame(&[]);

        at
    }

    fn lets_the_material_go(&mut self) {
        self.frame(&[button(Button::Left, Press::Released)]);
        self.found = the_seat_of_the_chair();
        self.frame(&[]);
        self.frame(&[]);
    }
}

#[test]
fn a_material_let_go_over_a_thing_is_worn_by_the_slot_beneath_or_with_shift_by_all_of_it() {
    let Some(mut driven) = Driven::with_oak("material-dropped") else {
        return;
    };

    driven.over_the_chair();

    assert!(
        driven
            .said()
            .contains(&"Worn by seat of chair, with Shift by all of it"),
        "{:?}",
        driven.said()
    );

    driven.lets_the_material_go();

    assert_eq!(driven.wears("chair"), "materials/oak.toml");

    driven
        .editor
        .bench
        .has_worn(&[id("chair")].into(), None, "");
    driven.over_the_chair();
    driven.lets_the_material_go();

    assert_eq!(driven.wears("chair"), "seat: materials/oak.toml");

    driven.press_with_control(Key::KeyZ);
    driven.over_the_chair();
    driven.frame(&[Event::Modified(SHIFT)]);

    assert!(driven.said().contains(&"Worn by all of chair"));

    driven.lets_the_material_go();
    driven.frame(&[Event::Modified(Modifiers::default())]);

    assert_eq!(driven.wears("chair"), "materials/oak.toml");
}

#[test]
fn a_material_let_go_over_what_wears_none_is_refused_and_changes_nothing() {
    let Some(mut driven) = Driven::with_oak("material-refused") else {
        return;
    };
    let at = driven.over_the_chair();

    driven.found = Some(None);
    driven.frame(&[moved(at)]);
    driven.frame(&[]);

    assert!(driven.said().contains(&"Nothing here wears a material"));

    driven.frame(&[button(Button::Left, Press::Released)]);
    driven.frame(&[]);

    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn a_material_from_elsewhere_let_go_over_a_thing_is_copied_into_the_project_and_worn() {
    let Some(mut driven) = Driven::with_oak("material-brought") else {
        return;
    };
    let steel = driven.elsewhere("steel.toml", SAID_OF_OAK.replace("0.8", "0.2").as_bytes());
    let at = driven.editor.panels.viewport.shown_in.center();

    driven.frame(&[Event::FilesDropped {
        at: Position {
            x: f64::from(at.x),
            y: f64::from(at.y),
        },
        files: vec![steel],
    }]);
    driven.found = the_seat_of_the_chair();
    driven.until("it is worn", |driven| {
        driven.wears("chair").contains("seat: materials/steel.toml")
    });

    assert!(driven.folder.join("game/materials/steel.toml").is_file());
}

#[test]
fn a_picture_from_elsewhere_let_go_over_a_slot_of_a_material_is_copied_and_put_into_it() {
    let Some(mut driven) = Driven::with_oak("material-picture") else {
        return;
    };
    let relief = driven.elsewhere("bumps.png", &a_picture());

    driven.opens_the_material(OAK);
    driven.scrolls_to("Relief picture");

    let row = driven.finds("Relief picture").expect("its row") + vec2(150.0, 0.0);

    driven.frame(&[Event::FilesDropped {
        at: Position {
            x: f64::from(row.x),
            y: f64::from(row.y),
        },
        files: vec![relief],
    }]);
    driven.until("it is in the slot", |driven| {
        driven.says_of(OAK, "relief_picture") == Some(Value::Text("pictures/bumps.png".to_owned()))
    });

    assert!(driven.folder.join("game/pictures/bumps.png").is_file());

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.says_of(OAK, "relief_picture"), None);
}

#[test]
fn what_is_chosen_wears_a_material_from_its_menu() {
    let Some(mut driven) = Driven::with_oak("material-menu") else {
        return;
    };

    driven.editor.choose("chair").expect("a chair");
    driven.frame(&[]);

    let row = driven.row_of("chair");

    driven.right_click(row);
    driven.click_on(WEARS);
    driven.click_on(AS_IT_WAS_MADE);

    assert_eq!(driven.wears("chair"), "");

    driven.shows_the_folder("materials");
    driven.chooses_from_the_menu_of("oak.toml", IS_WORN_BY_THE_CHOSEN);

    assert_eq!(driven.wears("chair"), OAK);
}

#[test]
fn a_material_let_go_with_its_pictures_reads_in_the_scene_with_none_missing() {
    let Some(mut driven) = Driven::in_a_project("material-whole") else {
        return;
    };

    let steel = driven.elsewhere(
        "steel.toml",
        b"laurus = \"material\"\nversion = 1\n\ncolour_picture = \"bumps.png\"\n",
    );
    let at = driven.editor.panels.viewport.shown_in.center();

    driven.elsewhere("bumps.png", &a_picture());
    driven.found = Some(None);
    driven.frame(&[Event::FilesDropped {
        at: Position {
            x: f64::from(at.x),
            y: f64::from(at.y),
        },
        files: vec![steel],
    }]);
    driven.until("it is here", |driven| {
        driven.was_told("materials/steel.toml is in the project now")
    });

    let game = driven.folder.join("game");
    let scene = game.join("scenes/scene.toml");
    let opened = Opened::around(&scene).expect("a project");

    let roots = Roots::of(&scene, Some(&opened), &driven.folder.join("sources"));

    let read = material_among("materials/steel.toml", &MaterialDrafts::default(), |file| {
        roots.found(file)
    })
    .expect("it reads");

    assert_eq!(read.material.colour_picture, "pictures/bumps.png");
    assert!(roots.found(&read.material.colour_picture).is_ok());
    assert!(!driven.was_told("did not come with it"));
}

#[test]
fn what_did_not_come_with_a_material_is_told_by_name_in_one_message() {
    let Some(mut driven) = Driven::in_a_project("material-lacking") else {
        return;
    };

    let steel = driven.elsewhere(
        "steel.toml",
        b"laurus = \"material\"\nversion = 1\n\n\
          colour_picture = \"gone.png\"\ncode = \"moss.slang\"\n",
    );

    driven.editor.bench.brings_into_a_folder(vec![steel], None);
    driven.until("a word", |driven| {
        driven
            .was_told("materials/steel.toml names what did not come with it: gone.png, moss.slang")
    });
}
