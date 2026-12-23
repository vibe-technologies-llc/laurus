use std::fs;

use laurus_platform::Key;
use laurus_render::Grading;
use laurus_scene::View;

use super::{Driven, id};
use crate::files::Kind;

const SCENE: &str = "laurus = \"scene\"
version = 1

[entities.eye]
place.at = [0.0, 1.0, 6.0]
view = { gain = [1.5, 1.0, 1.0], table = \"dusk.cube\", vignette = 0.25 }
";
const A_TABLE: &str = "LUT_1D_SIZE 2\n0 0 0\n1 1 1\n";

impl Driven {
    fn eye(&self) -> View {
        self.document().scene().entities[&id("eye")]
            .part::<View>()
            .expect("a view")
    }
}

#[test]
fn the_grade_of_a_view_and_the_file_of_its_table_are_set_in_the_inspector() {
    let Some(mut driven) = Driven::with("graded", |folder| {
        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");

        for named in ["dusk.cube", "dawn.cube"] {
            fs::write(folder.join(named), A_TABLE).expect("a table");
        }
    }) else {
        return;
    };

    driven.stage.wait_for_what_is_coming();
    driven.editor.choose("eye").expect("it is there");
    driven.frame(&[]);

    for label in [
        "Lift",
        "Gamma",
        "Gain",
        "Warmth",
        "Tint",
        "File",
        "Choose a file",
    ] {
        assert!(
            driven.said().contains(&label),
            "{label}: {:?}",
            driven.said()
        );
    }

    driven.writes_over("1.5", "2");
    driven.press(Key::Tab);
    driven.writes_over("dusk.cube", "dawn.cube");
    driven.press(Key::Tab);
    driven.frame(&[]);

    let eye = driven.eye();
    let files: Vec<&str> = driven
        .editor
        .bench
        .files
        .of(Kind::Table)
        .map(|found| found.file.as_str())
        .collect();

    assert_eq!(eye.gain, [2.0, 1.0, 1.0]);
    assert_eq!(eye.table, "dawn.cube");
    assert_eq!(files, ["dawn.cube", "dusk.cube"]);
    assert_ne!(
        driven.stage.view(Some("eye")).expect("a view").grade,
        Grading::NONE
    );
}
