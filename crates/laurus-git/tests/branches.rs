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

fn tracked(folder: &std::path::Path) -> String {
    read(folder, ".git/config")
}

#[test]
fn a_branch_is_named_anew_keeping_what_it_follows_whether_or_not_it_is_stood_on() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    made_in(&folder);
    crate::appended(
        &folder.join(".git/config"),
        "[remote \"origin\"]\n\turl = ../nowhere\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n\
         [branch \"other\"]\n\tremote = origin\n\tmerge = refs/heads/other\n",
    );

    let mut repository = crate::opened(&folder);

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");

    let first = repository.head().expect("a head");
    let first = first.branch().expect("a branch").to_owned();

    repository.make_branch("other").expect("a branch");
    repository.switch_to(&first).expect("switched");

    repository
        .renames_branch("other", "lamps/warm")
        .expect("renamed");

    let config = tracked(&folder);

    assert!(config.contains("[branch \"lamps/warm\"]"), "{config}");
    assert!(!config.contains("[branch \"other\"]"), "{config}");
    assert!(config.contains("merge = refs/heads/other"), "{config}");

    repository.switch_to("lamps/warm").expect("switched");

    let tracking = repository
        .looked()
        .expect("a look")
        .tracking
        .expect("followed");

    assert_eq!(tracking.remote, "origin");

    repository
        .renames_branch("lamps/warm", "warm")
        .expect("renamed");

    assert_eq!(
        repository.head().expect("a head"),
        Head::Branch("warm".to_owned())
    );
    assert_eq!(repository.changes().expect("changes"), []);
    assert!(folder.join(".git/logs/refs/heads/warm").is_file());
    assert!(
        !folder
            .join(".git/logs/refs/heads/lamps")
            .join("warm")
            .exists()
    );
}

#[test]
fn a_branch_with_no_commit_yet_is_named_anew() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let mut repository = made_in(&folder);

    let first = repository.head().expect("a head");
    let first = first.branch().expect("a branch").to_owned();

    repository.renames_branch(&first, "trunk").expect("renamed");

    assert_eq!(
        repository.head().expect("a head"),
        Head::Unborn("trunk".to_owned())
    );
}

#[test]
fn a_name_that_is_taken_in_the_way_or_no_name_is_refused_and_nothing_moves() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let mut repository = made_in(&folder);

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");
    repository.make_branch("other").expect("a branch");
    repository.make_branch("third").expect("a branch");

    let before = repository.branches().expect("branches");

    assert!(matches!(
        repository.renames_branch("other", "third"),
        Err(Error::BranchExists { .. })
    ));
    assert!(matches!(
        repository.renames_branch("other", "third/more"),
        Err(Error::BranchInTheWay { .. })
    ));
    assert!(matches!(
        repository.renames_branch("other", "two words"),
        Err(Error::NotABranchName { .. })
    ));
    assert!(matches!(
        repository.renames_branch("nowhere", "somewhere"),
        Err(Error::NoSuchBranch { .. })
    ));
    assert_eq!(repository.branches().expect("branches"), before);
}

#[test]
fn a_branch_is_taken_away_only_once_what_it_alone_holds_may_be_lost() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    made_in(&folder);
    crate::appended(
        &folder.join(".git/config"),
        "[branch \"other\"]\n\tremote = origin\n",
    );

    let mut repository = crate::opened(&folder);

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");

    let first = repository.head().expect("a head");
    let first = first.branch().expect("a branch").to_owned();

    repository.make_branch("merged").expect("a branch");
    repository.make_branch("other").expect("a branch");
    written(&folder, "a.md", "a\n");
    committed(&repository, &["a.md"], "A");
    written(&folder, "b.md", "b\n");
    committed(&repository, &["b.md"], "B");

    assert!(matches!(
        repository.removes_branch("other", 99),
        Err(Error::StandsOnIt { .. })
    ));

    repository.switch_to(&first).expect("switched");

    assert_eq!(repository.commits_only_on("merged").expect("counted"), 0);
    assert_eq!(repository.commits_only_on("other").expect("counted"), 2);
    assert!(matches!(
        repository.removes_branch("other", 1),
        Err(Error::WouldLose { commits: 2, .. })
    ));
    assert_eq!(repository.branches().expect("branches").len(), 3);

    repository.removes_branch("merged", 0).expect("removed");
    repository.removes_branch("other", 2).expect("removed");

    assert_eq!(repository.branches().expect("branches"), [first]);
    assert!(!tracked(&folder).contains("[branch \"other\"]"));
    assert!(matches!(
        repository.removes_branch("other", 9),
        Err(Error::NoSuchBranch { .. })
    ));
}

#[test]
fn commits_a_branch_of_the_remote_holds_are_not_counted_as_lost() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let mut repository = made_in(&folder);

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");

    let first = repository.head().expect("a head");
    let first = first.branch().expect("a branch").to_owned();

    repository.make_branch("other").expect("a branch");
    written(&folder, "a.md", "a\n");

    let id = repository
        .commit_files(&["a.md".to_owned()], "A")
        .expect("a commit");

    repository.switch_to(&first).expect("switched");

    std::fs::create_dir_all(folder.join(".git/refs/remotes/origin")).expect("a folder");
    std::fs::write(
        folder.join(".git/refs/remotes/origin/other"),
        format!("{id}\n"),
    )
    .expect("what the remote has");

    assert_eq!(repository.commits_only_on("other").expect("counted"), 0);

    repository.removes_branch("other", 0).expect("removed");
}

#[test]
fn a_branch_another_working_folder_stands_on_is_neither_renamed_nor_taken_away() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let mut repository = made_in(&folder);

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");

    let is_installed = std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success());

    if !is_installed {
        return;
    }

    let added = std::process::Command::new("git")
        .args(["worktree", "add", "-b", "there", "../there"])
        .current_dir(&folder)
        .output()
        .expect("git runs");

    assert!(added.status.success(), "{added:?}");
    assert!(matches!(
        repository.removes_branch("there", 9),
        Err(Error::CheckedOutElsewhere { .. })
    ));
    assert!(matches!(
        repository.renames_branch("there", "here"),
        Err(Error::CheckedOutElsewhere { .. })
    ));
}

#[test]
fn no_branch_is_renamed_while_a_merge_is_underway() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let mut repository = made_in(&folder);

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");

    let first = repository.head().expect("a head");
    let first = first.branch().expect("a branch").to_owned();

    repository.make_branch("other").expect("a branch");
    written(&folder, "scene.toml", &SCENE.replace("500.0", "1800.0"));
    committed(&repository, &["scene.toml"], "Brighten");
    repository.switch_to(&first).expect("switched");
    written(&folder, "scene.toml", &SCENE.replace("500.0", "100.0"));
    committed(&repository, &["scene.toml"], "Dim");
    repository.merge_branch("other").expect("merged");

    assert!(matches!(
        repository.renames_branch("other", "brighter"),
        Err(laurus_git::Error::MergeUnderway)
    ));
}
