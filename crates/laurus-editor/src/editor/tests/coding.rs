use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use egui::vec2;
use laurus_platform::Key;
use laurus_scene::{MaterialFile, Value};

use super::Driven;
use crate::{
    bench::Ask,
    panels::inspector::{OPENS_ITS_CODE, WRITES_ITS_CODE},
    scripts::tongue::Tongue,
};

const MOSS: &str = "materials/moss.toml";
const ITS_CODE: &str = "materials/moss.slang";
const SAID_OF_MOSS: &str =
    "laurus = \"material\"\nversion = 1\n\ncode = \"materials/moss.slang\"\n";
const PLAIN: &str = "materials/plain.toml";
const SAID_OF_PLAIN: &str =
    "laurus = \"material\"\nversion = 1\n\ncolour = [0.2, 0.4, 0.1]\nroughness = 0.3\n";
const GROWS: &str = "import laurus;

struct Properties
{
    [Number(0.4, 0.0, 1.0)]
    [Hint(\"How wet it is\")]
    float wet;

    [Colour(0.1, 0.3, 0.05)]
    float3 leaves;

    [Switch(1)]
    bool grows;

    [Picture(\"relief\")]
    Picture bark;
};

Surface surfaceAt(Place place, Properties my)
{
    Surface surface = Surface(place);

    surface.colour = my.grows ? my.leaves : float3(0.5);
    surface.roughness = 1.0 - my.wet;

    return surface;
}
";
const A_BALL: &str = "laurus = \"scene\"
version = 1

[entities.stone]
model = { file = \"models/stone.glb\", wears = \"materials/moss.toml\" }

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";

impl Driven {
    fn with_moss(named: &str) -> Option<Self> {
        let mut driven = Self::in_a_project(named)?;

        let game = driven.folder.join("game");
        let scene = game.join("scenes/scene.toml");

        fs::create_dir_all(game.join("materials")).expect("a folder");
        fs::create_dir_all(game.join("models")).expect("a folder");
        fs::write(game.join(MOSS), SAID_OF_MOSS).expect("a material");
        fs::write(game.join(ITS_CODE), GROWS).expect("its code");
        fs::write(game.join(PLAIN), SAID_OF_PLAIN).expect("a material");
        fs::write(
            game.join("models/stone.glb"),
            laurus_asset::Plain::Ball.as_glb(),
        )
        .expect("a model");
        fs::write(&scene, A_BALL).expect("a scene");

        driven.opens(&scene);
        driven.stage.wait_for_what_is_coming();
        driven.editor.bench.files.look_again();
        driven.until("the code among the files", |driven| {
            driven
                .editor
                .bench
                .files
                .all()
                .any(|found| found.file == ITS_CODE)
        });

        Some(driven)
    }

    fn opens_moss(&mut self) {
        self.editor
            .bench
            .asks
            .push(Ask::OpenMaterial(MOSS.to_owned()));
        self.until("what its code declares", |driven| {
            driven.said().contains(&"Wet")
        });
    }

    fn given(&self, name: &str) -> Option<Value> {
        self.document().material(MOSS)?.values().get(name).cloned()
    }

    fn opens_the_text(&mut self, file: &str) {
        self.editor.opens_a_script(file).expect("a text");
        self.frame(&[]);
    }

    fn writes_instead(&mut self, before: &str, after: &str) {
        let tab = self.editor.bench.scripts.front_mut().expect("a tab");
        let was = tab.text.clone();

        tab.text = was.replacen(before, after, 1);
        tab.changed_from(was, 0, 0.0, false);
    }

    fn flaws(&self) -> Vec<(usize, String)> {
        self.editor
            .bench
            .scripts
            .front()
            .expect("a tab")
            .flaws(&[])
            .into_iter()
            .map(|flaw| (flaw.at.line, flaw.says))
            .collect()
    }

    fn is_checked(&self) -> bool {
        self.editor
            .bench
            .scripts
            .front()
            .is_some_and(crate::scripts::tab::Tab::is_checked)
    }
}

#[test]
fn what_code_declares_is_rows_of_the_inspector_and_is_set_as_values_of_the_material() {
    let Some(mut driven) = Driven::with_moss("coding-rows") else {
        return;
    };

    driven.opens_moss();

    let said = driven.said();

    for row in ["Code", "Wet", "Leaves", "Grows", "Bark"] {
        assert!(said.contains(&row), "{row} is not among {said:?}");
    }

    assert!(!said.contains(&"Metal"), "{said:?}");
    assert!(!said.contains(&WRITES_ITS_CODE), "{said:?}");

    let row = driven.finds("0.4").expect("the row of how wet it is");

    driven.drag(row, row + vec2(60.0, 0.0));

    let Some(Value::Number(wet)) = driven.given("wet") else {
        panic!("{:?}", driven.given("wet"));
    };

    assert!(wet > 0.45 && wet <= 1.0, "{wet}");

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.given("wet"), None);

    driven
        .editor
        .bench
        .has_the_code_given(MOSS, "wet", Some(&Value::Number(0.75)), None);
    driven.editor.bench.asks.push(Ask::Save);
    driven.until("it is saved", |driven| !driven.document().is_unsaved());

    let written = fs::read_to_string(driven.folder.join("game").join(MOSS)).expect("a file");

    assert_eq!(
        MaterialFile::read(&written)
            .expect("a material")
            .values()
            .get("wet"),
        Some(&Value::Number(0.75))
    );
}

#[test]
fn a_material_is_worked_out_by_code_that_begins_as_the_material_was() {
    let Some(mut driven) = Driven::with_moss("coding-begun") else {
        return;
    };

    driven
        .editor
        .bench
        .asks
        .push(Ask::OpenMaterial(PLAIN.to_owned()));
    driven.until("the material", |driven| {
        driven.said().contains(&WRITES_ITS_CODE)
    });
    driven.click_on(WRITES_ITS_CODE);
    driven.until("its text", |driven| {
        driven
            .editor
            .bench
            .scripts
            .front()
            .is_some_and(|tab| tab.tongue == Tongue::Slang)
    });

    let text = driven
        .editor
        .bench
        .scripts
        .front()
        .map(|tab| tab.text.clone())
        .expect("a tab");

    assert!(text.contains("[Colour(0.2, 0.4, 0.1)]"), "{text}");
    assert!(text.contains("[Number(0.3, 0.0, 1.0)]"), "{text}");
    assert_eq!(
        driven
            .document()
            .material(PLAIN)
            .and_then(|material| material.said("code")),
        Some(Value::Text("materials/plain.slang".to_owned()))
    );

    driven.until("it is read", Driven::is_checked);

    assert_eq!(driven.flaws(), []);
}

#[test]
fn what_the_compiler_says_stands_beside_the_text_as_it_is_typed_and_goes_once_mended() {
    let Some(mut driven) = Driven::with_moss("coding-typed") else {
        return;
    };

    driven.opens_moss();
    driven.click_on(OPENS_ITS_CODE);
    driven.until("it is read", |driven| {
        driven.editor.bench.scripts.front().is_some() && driven.is_checked()
    });

    assert_eq!(driven.flaws(), []);

    driven.writes_instead("1.0 - my.wet", "1.0 - my.wett");
    driven.until("what is wrong", |driven| !driven.flaws().is_empty());

    let (line, says) = driven.flaws().swap_remove(0);

    assert_eq!(line, 24, "{says}");
    assert!(says.contains("wett"), "{says}");

    driven.writes_instead("my.wett", "my.wet");
    driven.until("nothing is", |driven| {
        driven.is_checked() && driven.flaws().is_empty()
    });
}

#[test]
fn text_that_others_import_is_checked_through_what_imports_it() {
    let Some(mut driven) = Driven::with_moss("coding-imported") else {
        return;
    };
    let materials = driven.folder.join("game/materials");

    fs::write(
        materials.join("drops.slang"),
        "float drops(float2 at)\n{\n    return att.x;\n}\n",
    )
    .expect("a text");
    fs::write(
        materials.join("alone.slang"),
        "float alone() { return 1; }\n",
    )
    .expect("a text");
    fs::write(
        materials.join("moss.slang"),
        GROWS
            .replace("import laurus;", "import laurus;\nimport drops;")
            .replace("1.0 - my.wet", "drops(place.spot.at)"),
    )
    .expect("a text");
    driven.editor.bench.files.look_again();

    driven.opens_the_text("materials/drops.slang");
    driven.until("what is wrong", |driven| !driven.flaws().is_empty());

    let (line, says) = driven.flaws().swap_remove(0);

    assert_eq!(line, 3, "{says}");
    assert!(says.contains("att"), "{says}");

    driven.opens_the_text("materials/alone.slang");
    driven.until("nothing reads it", |driven| {
        driven
            .editor
            .bench
            .scripts
            .front()
            .is_some_and(crate::scripts::tab::Tab::is_read_by_nothing)
    });
}

#[test]
fn code_that_no_longer_compiles_says_why_beside_the_material_and_keeps_its_rows() {
    let Some(mut driven) = Driven::with_moss("coding-broken") else {
        return;
    };

    driven.opens_moss();
    fs::write(
        driven.folder.join("game").join(ITS_CODE),
        GROWS.replace("float3(0.5)", "float3(half)"),
    )
    .expect("a text");
    driven.until("why it does not", |driven| {
        driven
            .said()
            .iter()
            .any(|said| said.starts_with("materials/moss.slang:23:"))
    });

    assert!(driven.said().contains(&"Wet"));
}

#[test]
fn a_text_moved_among_the_files_is_followed_by_what_imports_it_and_one_undo_puts_both_back() {
    let Some(mut driven) = Driven::with_moss("coding-importers") else {
        return;
    };
    let game = driven.folder.join("game");
    let importer = game.join("materials/importer.slang");
    let said = || fs::read_to_string(&importer).expect("the importer");

    fs::create_dir_all(game.join("looks")).expect("a folder");
    fs::write(game.join("materials/noise.slang"), "").expect("a text");
    fs::write(&importer, "import noise;\n").expect("a text");
    driven.editor.bench.files.look_again();
    driven.until("the texts listed", |driven| {
        driven
            .editor
            .bench
            .would_move("materials/noise.slang", Some("looks"))
            .is_ok_and(|moving| !moving.texts.is_empty())
    });

    let moving = driven
        .editor
        .bench
        .would_move("materials/noise.slang", Some("looks"))
        .expect("it may move");

    driven.editor.bench.moves(&moving);
    driven.frame(&[]);

    assert_eq!(said(), "import looks.noise;\n");
    assert!(game.join("looks/noise.slang").is_file());

    driven
        .editor
        .bench
        .document
        .as_mut()
        .expect("a scene")
        .undo();
    driven.editor.bench.does_what_was_undone();

    assert_eq!(said(), "import noise;\n");
    assert!(game.join("materials/noise.slang").is_file());

    driven
        .editor
        .bench
        .document
        .as_mut()
        .expect("a scene")
        .redo();
    driven.editor.bench.does_what_was_undone();

    assert_eq!(said(), "import looks.noise;\n");
    assert!(game.join("looks/noise.slang").is_file());
}

#[cfg(unix)]
#[test]
fn a_move_whose_texts_cannot_be_written_leaves_every_file_where_and_as_it_was() {
    let Some(mut driven) = Driven::with_moss("coding-unwritten") else {
        return;
    };
    let game = driven.folder.join("game");
    let held = game.join("held");
    let allows = |mode| fs::set_permissions(&held, fs::Permissions::from_mode(mode));

    fs::create_dir_all(game.join("looks")).expect("a folder");
    fs::create_dir_all(&held).expect("a folder");
    fs::write(game.join("materials/noise.slang"), "").expect("a text");
    fs::write(held.join("importer.slang"), "import materials.noise;\n").expect("a text");
    driven.editor.bench.files.look_again();
    driven.until("the texts listed", |driven| {
        driven
            .editor
            .bench
            .would_move("materials/noise.slang", Some("looks"))
            .is_ok_and(|moving| !moving.texts.is_empty())
    });

    let moving = driven
        .editor
        .bench
        .would_move("materials/noise.slang", Some("looks"))
        .expect("it may move");

    allows(0o500).expect("the folder is shut");
    driven.editor.bench.moves(&moving);
    allows(0o700).expect("and opened again");

    assert!(game.join("materials/noise.slang").is_file());
    assert!(!game.join("looks/noise.slang").exists());
    assert_eq!(
        fs::read_to_string(held.join("importer.slang")).expect("the importer"),
        "import materials.noise;\n"
    );
}

#[test]
fn code_moved_among_the_files_is_named_where_it_went_by_its_material() {
    let Some(mut driven) = Driven::with_moss("coding-moved") else {
        return;
    };

    fs::create_dir_all(driven.folder.join("game/looks")).expect("a folder");
    driven.opens_moss();

    let moving = driven
        .editor
        .bench
        .would_move(ITS_CODE, Some("looks"))
        .expect("it may move");

    driven.editor.bench.moves(&moving);
    driven.frame(&[]);

    assert!(driven.folder.join("game/looks/moss.slang").is_file());
    assert_eq!(
        driven
            .document()
            .material(MOSS)
            .and_then(|material| material.said("code")),
        Some(Value::Text("looks/moss.slang".to_owned()))
    );
}
