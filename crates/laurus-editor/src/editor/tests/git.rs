use std::{fs, path::Path, thread, time::Duration};

use laurus_git::{Kind, Repository};
use tracing::Level;

use super::{Driven, SCENE};
use crate::{
    bench::Ask,
    dock::Pane,
    panels::git::{ABORTS, COMMITS, FINISHES, MAKES_A_REPOSITORY, MERGES},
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
        fs::write(folder.join("lamp.rhai"), SCRIPT.replace("500.0", "800.0")).expect("a script");
        repository
            .commit_files(&["lamp.rhai".to_owned()], "Brighten")
            .expect("a commit");
        repository.switch_to(&first).expect("switched");
        fs::write(folder.join("lamp.rhai"), SCRIPT.replace("500.0", "300.0")).expect("a script");
        repository
            .commit_files(&["lamp.rhai".to_owned()], "Dim")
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
