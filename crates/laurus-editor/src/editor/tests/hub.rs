use std::{fs, path::PathBuf};

use laurus_asset::decoded;
use laurus_runtime::{Opened, Oversight, Size, Snapshot, Template};

use super::{Driven, id, looks::WINDOWS, opened};
use crate::{
    bench::Ask,
    dialog::{Answer, Beginning, Dialog},
    editor::Editor,
    hub::{BEGINS, IS_GONE, NO_HISTORY, OPENED_BEFORE, TEMPLATES, takes_off},
    log::Messages,
    unsaved::named_after,
};

const FRAMES_A_DIALOG_COMES_IN: usize = 16;
const NOTHING_YET: &str = "No projects opened yet";
const NO_PICTURE: &str = "No picture yet";
const SNAPSHOT: Size = Size {
    width: 64,
    height: 36,
};

impl Driven {
    fn starts_with_nothing(&mut self) {
        let folders = self.editor.bench.folders.clone();

        self.editor = Editor::new(Messages::default(), folders).remembering();
        self.frame(&[]);
        self.frame(&[]);
    }

    fn begins(&mut self, name: &str, template: Template) -> PathBuf {
        let folder = self.folder.join(name);

        self.editor.answered(Answer::NewProject(Beginning {
            template,
            name: name.to_owned(),
            folder: folder.clone(),
        }));

        let first = self.editor.take_what_to_open().expect("a scene to open");

        self.opens(&first);

        folder
    }

    fn closes(&mut self) -> Oversight {
        self.editor.bench.asks.push(Ask::Close);

        let closed = self.frame(&[]);

        assert!(self.editor.takes_the_wish_to_close());

        self.frame(&[]);

        closed
    }

    fn waits_for_the_dialog(&mut self) {
        for _ in 0..FRAMES_A_DIALOG_COMES_IN {
            self.frame(&[]);
        }
    }

    fn across(&self, said: &str) -> f32 {
        self.finds(said)
            .unwrap_or_else(|| panic!("{said} is not among {:?}", self.said()))
            .x
    }
}

fn red() -> Snapshot {
    Snapshot {
        size: SNAPSHOT,
        pixels: vec![[1.0, 0.0, 0.0, 1.0]; (SNAPSHOT.width * SNAPSHOT.height) as usize],
    }
}

#[test]
fn with_nothing_to_open_the_editor_starts_on_the_hub() {
    let mut driven = Driven::new("hub-starts");

    driven.starts_with_nothing();

    assert!(driven.editor.hub.is_some());
    assert!(driven.editor.bench.document.is_none());

    for said in [BEGINS, OPENED_BEFORE, NOTHING_YET] {
        assert!(
            driven.finds(said).is_some(),
            "{said} is not among {:?}",
            driven.said()
        );
    }

    for (_, name, ..) in TEMPLATES {
        assert!(driven.finds(name).is_some(), "{name}");
    }

    assert!(driven.editor.face.cut_short.is_empty());
}

#[test]
fn a_project_begun_from_each_template_on_the_hub_opens() {
    let mut driven = Driven::new("hub-begins");

    driven.starts_with_nothing();

    for (template, name, ..) in TEMPLATES {
        let called = format!("A {name}");

        driven.click_on(name);

        let Some(Dialog::NewProject {
            template: asked,
            within,
            ..
        }) = &mut driven.editor.dialog
        else {
            panic!("{:?}", driven.editor.dialog);
        };

        assert_eq!(*asked, template);

        *within = driven.folder.display().to_string();

        driven.waits_for_the_dialog();
        driven.click_on("What the project is called");
        driven.types(&called);
        driven.click_on("Create");

        let first = driven.editor.take_what_to_open().expect("a scene to open");
        let folder = driven.folder.join(&called);

        assert_eq!(first, folder.join("scenes/start.toml"));
        assert_eq!(Opened::at(&folder).expect("a project").project.name, called);

        driven.opens(&first);

        let entities = &driven.document().scene().entities;

        assert!(driven.editor.hub.is_none());
        assert!(entities.contains_key(&id("view")));
        assert_eq!(
            entities.contains_key(&id("person")),
            template == Template::Walk
        );
        assert_eq!(
            entities.contains_key(&id("ground")),
            template == Template::Walk
        );

        driven.click_on("Scene");
        driven.click_on("Close project");

        assert!(driven.editor.takes_the_wish_to_close());

        driven.frame(&[]);

        assert!(driven.editor.hub.is_some());
        assert!(driven.editor.bench.document.is_none());
        assert!(driven.finds(&called).is_some(), "{:?}", driven.said());
    }

    driven.click_on("Walk");

    let Some(Dialog::NewProject { within, .. }) = &driven.editor.dialog else {
        panic!("{:?}", driven.editor.dialog);
    };

    assert_eq!(within, &driven.folder.display().to_string());
}

#[test]
fn the_hub_lists_what_was_opened_the_latest_first_and_still_does_once_started_again() {
    let mut driven = Driven::new("hub-order");

    let alder = driven.begins("Alder", Template::Empty);

    driven.closes();

    let birch = driven.begins("Birch", Template::Walk);

    driven.closes();

    assert!(driven.across("Birch") < driven.across("Alder"));
    assert_eq!(opened(&driven)[..2], [birch.clone(), alder.clone()]);
    assert!(driven.finds("Opened less than a minute ago").is_some());
    assert!(driven.finds(NO_HISTORY).is_some());

    driven.click_on("Alder");

    assert_eq!(
        driven.editor.take_what_to_open(),
        Some(alder.join("scenes/start.toml"))
    );

    driven.starts_with_nothing();

    assert!(driven.across("Birch") < driven.across("Alder"));
    assert!(driven.editor.face.cut_short.is_empty());

    fs::write(
        driven.folder.join("settings/editor.toml"),
        format!(
            "laurus = \"editor\"\nversion = 1\nopened = [\"{}\", \"{}\"]\n",
            alder.display(),
            birch.display()
        ),
    )
    .expect("an older memory");

    driven.starts_with_nothing();

    assert!(driven.across("Alder") < driven.across("Birch"));
    assert!(driven.finds("Opened a while ago").is_some());

    fs::remove_file(driven.folder.join("settings/editor.toml")).expect("a memory");
    driven.starts_with_nothing();

    assert!(driven.finds(NOTHING_YET).is_some(), "{:?}", driven.said());
}

#[test]
fn a_project_whose_folder_is_gone_is_shown_so_and_one_taken_off_keeps_its_files() {
    let mut driven = Driven::new("hub-gone");

    let alder = driven.begins("Alder", Template::Empty);

    driven.closes();

    let birch = driven.begins("Birch", Template::Walk);

    driven.closes();
    fs::remove_dir_all(&alder).expect("a folder taken away");
    driven.starts_with_nothing();

    assert!(driven.finds(IS_GONE).is_some(), "{:?}", driven.said());
    assert!(driven.finds("Alder").is_some());

    driven.click_on("Alder");

    assert_eq!(driven.editor.take_what_to_open(), None);

    let files_before: Vec<PathBuf> = walked(&birch);

    driven.click_on(&takes_off("Birch"));

    assert!(driven.finds("Birch").is_none(), "{:?}", driven.said());
    assert_eq!(walked(&birch), files_before);
    assert!(birch.join("project.toml").is_file());
    assert!(!opened(&driven).contains(&birch));

    driven.starts_with_nothing();

    assert!(driven.finds("Birch").is_none());
    assert!(driven.finds(IS_GONE).is_some());

    driven.click_on(&takes_off("Alder"));

    assert!(driven.finds(NOTHING_YET).is_some(), "{:?}", driven.said());
}

#[test]
fn nothing_said_on_the_hub_is_cut_short_sideways_in_any_window_at_any_scale() {
    let mut driven = Driven::new("hub-cut-short");

    let alder = driven.begins(
        "A project with a name longer than a card is wide",
        Template::Empty,
    );

    driven.closes();
    driven.begins("Birch", Template::Walk);
    driven.closes();
    fs::remove_dir_all(&alder).expect("a folder taken away");
    driven.starts_with_nothing();

    for (size, scale) in WINDOWS {
        driven.frame_at(&[], size, scale);
        driven.frame_at(&[], size, scale);

        let cut_short = &driven.editor.face.cut_short;

        assert!(
            cut_short.is_empty(),
            "{cut_short:?} at {size:?} times {scale}"
        );
    }
}

fn walked(folder: &std::path::Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(folder)
        .expect("a folder")
        .flatten()
        .flat_map(|entry| {
            let path = entry.path();

            if path.is_dir() {
                walked(&path)
            } else {
                vec![path]
            }
        })
        .collect();

    found.sort();
    found
}

#[test]
fn a_picture_of_a_project_is_asked_for_as_it_is_saved_closed_and_left_and_shown_on_its_card() {
    let mut driven = Driven::new("hub-picture");

    let alder = driven.begins("Alder", Template::Walk);
    let saved = driven.press_with_control(laurus_platform::Key::KeyS);

    assert!(saved.asks_for_a_snapshot);

    let closed = driven.closes();

    assert!(closed.asks_for_a_snapshot);
    assert!(driven.finds(NO_PICTURE).is_some());

    driven.editor.keeps_the_snapshot(red());
    driven.frame(&[]);
    driven.frame(&[]);

    assert!(driven.finds(NO_PICTURE).is_none(), "{:?}", driven.said());

    driven.editor.album.waits().expect("the picture is written");

    let kept = driven
        .folder
        .join("settings/hub")
        .join(named_after(&alder, "png"));
    let picture = decoded(&fs::read(&kept).expect("a picture")).expect("a png");

    assert_eq!(
        (picture.width, picture.height),
        (SNAPSHOT.width, SNAPSHOT.height)
    );
    assert!(
        picture
            .pixels
            .iter()
            .all(|pixel| pixel[0] > 200 && pixel[1] < 50)
    );

    driven.starts_with_nothing();

    assert!(driven.finds(NO_PICTURE).is_none());

    driven.click_on("Alder");

    let first = driven.editor.take_what_to_open().expect("a scene to open");

    driven.opens(&first);
    driven.editor.bench.asks.push(Ask::Leave);

    assert!(driven.frame(&[]).asks_for_a_snapshot);
    assert!(driven.editor.leaves());

    driven.starts_with_nothing();
    driven.click_on(&takes_off("Alder"));

    assert!(!kept.exists());
    assert!(alder.join("project.toml").is_file());
}

#[test]
fn closing_asks_first_about_what_is_not_saved() {
    let mut driven = Driven::new("hub-unsaved");

    driven.editor.choose("lamp").expect("a lamp");
    driven.press(laurus_platform::Key::Delete);
    driven.click_on("Scene");
    driven.click_on("Close scene");

    assert!(matches!(
        driven.editor.dialog,
        Some(Dialog::Unsaved { then: Ask::Close })
    ));
    assert!(driven.editor.hub.is_none());

    driven.waits_for_the_dialog();
    driven.click_on("Discard");

    assert!(driven.editor.takes_the_wish_to_close());

    driven.frame(&[]);

    assert!(driven.editor.hub.is_some());
    assert!(driven.finds(BEGINS).is_some());
}
