use std::{fs, path::Path, thread, time::Duration};

use laurus_git::{Kind, Repository};
use laurus_scene::{Lamp, Whose};
use tracing::Level;

use super::{Driven, SCENE, id};
use crate::{
    bench::Ask,
    dock::Pane,
    panels::{
        conflicts::{SETTLES, all_of},
        git::{ABORTS, COMMITS, FINISHES, MAKES_A_REPOSITORY, MERGES},
    },
    versions::Of,
};

const FRAMES_UNTIL_GIT_ANSWERS: usize = 1000;
const BETWEEN_FRAMES: Duration = Duration::from_millis(5);
const LEFT_OUT: &str = "settings/\nlibrary/\nsaves/\n";
const SCRIPT: &str = "fn ready() {\n    lamp(500.0);\n}\n";

pub(super) fn a_repository_in(folder: &Path) -> Repository {
    let repository = Repository::made(folder).expect("a repository");

    let mut config = fs::read_to_string(folder.join(".git/config")).expect("its config");

    config.push_str("[user]\n\tname = Ada Lovelace\n\temail = ada@example.org\n");
    fs::write(folder.join(".git/config"), config).expect("a config");

    drop(repository);

    Repository::open(folder)
        .expect("a repository")
        .expect("one is there")
}

fn committed_and_changed(named: &str) -> Option<Driven> {
    Driven::with(named, |folder| {
        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        fs::write(folder.join(".gitignore"), LEFT_OUT).expect("what is left out");

        let repository = a_repository_in(folder);

        repository
            .commit_files(&["scene.toml".to_owned(), ".gitignore".to_owned()], "Begin")
            .expect("a commit");
        fs::write(folder.join("scene.toml"), SCENE.replace("500.0", "800.0")).expect("a scene");
        fs::write(folder.join("lamp.rhai"), "fn ready() {}\n").expect("a script");
    })
}

fn in_conflict(named: &str) -> Option<Driven> {
    diverged(
        named,
        [
            "lamp.rhai",
            &SCRIPT.replace("500.0", "300.0"),
            &SCRIPT.replace("500.0", "800.0"),
        ],
    )
}

fn diverged(named: &str, [file, ours, theirs]: [&str; 3]) -> Option<Driven> {
    Driven::with(named, |folder| {
        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        fs::write(folder.join(".gitignore"), LEFT_OUT).expect("what is left out");
        fs::write(folder.join("lamp.rhai"), SCRIPT).expect("a script");

        let repository = a_repository_in(folder);
        let first = || {
            repository
                .head()
                .expect("a head")
                .branch()
                .expect("a branch")
                .to_owned()
        };
        let files = ["scene.toml", ".gitignore", "lamp.rhai"].map(str::to_owned);

        repository.commit_files(&files, "Begin").expect("a commit");

        let first = first();

        repository.make_branch("brighter").expect("a branch");
        fs::write(folder.join(file), theirs).expect("a file");
        repository
            .commit_files(&[file.to_owned()], "Brighten")
            .expect("a commit");
        repository.switch_to(&first).expect("switched");
        fs::write(folder.join(file), ours).expect("a file");
        repository
            .commit_files(&[file.to_owned()], "Dim")
            .expect("a commit");
    })
}

impl Driven {
    fn waits_for_git(&mut self) {
        for _ in 0..FRAMES_UNTIL_GIT_ANSWERS {
            self.frame(&[]);

            if !self.editor.bench.versions.is_waiting()
                && self.editor.bench.versions.going.is_none()
            {
                self.frame(&[]);

                return;
            }

            thread::sleep(BETWEEN_FRAMES);
        }

        panic!("git never answered");
    }

    fn merges_the_other_branch(&mut self) {
        self.shows_git();
        self.click_on(MERGES);
        self.click_on("brighter");
        self.waits_for_git();
    }

    fn opens_the_conflict_in(&mut self, file: &str) {
        self.click_on(file);
        self.waits_for_git();
    }

    fn scene_on_disk(&self) -> String {
        fs::read_to_string(self.folder.join("scene.toml")).expect("a scene")
    }

    fn files_in_conflict(&self) -> Vec<String> {
        self.editor
            .bench
            .versions
            .look
            .as_ref()
            .and_then(|look| look.merging.as_ref())
            .map(|merging| merging.conflicts.clone())
            .expect("a merge underway")
    }

    fn shows_git(&mut self) {
        self.editor.brings_up(Some(Pane::Git));
        self.waits_for_git();
    }
}

#[test]
fn what_changed_since_the_last_commit_is_shown_marked_and_committed_from_the_git_pane() {
    let Some(mut driven) = committed_and_changed("git-commits") else {
        return;
    };

    driven.shows_git();

    let versions = &driven.editor.bench.versions;
    let changes = &versions.look.as_ref().expect("a look").changes;

    assert_eq!(
        changes
            .iter()
            .map(|change| (change.file.as_str(), change.kind))
            .collect::<Vec<_>>(),
        [
            ("lamp.rhai", Kind::Untracked),
            ("scene.toml", Kind::Modified)
        ]
    );
    assert_eq!(
        versions.kind_of(&driven.folder.join("scene.toml")),
        Some(Kind::Modified)
    );
    assert!(driven.finds("scene.toml").is_some(), "{:?}", driven.said());

    driven.click_on("Message of the commit");
    driven.types("Brighten the lamp");
    driven.click_on(&format!("{COMMITS} 2 files"));
    driven.waits_for_git();

    let versions = &driven.editor.bench.versions;
    let last = driven.editor.bench.messages.last().expect("a message");

    assert_eq!(last.level, Level::INFO);
    assert!(
        last.said.starts_with("Committed 2 files as "),
        "{}",
        last.said
    );
    assert_eq!(versions.look.as_ref().expect("a look").changes, []);
    assert_eq!(versions.history[0].summary, "Brighten the lamp");
    assert_eq!(versions.history[0].author.name, "Ada Lovelace");
    assert_eq!(versions.kind_of(&driven.folder.join("scene.toml")), None);
    assert!(driven.editor.panels.git.message.is_empty());
}

#[test]
fn a_project_in_no_repository_is_offered_one_and_it_is_made() {
    let Some(mut driven) = Driven::new("git-makes") else {
        return;
    };

    driven.shows_git();

    assert!(!driven.editor.bench.versions.is_a_repository());

    driven.click_on(MAKES_A_REPOSITORY);
    driven.waits_for_git();

    assert!(driven.folder.join(".git").is_dir());
    assert!(driven.editor.bench.versions.is_a_repository());
    assert_eq!(
        driven
            .editor
            .bench
            .versions
            .kind_of(&driven.folder.join("scene.toml")),
        Some(Kind::Untracked)
    );
}

#[test]
fn a_switch_with_changes_not_committed_is_refused_and_says_why() {
    let Some(mut driven) = committed_and_changed("git-switch") else {
        return;
    };

    let repository = Repository::open(&driven.folder)
        .expect("a repository")
        .expect("one is there");
    let first = repository
        .head()
        .expect("a head")
        .branch()
        .expect("a branch")
        .to_owned();

    repository.make_branch("other").expect("a branch");
    driven.waits_for_git();
    driven.editor.bench.asks.push(Ask::SwitchTo(first));
    driven.waits_for_git();

    let last = driven.editor.bench.messages.last().expect("a message");

    assert_eq!(last.level, Level::ERROR);
    assert!(last.said.contains("commit them first"), "{}", last.said);
    assert!(
        fs::read_to_string(driven.folder.join("scene.toml"))
            .expect("a scene")
            .contains("800.0")
    );
}

#[test]
fn a_merge_in_conflict_is_shown_settled_and_finished_from_the_git_pane() {
    let Some(mut driven) = in_conflict("git-merges") else {
        return;
    };

    driven.shows_git();
    driven.click_on(MERGES);
    driven.click_on("brighter");
    driven.waits_for_git();

    let merging = driven
        .editor
        .bench
        .versions
        .look
        .as_ref()
        .and_then(|look| look.merging.clone())
        .expect("a merge underway");

    assert_eq!(merging.conflicts, ["lamp.rhai"]);
    assert_eq!(merging.message, "Merge branch 'brighter'");
    assert!(
        fs::read_to_string(driven.folder.join("lamp.rhai"))
            .expect("a script")
            .contains("<<<<<<<")
    );

    driven.click_on("lamp.rhai");
    driven.waits_for_git();

    assert!(matches!(
        &driven.editor.bench.versions.diff,
        Some((Of::Conflicted(file), _)) if file == "lamp.rhai"
    ));
    assert!(
        driven.finds("+     lamp(800.0);").is_some(),
        "{:?}",
        driven.said()
    );
    assert!(
        driven.finds("-     lamp(300.0);").is_some(),
        "{:?}",
        driven.said()
    );

    driven.click_on("Theirs");
    driven.waits_for_git();

    assert_eq!(
        driven
            .editor
            .bench
            .versions
            .look
            .as_ref()
            .and_then(|look| look.merging.as_ref())
            .map(|merging| merging.conflicts.len()),
        Some(0)
    );

    driven.click_on(FINISHES);
    driven.waits_for_git();

    let versions = &driven.editor.bench.versions;
    let last = driven.editor.bench.messages.last().expect("a message");

    assert_eq!(last.level, Level::INFO);
    assert!(
        last.said.starts_with("Finished the merge as "),
        "{}",
        last.said
    );
    assert_eq!(
        versions.look.as_ref().and_then(|look| look.merging.clone()),
        None
    );
    assert_eq!(versions.history[0].summary, "Merge branch 'brighter'");
    assert_eq!(
        fs::read_to_string(driven.folder.join("lamp.rhai")).expect("a script"),
        SCRIPT.replace("500.0", "800.0")
    );
}

#[test]
fn a_merge_in_conflict_is_aborted_from_the_git_pane_and_the_files_come_back() {
    let Some(mut driven) = in_conflict("git-aborts") else {
        return;
    };

    driven.shows_git();
    driven
        .editor
        .bench
        .asks
        .push(Ask::Merge("brighter".to_owned()));
    driven.waits_for_git();
    driven.click_on(ABORTS);
    driven.waits_for_git();

    let versions = &driven.editor.bench.versions;
    let look = versions.look.as_ref().expect("a look");

    assert_eq!(look.merging, None);
    assert_eq!(look.changes, []);
    assert_eq!(versions.history[0].summary, "Dim");
    assert_eq!(
        fs::read_to_string(driven.folder.join("lamp.rhai")).expect("a script"),
        SCRIPT.replace("500.0", "300.0")
    );
}

#[test]
fn a_scene_in_conflict_is_settled_entity_by_entity_and_finished_from_the_git_pane() {
    let ours = SCENE
        .replace("[0.0, 1.0, 0.0]", "[1.0, 1.0, 0.0]")
        .replace("500.0", "300.0");
    let theirs = SCENE
        .replace("[0.0, 1.0, 0.0]", "[5.0, 1.0, 0.0]")
        .replace("500.0", "800.0")
        .replace("[2.0, 1.0, 0.0]", "[2.0, 1.0, 9.0]");

    let Some(mut driven) = diverged("git-entities", ["scene.toml", &ours, &theirs]) else {
        return;
    };

    driven.merges_the_other_branch();
    driven.opens_the_conflict_in("scene.toml");

    assert_eq!(driven.files_in_conflict(), ["scene.toml"]);
    assert!(
        driven.finds("2 in question").is_some() && driven.finds("1 merged").is_some(),
        "{:?}",
        driven.said()
    );

    driven.click_on(SETTLES);
    driven.click_on("lamp: ours");
    driven.click_on("lamp, Place at: theirs");
    driven.waits_for_git();

    assert!(driven.scene_on_disk().contains("<<<<<<<"));

    driven.click_on("1 merged");

    assert!(driven.finds("2, 1, 9").is_some(), "{:?}", driven.said());

    driven.click_on(SETTLES);
    driven.waits_for_git();

    let settled = driven.scene_on_disk();

    assert_eq!(driven.files_in_conflict(), [""; 0]);
    assert!(settled.contains("lumens = 300.0"), "{settled}");
    assert!(settled.contains("[5.0, 1.0, 0.0]"), "{settled}");
    assert!(settled.contains("[2.0, 1.0, 9.0]"), "{settled}");

    driven.click_on(FINISHES);
    driven.waits_for_git();

    let look = driven.editor.bench.versions.look.as_ref().expect("a look");

    assert_eq!(look.merging, None);
    assert_eq!(look.changes, []);
    assert_eq!(driven.scene_on_disk(), settled);
}

#[test]
fn a_scene_where_each_side_changed_something_else_asks_nothing_and_is_settled_at_once() {
    let ours = SCENE.replace("lumens = 500.0", "lumens = 300.0");
    let theirs = SCENE.replace(
        "lamp.lumens = 500.0",
        "lamp.lumens = 500.0\nlamp.kelvin = 2100.0",
    );

    let Some(mut driven) = diverged("git-asks-nothing", ["scene.toml", &ours, &theirs]) else {
        return;
    };

    driven.merges_the_other_branch();

    assert_eq!(driven.files_in_conflict(), ["scene.toml"]);

    driven.opens_the_conflict_in("scene.toml");

    assert!(
        driven.finds("0 in question").is_some(),
        "{:?}",
        driven.said()
    );

    driven.click_on(SETTLES);
    driven.waits_for_git();

    let lit = |driven: &Driven| -> Lamp {
        driven.document().scene().entities[&id("lamp")]
            .part()
            .expect("a lamp")
    };
    let merged = Lamp {
        lumens: 300.0,
        kelvin: 2100.0,
        ..Lamp::default()
    };

    for _ in 0..FRAMES_UNTIL_GIT_ANSWERS {
        if lit(&driven) == merged {
            break;
        }

        driven.frame(&[]);
        thread::sleep(BETWEEN_FRAMES);
    }

    assert_eq!(driven.files_in_conflict(), [""; 0]);
    assert_eq!(lit(&driven), merged);
    assert!(!driven.document().is_unsaved());
}

#[test]
fn every_question_is_answered_at_once_and_forgotten_when_the_merge_is_aborted() {
    let moved = |to: &str| SCENE.replace("[0.0, 1.0, 0.0]", to).replace("500.0", "9.0");
    let ours = moved("[1.0, 1.0, 0.0]");
    let theirs = moved("[5.0, 1.0, 0.0]") + "\n[sky]\nlux = 5.0\n";

    let Some(mut driven) = diverged("git-at-once", ["scene.toml", &ours, &theirs]) else {
        return;
    };

    driven.merges_the_other_branch();
    driven.opens_the_conflict_in("scene.toml");
    driven.click_on(all_of(Whose::Theirs));

    assert!(
        driven.finds("1 of 1 answered").is_some(),
        "{:?}",
        driven.said()
    );

    driven.click_on(ABORTS);
    driven.waits_for_git();
    driven.merges_the_other_branch();
    driven.opens_the_conflict_in("scene.toml");

    assert!(
        driven.finds("0 of 1 answered").is_some(),
        "{:?}",
        driven.said()
    );

    driven.click_on(all_of(Whose::Theirs));
    driven.click_on(SETTLES);
    driven.waits_for_git();

    assert_eq!(driven.files_in_conflict(), [""; 0]);
    assert!(driven.scene_on_disk().contains("[5.0, 1.0, 0.0]"));
    assert!(driven.scene_on_disk().contains("lux = 5.0"));
}

#[test]
fn a_side_that_does_not_read_as_a_scene_is_settled_whole_and_says_why() {
    let ours = SCENE.replace("500.0", "300.0");
    let theirs = SCENE
        .replace("500.0", "800.0")
        .replace("version = 1", "version = 9");

    let Some(mut driven) = diverged("git-later", ["scene.toml", &ours, &theirs]) else {
        return;
    };

    driven.merges_the_other_branch();
    driven.opens_the_conflict_in("scene.toml");

    let says_why = driven
        .said()
        .iter()
        .any(|said| said.contains("theirs does not read as a scene"));

    assert!(says_why, "{:?}", driven.said());
    assert!(driven.finds(SETTLES).is_none());
    assert!(
        driven.finds("- version = 1").is_some(),
        "{:?}",
        driven.said()
    );

    driven.click_on("Ours");
    driven.waits_for_git();

    assert_eq!(driven.files_in_conflict(), [""; 0]);
    assert_eq!(driven.scene_on_disk(), ours);
}
