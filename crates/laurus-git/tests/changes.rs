use std::fs;

use laurus_git::Kind;

use crate::{SCENE, Scratch, change, committed, made_in, opened, written};

#[test]
fn every_kind_of_change_is_told_by_its_file() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    written(&folder, "scenes/kept.toml", SCENE);
    written(&folder, "scenes/changed.toml", SCENE);
    written(&folder, "scenes/gone.toml", SCENE);
    committed(
        &repository,
        &[
            "scenes/kept.toml",
            "scenes/changed.toml",
            "scenes/gone.toml",
        ],
        "Begin",
    );

    written(
        &folder,
        "scenes/changed.toml",
        &SCENE.replace("500.0", "800.0"),
    );
    fs::remove_file(folder.join("scenes/gone.toml")).expect("removed");
    written(&folder, "scripts/new.rhai", "fn ready() {}\n");

    assert_eq!(
        repository.changes().expect("changes"),
        [
            change("scenes/changed.toml", Kind::Modified),
            change("scenes/gone.toml", Kind::Deleted),
            change("scripts/new.rhai", Kind::Untracked),
        ]
    );
}

#[test]
fn a_repository_with_nothing_changed_tells_no_change() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");

    assert_eq!(repository.changes().expect("changes"), []);
    assert!(repository.looked().expect("a look").changes.is_empty());
}

#[test]
fn what_is_ignored_is_no_change() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    written(&folder, ".gitignore", "built/\n");
    written(&folder, "built/out.bin", "made");

    assert_eq!(
        repository.changes().expect("changes"),
        [change(".gitignore", Kind::Untracked)]
    );
}

#[test]
fn a_project_inside_a_repository_is_told_only_its_own_changes() {
    let scratch = Scratch::made();
    let folder = scratch.path("all");

    made_in(&folder);
    written(&folder, "elsewhere.txt", "not of the project");
    written(&folder, "game/scene.toml", SCENE);

    let repository = opened(&folder.join("game"));

    assert_eq!(repository.root(), folder);
    assert_eq!(
        repository.changes().expect("changes"),
        [change("game/scene.toml", Kind::Untracked)]
    );
}

#[test]
fn a_file_added_by_another_program_is_told_added() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");
    written(&folder, "other.toml", SCENE);

    let mut index = gix::open(&folder)
        .expect("a repository")
        .open_index()
        .expect("an index");
    let blob = gix::open(&folder)
        .expect("a repository")
        .write_blob(SCENE)
        .expect("a blob")
        .detach();

    index.dangerously_push_entry(
        gix::index::entry::Stat::default(),
        blob,
        gix::index::entry::Flags::empty(),
        gix::index::entry::Mode::FILE,
        "other.toml".into(),
    );
    index.sort_entries();
    index
        .write(Default::default(), gix::fs::SharedPermissions::Umask)
        .expect("the index written");

    assert_eq!(
        repository.changes().expect("changes"),
        [change("other.toml", Kind::Added)]
    );
}
