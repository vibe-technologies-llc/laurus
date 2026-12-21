use laurus_git::{Error, Kind};

use crate::{AUTHOR, EMAIL, SCENE, Scratch, change, committed, made_in, read, written};

#[test]
fn a_commit_takes_the_files_chosen_as_its_author_is_configured_and_leaves_the_rest() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    written(&folder, "scene.toml", SCENE);
    written(&folder, "script.rhai", "fn ready() {}\n");

    let id = repository
        .commit_files(&["scene.toml".to_owned()], "Add the scene")
        .expect("a commit");
    let commit = repository.commit(id).expect("the commit");

    assert_eq!(commit.summary, "Add the scene");
    assert_eq!(commit.author.name, AUTHOR);
    assert_eq!(commit.author.email, EMAIL);
    assert_eq!(
        repository.changes().expect("changes"),
        [change("script.rhai", Kind::Untracked)]
    );
    assert_eq!(read(&folder, "scene.toml"), SCENE);
}

#[test]
fn a_deleted_file_chosen_is_taken_out_of_the_next_commit() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    written(&folder, "scenes/one.toml", SCENE);
    written(&folder, "scenes/two.toml", SCENE);
    committed(
        &repository,
        &["scenes/one.toml", "scenes/two.toml"],
        "Begin",
    );
    std::fs::remove_file(folder.join("scenes/two.toml")).expect("removed");

    let id = repository
        .commit_files(&["scenes/two.toml".to_owned()], "Take two away")
        .expect("a commit");

    assert_eq!(repository.changes().expect("changes"), []);
    assert_eq!(
        repository.changed_by(id).expect("what it changed"),
        [change("scenes/two.toml", Kind::Deleted)]
    );
}

#[test]
fn a_commit_without_files_a_message_or_a_change_is_refused() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");

    let scene = ["scene.toml".to_owned()];

    assert!(matches!(
        repository.commit_files(&[], "Nothing"),
        Err(Error::NothingChosen)
    ));
    assert!(matches!(
        repository.commit_files(&scene, "  \n"),
        Err(Error::NoMessage)
    ));
    assert!(matches!(
        repository.commit_files(&scene, "Again"),
        Err(Error::NothingChanged)
    ));
    assert!(matches!(
        repository.commit_files(&["../out.toml".to_owned()], "Out"),
        Err(Error::LeadsOut { .. })
    ));
    assert_eq!(repository.history(10).expect("a history").len(), 1);
}
