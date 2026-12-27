use std::{
    fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

use egui::{Pos2, vec2};
use glam::{DVec3, Vec3};
use laurus_asset::Plain;
use laurus_platform::{Event, Key, Modifiers, Position};
use laurus_runtime::{Opened, Pointed, Template};
use laurus_scene::Model;

use super::{Driven, SCENE, id};
use crate::document::Document;

const SHIFT: Modifiers = Modifiers {
    shift: true,
    control: false,
    alt: false,
    logo: false,
};

const LONGEST_WAIT: Duration = Duration::from_mins(1);
const BETWEEN_FRAMES: Duration = Duration::from_millis(5);

fn at(point: Pos2) -> Position {
    Position {
        x: f64::from(point.x),
        y: f64::from(point.y),
    }
}

fn over(point: Pos2) -> Event {
    Event::FilesOver { at: at(point) }
}

pub(super) fn dropped(point: Pos2, files: &[&PathBuf]) -> Event {
    Event::FilesDropped {
        at: at(point),
        files: files.iter().copied().cloned().collect(),
    }
}

impl Driven {
    pub(super) fn in_a_project(named: &str) -> Option<Self> {
        let mut driven = Self::new(named)?;

        let game = driven.folder.join("game");
        let scene = game.join("scenes/scene.toml");

        Opened::begun(&game, "game", Template::Walk).expect("a project");
        fs::write(&scene, SCENE).expect("a scene");
        driven.opens(&scene);
        driven.frame(&[]);

        Some(driven)
    }

    pub(super) fn elsewhere(&self, file: &str, bytes: &[u8]) -> PathBuf {
        let folder = self.folder.join("elsewhere");
        let path = folder.join(file);

        fs::create_dir_all(&folder).expect("a folder");
        fs::write(&path, bytes).expect("a file");

        path
    }

    pub(super) fn until(&mut self, what: &str, is_so: impl Fn(&Self) -> bool) {
        let began = Instant::now();

        while began.elapsed() < LONGEST_WAIT {
            if is_so(self) {
                return;
            }

            self.frame(&[]);
            thread::sleep(BETWEEN_FRAMES);
        }

        panic!(
            "{what} never was: {:?}",
            self.editor.bench.messages.among(0..100)
        );
    }

    pub(super) fn until_there(&mut self, word: &str) {
        self.until(word, |driven| {
            driven.document().scene().entities.contains_key(&id(word))
        });
    }

    pub(super) fn was_told(&self, word: &str) -> bool {
        let messages = self.editor.bench.messages.among(0..100);

        messages.iter().any(|message| message.said.contains(word))
    }
}

#[test]
fn a_model_dropped_in_the_view_stands_where_it_was_dropped_and_its_file_is_in_the_project() {
    let Some(mut driven) = Driven::in_a_project("dropped") else {
        return;
    };

    let chair = Plain::Reed.as_glb();
    let file = driven.elsewhere("Red Chair.glb", &chair);
    let shown_in = driven.editor.panels.viewport.shown_in;
    let pixel = shown_in.center() + vec2(120.0, 40.0);

    let asked = pixel - shown_in.min;

    let carried = driven.frame(&[over(pixel)]);

    assert_eq!(
        carried.asks_what_is_at,
        Some([asked.x as u32, asked.y as u32])
    );
    assert!(driven.document().can_undo().is_none());

    let on_a_wall = Some(Some(Pointed {
        id: id("lamp"),
        metres_ahead: 4.0,
        facing: Vec3::Z,
        slot: None,
    }));

    driven.found = None;
    driven.frame(&[dropped(pixel, &[&file])]);
    driven.until("a copy", |driven| driven.was_told("models/Red Chair.glb"));

    assert!(
        !driven
            .document()
            .scene()
            .entities
            .contains_key(&id("red-chair")),
        "it is not placed before it is known where"
    );

    driven.found = on_a_wall;
    driven.until_there("red-chair");
    driven.stage.wait_for_what_is_coming();

    let copy = driven.folder.join("game/models/Red Chair.glb");
    let placed = &driven.document().scene().entities[&id("red-chair")];
    let stands = DVec3::from(driven.place("red-chair").at);
    let ahead = (stands - driven.view.position).dot(driven.view.toward.as_dvec3());

    assert_eq!(
        placed.part::<Model>().map(|model| model.file),
        Some("models/Red Chair.glb".to_owned())
    );
    assert!((ahead - 4.0).abs() < 0.01, "{ahead}");
    assert!(driven.shown(stands).distance(pixel) < 1.0);
    assert_eq!(driven.editor.bench.foremost, Some(id("red-chair")));
    assert_eq!(fs::read(&copy).expect("a copy"), chair);

    driven.press_with_control(Key::KeyZ);

    assert!(
        !driven
            .document()
            .scene()
            .entities
            .contains_key(&id("red-chair"))
    );
    assert!(copy.is_file(), "an undo takes no file away");
}

#[test]
fn what_is_carried_over_the_view_is_shown_where_it_would_stand_until_it_is_gone() {
    let Some(mut driven) = Driven::in_a_project("carried") else {
        return;
    };

    let pixel = driven.editor.panels.viewport.shown_in.center() + vec2(60.0, 60.0);
    let would_stand = |driven: &Driven| driven.editor.panels.viewport.would_stand;

    driven.frame(&[over(pixel)]);
    driven.found = Some(None);
    driven.frame(&[]);

    let stands = would_stand(&driven).expect("it would stand somewhere");

    assert!(stands.y.abs() < 1e-6, "on the ground where nothing is seen");
    assert!(driven.shown(stands).distance(pixel) < 1.0);

    let gone = driven.frame(&[Event::FilesGone]);

    assert_eq!(gone.asks_what_is_at, None);
    assert_eq!(would_stand(&driven), None);

    let outside = driven.frame(&[over(Pos2::new(4.0, 4.0))]);

    assert_eq!(outside.asks_what_is_at, None);
}

#[test]
fn a_file_dropped_on_the_file_of_a_part_is_what_the_part_names() {
    let Some(mut driven) = Driven::in_a_project("field") else {
        return;
    };

    let hums = driven.elsewhere("hums.ogg", b"hums");
    let chair = driven.elsewhere("chair.glb", &Plain::Reed.as_glb());

    driven.editor.choose("lamp").expect("a lamp");

    let chosen = driven.editor.bench.chosen.clone();
    let document = driven.editor.bench.document.as_mut();
    let sound = |document: &Document| {
        let file = document.scene().entities[&id("lamp")]
            .parts
            .get("sound")?
            .get("file")?;

        file.as_str().map(str::to_owned)
    };

    document.expect("a document").put_part(&chosen, "sound");
    driven.frame(&[]);
    driven.frame(&[]);

    let label = driven.finds("File").expect("the row of the file");
    let field = label + vec2(150.0, 0.0);

    driven.frame(&[over(field)]);
    driven.frame(&[dropped(field, &[&chair])]);

    assert!(driven.was_told("another kind of file"));

    driven.frame(&[dropped(field, &[&chair, &hums])]);
    driven.until("a sound", |driven| {
        sound(driven.document()).as_deref() == Some("sounds/hums.ogg")
    });

    driven.press_with_control(Key::KeyZ);

    assert_eq!(sound(driven.document()), None);
}

#[test]
fn what_cannot_be_taken_is_told_and_leaves_the_scene_as_it_was() {
    let Some(mut driven) = Driven::in_a_project("refused") else {
        return;
    };

    let chair = driven.elsewhere("chair.glb", &Plain::Reed.as_glb());
    let notes = driven.elsewhere("notes.txt", b"notes");
    let middle = driven.editor.panels.viewport.shown_in.center();

    driven.frame(&[dropped(middle, &[&notes])]);
    driven.until("a word", |driven| driven.was_told("notes.txt cannot be"));
    driven.frame(&[dropped(Pos2::new(4.0, 4.0), &[&chair])]);

    assert!(driven.was_told("taken by the view"));

    assert_eq!(driven.document().can_undo(), None);
    assert!(!driven.folder.join("game/models/chair.glb").exists());

    driven.press(Key::F5);
    driven.frame(&[dropped(middle, &[&chair])]);
    driven.found = Some(None);
    driven.until("a model in a game that plays", |driven| {
        driven.document().can_undo().is_some()
    });

    assert!(driven.editor.bench.plays);
    assert!(driven.folder.join("game/models/chair.glb").exists());

    driven.press_with_control(Key::KeyZ);
    driven.press_with(SHIFT, Key::F5);

    let alone = driven.folder.join("alone/scene.toml");

    fs::create_dir(driven.folder.join("alone")).expect("a folder");
    fs::write(&alone, SCENE).expect("a scene");
    driven.opens(&alone);
    driven.frame(&[]);
    driven.frame(&[dropped(middle, &[&chair])]);
    driven.until("a word", |driven| driven.was_told("in no project"));

    assert_eq!(driven.document().can_undo(), None);
}
