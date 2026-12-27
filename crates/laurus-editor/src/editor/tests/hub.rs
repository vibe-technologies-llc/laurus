use std::{fs, path::PathBuf, thread, time::Duration};

use laurus_asset::shown_in_srgb;
use laurus_git::Repository;
use laurus_platform::Event;
use laurus_runtime::{Opened, Oversight, Size, Snapshot, Template};

use super::{Driven, git::a_repository_in, id, looks::WINDOWS, opened};
use crate::{
    bench::Ask,
    dialog::{Answer, Beginning, Dialog},
    editor::Editor,
    hub::{
        BEGINS, IS_GONE, NO_PICTURE, OPENS_THE_LATEST, TEMPLATES, WELCOMES,
        history::{COMMITS_SHOWN, NO_COMMITS, NOT_IN_GIT, Standing, UNREADABLE},
        takes_off,
    },
    log::Messages,
    unsaved::named_after,
};

const FRAMES_A_DIALOG_COMES_IN: usize = 16;
const FRAMES_UNTIL_THE_HUB_SAYS: usize = 1000;
const BETWEEN_FRAMES: Duration = Duration::from_millis(5);
const SNAPSHOT: Size = Size {
    width: 64,
    height: 36,
};

impl Driven {
    pub fn starts_with_nothing(&mut self) {
        let folders = self.editor.bench.folders.clone();

        *self.editor = Editor::new(Messages::default(), folders).remembering();
        self.frame(&[]);
        self.frame(&[]);
    }

    pub fn begins(&mut self, name: &str, template: Template) -> PathBuf {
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

    pub fn closes(&mut self) -> Oversight {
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

    fn waits_until_it_says(&mut self, said: &str) {
        for _ in 0..FRAMES_UNTIL_THE_HUB_SAYS {
            self.frame(&[]);

            if self.finds(said).is_some() {
                return;
            }

            thread::sleep(BETWEEN_FRAMES);
        }

        panic!("{said} is not among {:?}", self.said());
    }

    fn waits_for_the_history_of(&mut self, folder: &std::path::Path) {
        for _ in 0..FRAMES_UNTIL_THE_HUB_SAYS {
            self.frame(&[]);

            let hub = self.editor.hub.as_ref().expect("the hub");

            if hub.standing_of(folder) != Some(&Standing::Reading) {
                return;
            }

            thread::sleep(BETWEEN_FRAMES);
        }

        panic!("the history of {} was never read", folder.display());
    }

    fn kept_in_git(&mut self, name: &str, subjects: &[&str]) -> (PathBuf, Repository) {
        let folder = self.begins(name, Template::Empty);

        self.closes();

        let begun: Vec<String> = walked(&folder)
            .iter()
            .filter_map(|file| file.strip_prefix(&folder).ok())
            .map(|file| file.to_string_lossy().into_owned())
            .collect();
        let repository = a_repository_in(&folder);

        repository
            .commit_files(&begun, "Begin the project")
            .expect("a commit");

        fs::create_dir_all(folder.join("notes")).expect("a folder");

        for (at, subject) in subjects.iter().enumerate() {
            let file = format!("notes/{at}.txt");

            fs::write(folder.join(&file), subject).expect("a note");
            repository.commit_files(&[file], subject).expect("a commit");
        }

        (folder, repository)
    }

    fn height(&self, said: &str) -> f32 {
        self.finds(said)
            .unwrap_or_else(|| panic!("{said} is not among {:?}", self.said()))
            .y
    }

    fn leads(&self, one: &str, other: &str) -> bool {
        let is_the_large_one = |name: &str| self.height(name) < self.height(OPENS_THE_LATEST);

        is_the_large_one(one) && !is_the_large_one(other)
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
    let Some(mut driven) = Driven::new("hub-starts") else {
        return;
    };

    driven.starts_with_nothing();

    assert!(driven.editor.hub.is_some());
    assert!(driven.editor.bench.document.is_none());

    for said in [BEGINS, WELCOMES] {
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

const fn only_in(template: Template) -> &'static str {
    match template {
        Template::Empty => "view",
        Template::Walk => "person",
        Template::Flat => "runner",
        Template::Several => "someone-1",
        Template::Plugin => "pad",
    }
}

#[test]
fn a_project_begun_from_each_template_on_the_hub_opens() {
    let Some(mut driven) = Driven::new("hub-begins") else {
        return;
    };

    driven.starts_with_nothing();

    for (template, name, ..) in TEMPLATES {
        let called = format!("A {name}");

        driven.scrolls_between(["Begin a project", "Begin a project"], name);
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
        assert!(entities.contains_key(&id(only_in(template))));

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
    let Some(mut driven) = Driven::new("hub-order") else {
        return;
    };

    let alder = driven.begins("Alder", Template::Empty);

    driven.closes();

    let birch = driven.begins("Birch", Template::Walk);

    driven.closes();

    assert!(driven.leads("Birch", "Alder"));
    assert_eq!(opened(&driven)[..2], [birch.clone(), alder.clone()]);
    assert!(driven.finds("Opened less than a minute ago").is_some());

    driven.waits_until_it_says(NOT_IN_GIT);

    driven.click_on("Alder");

    assert_eq!(
        driven.editor.take_what_to_open(),
        Some(alder.join("scenes/start.toml"))
    );

    driven.starts_with_nothing();

    assert!(driven.leads("Birch", "Alder"));
    assert!(driven.editor.face.cut_short.is_empty());

    driven.click_on(OPENS_THE_LATEST);

    assert_eq!(
        driven.editor.take_what_to_open(),
        Some(birch.join("scenes/start.toml"))
    );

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

    assert!(driven.leads("Alder", "Birch"));
    assert!(driven.finds("Opened a while ago").is_some());

    fs::remove_file(driven.folder.join("settings/editor.toml")).expect("a memory");
    driven.starts_with_nothing();

    assert!(driven.finds(WELCOMES).is_some(), "{:?}", driven.said());
}

#[test]
fn a_project_whose_folder_is_gone_is_shown_so_and_one_taken_off_keeps_its_files() {
    let Some(mut driven) = Driven::new("hub-gone") else {
        return;
    };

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

    assert!(driven.finds(WELCOMES).is_some(), "{:?}", driven.said());
}

#[test]
fn nothing_said_on_the_hub_is_cut_short_sideways_in_any_window_at_any_scale() {
    let Some(mut driven) = Driven::new("hub-cut-short") else {
        return;
    };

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
    let Some(mut driven) = Driven::new("hub-picture") else {
        return;
    };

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
    let picture = shown_in_srgb(&fs::read(&kept).expect("a picture")).expect("a png");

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
    let Some(mut driven) = Driven::new("hub-unsaved") else {
        return;
    };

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

#[test]
fn a_card_of_a_repository_shows_its_branch_its_latest_commits_in_order_and_uncommitted_work() {
    let Some(mut driven) = Driven::new("hub-history") else {
        return;
    };

    let (alder, repository) = driven.kept_in_git(
        "Alder",
        &[
            "Plant the first tree",
            "Water it",
            "Prune the branches",
            "Mulch the roots",
        ],
    );

    fs::write(alder.join("notes/draft.txt"), "later").expect("a draft");
    fs::write(alder.join("notes/0.txt"), "planted again").expect("a change");

    driven.starts_with_nothing();
    driven.waits_until_it_says("Mulch the roots");

    let hub = driven.editor.hub.as_ref().expect("the hub");
    let Some(Standing::Kept(kept)) = hub.standing_of(&alder) else {
        panic!("{:?}", hub.standing_of(&alder));
    };
    let branch = kept.branch();

    assert_eq!(kept.commits.len(), COMMITS_SHOWN);
    assert_eq!(kept.changes, 2);

    assert!(driven.finds(&branch).is_some(), "{:?}", driven.said());
    assert!(driven.finds("2 uncommitted changes").is_some());
    assert!(driven.height("Mulch the roots") < driven.height("Prune the branches"));
    assert!(driven.height("Prune the branches") < driven.height("Water it"));
    assert!(driven.finds("Plant the first tree").is_none());
    assert!(driven.finds("less than a minute ago").is_some());
    assert!(driven.editor.face.cut_short.is_empty());

    fs::write(alder.join("notes/gather.txt"), "a fifth").expect("a note");
    repository
        .commit_files(&["notes/gather.txt".to_owned()], "Gather the fruit")
        .expect("a commit");

    driven.frame(&[Event::Focused(true)]);
    driven.waits_until_it_says("Gather the fruit");

    assert!(driven.finds("Water it").is_none());
    assert!(driven.height("Gather the fruit") < driven.height("Mulch the roots"));
}

#[test]
fn a_folder_outside_git_says_so_and_so_does_a_repository_with_no_commits() {
    let Some(mut driven) = Driven::new("hub-outside-git") else {
        return;
    };

    let alder = driven.begins("Alder", Template::Empty);

    driven.closes();

    let birch = driven.begins("Birch", Template::Empty);

    driven.closes();
    a_repository_in(&birch);
    driven.starts_with_nothing();
    driven.waits_for_the_history_of(&alder);
    driven.waits_until_it_says(NO_COMMITS);

    let hub = driven.editor.hub.as_ref().expect("the hub");

    assert_eq!(hub.standing_of(&alder), Some(&Standing::NotInGit));
    assert!(driven.finds(NOT_IN_GIT).is_some(), "{:?}", driven.said());
    assert!(driven.finds(NO_COMMITS).is_some());
}

#[test]
fn a_repository_that_cannot_be_read_is_said_and_the_hub_goes_on() {
    let Some(mut driven) = Driven::new("hub-unreadable") else {
        return;
    };

    let alder = driven.begins("Alder", Template::Empty);

    driven.closes();

    let (birch, _) = driven.kept_in_git("Birch", &["Begin"]);

    fs::create_dir_all(alder.join(".git")).expect("a folder");
    fs::write(alder.join(".git/HEAD"), "not a reference at all").expect("a head");
    driven.starts_with_nothing();
    driven.waits_until_it_says(UNREADABLE);
    driven.waits_for_the_history_of(&birch);

    let hub = driven.editor.hub.as_ref().expect("the hub");

    assert_eq!(hub.standing_of(&alder), Some(&Standing::Unreadable));
    assert!(matches!(hub.standing_of(&birch), Some(Standing::Kept(_))));

    driven.waits_until_it_says("Begin");
    driven.click_on("Birch");

    assert_eq!(
        driven.editor.take_what_to_open(),
        Some(birch.join("scenes/start.toml"))
    );
}

#[test]
fn nothing_on_a_card_of_a_repository_is_cut_short_sideways_in_any_window_at_any_scale() {
    let Some(mut driven) = Driven::new("hub-history-cut-short") else {
        return;
    };

    let (alder, _) = driven.kept_in_git(
        "A project with a name longer than a card is wide",
        &[
            "Begin with a line of a subject that is a great deal longer than a card is wide",
            "Another subject that goes on and on and on past the edge of the card",
            "A third subject, as long as the others, to fill the card to its last line",
        ],
    );

    fs::write(alder.join("notes/draft.txt"), "later").expect("a draft");
    driven.starts_with_nothing();
    driven.waits_for_the_history_of(&alder);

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

#[test]
fn leaving_with_something_hidden_shows_it_again_before_the_picture_and_then_goes() {
    let Some(mut driven) = Driven::new("hub-pictured-whole") else {
        return;
    };
    let hidden = driven
        .document()
        .scene()
        .entities
        .keys()
        .next()
        .expect("an entity")
        .clone();

    driven
        .editor
        .bench
        .kept_back
        .turns_hidden(&[hidden.clone()].into());
    driven.frame(&[]);

    assert!(driven.stage.standing_of(&hidden).is_none());

    driven.editor.is_asked_to_leave();

    let asks = driven.frame(&[]);

    assert!(!driven.editor.leaves());
    assert!(!asks.asks_for_a_snapshot);

    let mut snaps = false;

    for _ in 0..1000 {
        snaps = driven.frame(&[]).asks_for_a_snapshot;

        if driven.editor.leaves() {
            break;
        }
    }

    assert!(driven.editor.leaves() && snaps);
    assert!(driven.stage.standing_of(&hidden).is_some());
}
