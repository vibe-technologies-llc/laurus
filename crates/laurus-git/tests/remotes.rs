use std::path::{Path, PathBuf};

use laurus_git::{Error, Kind, Progress, Pulled, Pushed, Repository, Tracking};

use crate::{SCENE, Scratch, appended, change, committed, made_in, opened, read, written};

fn reaching(folder: &Path, remote: &Path) -> Repository {
    made_in(folder);
    appended(
        &folder.join(".git/config"),
        &format!(
            "[remote \"origin\"]\n\turl = {}\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n",
            remote.display()
        ),
    );

    opened(folder)
}

fn bare(scratch: &Scratch) -> PathBuf {
    let remote = scratch.path("remote.git");

    gix::init_bare(&remote).expect("a bare repository");

    remote
}

fn tracking(repository: &Repository) -> Option<Tracking> {
    repository.looked().expect("a look").tracking
}

#[test]
fn what_is_pushed_from_one_is_pulled_into_another_by_a_fast_forward() {
    let scratch = Scratch::made();
    let remote = bare(&scratch);
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));

    let (one, two) = (
        reaching(&one_folder, &remote),
        reaching(&two_folder, &remote),
    );
    let progress = Progress::default();

    written(&one_folder, "scenes/a.toml", SCENE);
    committed(&one, &["scenes/a.toml"], "Begin");

    let pushed = one.push(&progress).expect("pushed");
    let pulled = two.pull(&progress).expect("pulled");

    assert_eq!(pushed, Pushed::Sent { commits: 1 });
    assert_eq!(pulled, Pulled::FastForwarded { commits: 1 });
    assert_eq!(read(&two_folder, "scenes/a.toml"), SCENE);
    assert_eq!(two.changes().expect("changes"), []);
    assert_eq!(one.push(&progress).expect("pushed"), Pushed::UpToDate);
    assert_eq!(two.pull(&progress).expect("pulled"), Pulled::UpToDate);

    written(
        &one_folder,
        "scenes/a.toml",
        &SCENE.replace("500.0", "800.0"),
    );
    written(&one_folder, "scripts/b.rhai", "fn ready() {}\n");
    committed(&one, &["scenes/a.toml"], "Brighten");
    committed(&one, &["scripts/b.rhai"], "Script");

    assert_eq!(
        tracking(&one),
        Some(Tracking {
            remote: "origin".to_owned(),
            ahead: 2,
            behind: 0,
        })
    );

    let pushed = one.push(&progress).expect("pushed");

    assert_eq!(pushed, Pushed::Sent { commits: 2 });
    assert_eq!(tracking(&one).map(|tracking| tracking.ahead), Some(0));
    assert_eq!(
        two.pull(&progress).expect("pulled"),
        Pulled::FastForwarded { commits: 2 }
    );
    assert!(read(&two_folder, "scenes/a.toml").contains("800.0"));
    assert_eq!(read(&two_folder, "scripts/b.rhai"), "fn ready() {}\n");
    assert_eq!(
        two.history(10)
            .expect("a history")
            .iter()
            .map(|commit| commit.summary.as_str())
            .collect::<Vec<_>>(),
        ["Script", "Brighten", "Begin"]
    );
}

#[test]
fn a_pull_that_cannot_fast_forward_is_refused_and_so_is_the_push() {
    let scratch = Scratch::made();
    let remote = bare(&scratch);
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));

    let (one, two) = (
        reaching(&one_folder, &remote),
        reaching(&two_folder, &remote),
    );
    let progress = Progress::default();

    written(&one_folder, "scene.toml", SCENE);
    committed(&one, &["scene.toml"], "Begin");
    one.push(&progress).expect("pushed");
    two.pull(&progress).expect("pulled");

    written(&one_folder, "scene.toml", &SCENE.replace("500.0", "800.0"));
    committed(&one, &["scene.toml"], "Brighten");
    one.push(&progress).expect("pushed");

    written(&two_folder, "script.rhai", "fn ready() {}\n");
    committed(&two, &["script.rhai"], "Script");

    assert!(matches!(
        two.pull(&progress),
        Err(Error::Diverged {
            ours: 1,
            theirs: 1,
            ..
        })
    ));
    assert_eq!(read(&two_folder, "scene.toml"), SCENE);
    assert!(matches!(
        two.push(&progress),
        Err(Error::BehindTheRemote { .. })
    ));
}

#[test]
fn a_pull_with_changes_not_committed_is_refused_and_leaves_them() {
    let scratch = Scratch::made();
    let remote = bare(&scratch);
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));

    let (one, two) = (
        reaching(&one_folder, &remote),
        reaching(&two_folder, &remote),
    );
    let progress = Progress::default();

    written(&one_folder, "scene.toml", SCENE);
    committed(&one, &["scene.toml"], "Begin");
    one.push(&progress).expect("pushed");
    two.pull(&progress).expect("pulled");
    written(&one_folder, "scene.toml", &SCENE.replace("500.0", "800.0"));
    committed(&one, &["scene.toml"], "Brighten");
    one.push(&progress).expect("pushed");

    written(&two_folder, "scene.toml", &SCENE.replace("500.0", "900.0"));

    assert!(matches!(
        two.pull(&progress),
        Err(Error::Uncommitted { count: 1 })
    ));
    assert_eq!(
        two.changes().expect("changes"),
        [change("scene.toml", Kind::Modified)]
    );
    assert!(read(&two_folder, "scene.toml").contains("900.0"));
}

#[test]
fn a_repository_without_a_remote_says_so() {
    let scratch = Scratch::made();
    let folder = scratch.path("alone");
    let repository = made_in(&folder);
    let progress = Progress::default();

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");

    assert!(matches!(repository.pull(&progress), Err(Error::NoRemote)));
    assert!(matches!(repository.push(&progress), Err(Error::NoRemote)));
    assert_eq!(tracking(&repository), None);
}

#[test]
fn a_remote_over_https_is_followed_from_what_is_here_but_not_reached_until_it_is_built() {
    let scratch = Scratch::made();
    let folder = scratch.path("far");
    let repository = made_in(&folder);

    appended(
        &folder.join(".git/config"),
        "[remote \"origin\"]\n\turl = https://example.org/game.git\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n",
    );
    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");

    let repository = opened(&folder);

    assert!(matches!(
        repository.push(&Progress::default()),
        Err(Error::UnreachableScheme { .. })
    ));
    assert!(matches!(
        repository.pull(&Progress::default()),
        Err(Error::UnreachableScheme { .. })
    ));
    assert_eq!(
        tracking(&repository).map(|tracked| (tracked.ahead, tracked.behind)),
        Some((0, 0))
    );
}
