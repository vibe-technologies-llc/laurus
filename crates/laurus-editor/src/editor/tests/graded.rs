use std::fs;

use laurus_platform::Key;
use laurus_render::Grading;
use laurus_scene::View;

use super::{Driven, id};
use crate::{bench::Ask, files::Kind};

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

const VIEW_WITH_DISPLAY: &str = "laurus = \"scene\"
version = 1

[entities.eye]
place.at = [0.0, 1.0, 6.0]
view = { stops = 3.0, white = 5000.0, gain = [1.5, 1.0, 1.0], contrast = 1.2 }
";

#[test]
fn a_view_standing_in_the_viewport_changes_its_display_and_undoes_it_at_once() {
    let Some(mut driven) = Driven::with("graded-view", |folder| {
        fs::write(folder.join("scene.toml"), VIEW_WITH_DISPLAY).expect("a scene");
    }) else {
        return;
    };

    driven.stage.wait_for_what_is_coming();
    driven.editor.choose("eye").expect("it is there");
    driven.frame(&[]);

    driven.writes_over("1.5", "2");
    driven.press(Key::Tab);
    driven.frame(&[]);
    driven.frame(&[]);

    assert_eq!(driven.eye().gain[0], 2.0);
    assert_eq!(driven.view.grade.grade.gain[0], 2.0);

    driven.press(Key::Enter);

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.view.grade.grade.gain[0], 1.5);

    driven.writes_over("3", "4");
    driven.press(Key::Tab);
    driven.frame(&[]);
    driven.writes_over("5000", "6000");
    driven.press(Key::Tab);
    driven.frame(&[]);

    assert_eq!(
        driven.view.exposure,
        laurus_render::Exposure::Held { stops: 4.0 }
    );
    assert_eq!(driven.view.white, Some(6000.0));
}

#[test]
fn a_view_added_from_here_keeps_its_display() {
    let Some(mut driven) = Driven::with("graded-view-added", |folder| {
        fs::write(folder.join("scene.toml"), VIEW_WITH_DISPLAY).expect("a scene");
    }) else {
        return;
    };

    driven.editor.bench.asks.push(Ask::ViewFromHere);
    driven.frame(&[]);
    driven.frame(&[]);

    let views: Vec<View> = driven
        .document()
        .scene()
        .entities
        .values()
        .filter_map(|written| written.part::<View>())
        .collect();

    assert_eq!(views.len(), 2);
    assert!(views.iter().all(|view| {
        view.stops == Some(3.0)
            && view.white == Some(5000.0)
            && view.gain == [1.5, 1.0, 1.0]
            && view.contrast == 1.2
    }));
}

#[test]
fn a_view_added_from_here_keeps_the_table_it_names() {
    let Some(mut driven) = Driven::with("graded-view-table", |folder| {
        let scene = VIEW_WITH_DISPLAY.replace(
            "contrast = 1.2",
            "contrast = 1.2, table = \"dusk.cube\", table_shows = 0.5",
        );

        fs::write(folder.join("scene.toml"), scene).expect("a scene");
        fs::write(folder.join("dusk.cube"), A_TABLE).expect("a table");
    }) else {
        return;
    };

    driven.stage.wait_for_what_is_coming();
    driven.frame(&[]);
    driven.editor.bench.asks.push(Ask::ViewFromHere);
    driven.frame(&[]);
    driven.frame(&[]);

    let views: Vec<View> = driven
        .document()
        .scene()
        .entities
        .values()
        .filter_map(|written| written.part::<View>())
        .collect();

    assert_eq!(views.len(), 2);
    assert!(
        views
            .iter()
            .all(|view| view.table == "dusk.cube" && view.table_shows == 0.5),
        "{views:?}"
    );
}

#[test]
fn flying_near_another_view_takes_nothing_of_its_display() {
    let Some(mut driven) = Driven::with("graded-view-near", |folder| {
        let scene = format!(
            "{VIEW_WITH_DISPLAY}\n[entities.other]\nplace.at = [9.0, 1.0, 6.0]\nview = {{ contrast = 0.5 }}\n"
        );

        fs::write(folder.join("scene.toml"), scene).expect("a scene");
    }) else {
        return;
    };

    driven.stage.wait_for_what_is_coming();
    driven.frame(&[]);
    driven.frame(&[]);

    let stood = driven.view;
    let mut flown = stood;

    flown.position.x = 8.9;
    driven.editor.panels.viewport.stands_at = Some(flown);
    driven.frame(&[]);
    driven.frame(&[]);

    assert_eq!(driven.view.position, flown.position);
    assert_eq!(driven.view.grade, stood.grade);
}
