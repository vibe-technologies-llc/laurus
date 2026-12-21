use laurus_git::{Error, Head};

use crate::{SCENE, Scratch, committed, made_in, read, written};

#[test]
fn a_branch_is_made_switched_to_and_back_and_the_files_follow() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");

    let first = repository
        .head()
        .expect("a head")
        .branch()
        .expect("a branch")
        .to_owned();

    repository.make_branch("brighter").expect("a branch");

    assert_eq!(
        repository.head().expect("a head"),
        Head::Branch("brighter".to_owned())
    );

    written(&folder, "scene.toml", &SCENE.replace("500.0", "800.0"));
    written(&folder, "scripts/lamp.rhai", "fn ready() {}\n");
    committed(
        &repository,
        &["scene.toml", "scripts/lamp.rhai"],
        "Brighten",
    );

    repository.switch_to(&first).expect("switched");

    assert_eq!(read(&folder, "scene.toml"), SCENE);
    assert!(!folder.join("scripts").exists());
    assert_eq!(repository.changes().expect("changes"), []);
    assert_eq!(repository.branches().expect("branches"), {
        let mut both = vec!["brighter".to_owned(), first.clone()];

        both.sort();
        both
    });

    repository.switch_to("brighter").expect("switched");

    assert!(read(&folder, "scene.toml").contains("800.0"));
    assert_eq!(read(&folder, "scripts/lamp.rhai"), "fn ready() {}\n");
    assert_eq!(repository.changes().expect("changes"), []);
}

#[test]
fn switching_with_changes_not_committed_is_refused_and_touches_nothing() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");
    repository.make_branch("other").expect("a branch");
    written(&folder, "scene.toml", &SCENE.replace("500.0", "800.0"));
    committed(&repository, &["scene.toml"], "Brighten");

    let first = repository.branches().expect("branches");
    let first = first
        .iter()
        .find(|name| *name != "other")
        .expect("the first");

    written(&folder, "scene.toml", &SCENE.replace("500.0", "900.0"));

    assert!(matches!(
        repository.switch_to(first),
        Err(Error::Uncommitted { count: 1 })
    ));
    assert!(read(&folder, "scene.toml").contains("900.0"));
    assert_eq!(
        repository.head().expect("a head"),
        Head::Branch("other".to_owned())
    );
}

#[test]
fn a_file_not_in_git_that_a_switch_would_write_over_refuses_it() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");

    let first = repository
        .head()
        .expect("a head")
        .branch()
        .expect("a branch")
        .to_owned();

    repository.make_branch("other").expect("a branch");
    written(&folder, "script.rhai", "fn ready() {}\n");
    committed(&repository, &["script.rhai"], "Script");
    repository.switch_to(&first).expect("switched");
    written(&folder, "script.rhai", "mine\n");

    assert!(matches!(
        repository.switch_to("other"),
        Err(Error::WouldWriteOver { file }) if file == "script.rhai"
    ));
    assert_eq!(read(&folder, "script.rhai"), "mine\n");
}

#[test]
fn a_branch_that_is_there_or_is_no_name_is_refused() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");
    repository.make_branch("other").expect("a branch");

    assert!(matches!(
        repository.make_branch("other"),
        Err(Error::BranchExists { .. })
    ));
    assert!(matches!(
        repository.make_branch("two words"),
        Err(Error::NotABranchName { .. })
    ));
    assert!(matches!(
        repository.switch_to("nowhere"),
        Err(Error::NoSuchBranch { .. })
    ));
}
