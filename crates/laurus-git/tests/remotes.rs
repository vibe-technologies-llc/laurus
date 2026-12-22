use std::{
    net::TcpListener,
    path::{Path, PathBuf},
};

use laurus_git::{Doing, Error, Kind, Merged, Progress, Pushed, Repository, Tracking};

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
    let pulled = two.pull(&progress).expect("pulled").merged;

    assert_eq!(pushed, Pushed::Sent { commits: 1 });
    assert_eq!(pulled, Merged::FastForwarded { commits: 1 });
    assert_eq!(read(&two_folder, "scenes/a.toml"), SCENE);
    assert_eq!(two.changes().expect("changes"), []);
    assert_eq!(one.push(&progress).expect("pushed"), Pushed::UpToDate);
    assert_eq!(
        two.pull(&progress).expect("pulled").merged,
        Merged::UpToDate
    );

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
        two.pull(&progress).expect("pulled").merged,
        Merged::FastForwarded { commits: 2 }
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
fn a_pull_that_cannot_fast_forward_merges_and_the_merge_is_then_pushed() {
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
        two.push(&progress),
        Err(Error::BehindTheRemote { .. })
    ));
    assert!(matches!(
        two.pull(&progress).expect("pulled").merged,
        Merged::Committed { .. }
    ));
    assert!(read(&two_folder, "scene.toml").contains("800.0"));
    assert_eq!(read(&two_folder, "script.rhai"), "fn ready() {}\n");
    assert_eq!(two.changes().expect("changes"), []);
    assert_eq!(
        two.history(1).expect("a history")[0].summary,
        format!(
            "Merge branch '{}' of origin",
            two.head().expect("a head").branch().expect("a branch")
        )
    );
    assert_eq!(
        two.push(&progress).expect("pushed"),
        Pushed::Sent { commits: 2 }
    );
    assert_eq!(
        one.pull(&progress).expect("pulled").merged,
        Merged::FastForwarded { commits: 2 }
    );
    assert_eq!(read(&one_folder, "script.rhai"), "fn ready() {}\n");
}

#[test]
fn a_pull_whose_merge_conflicts_leaves_the_merge_underway() {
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

    written(&two_folder, "scene.toml", &SCENE.replace("500.0", "300.0"));
    committed(&two, &["scene.toml"], "Dim");

    assert_eq!(
        two.pull(&progress).expect("pulled").merged,
        Merged::Conflicted {
            files: vec!["scene.toml".to_owned()],
        }
    );
    assert!(matches!(two.pull(&progress), Err(Error::MergeUnderway)));
    assert!(
        two.looked()
            .expect("a look")
            .merging
            .is_some_and(|merging| merging.conflicts == ["scene.toml"])
    );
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

fn nothing_listens() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("a port")
        .local_addr()
        .expect("its address")
        .port()
}

fn far(scratch: &Scratch, url: &str) -> Repository {
    let folder = scratch.path("far");
    let repository = made_in(&folder);

    appended(
        &folder.join(".git/config"),
        &format!(
            "[remote \"origin\"]\n\turl = {url}\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n"
        ),
    );
    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");

    opened(&folder)
}

fn fails_greeting(result: Result<impl std::fmt::Debug, Error>) -> bool {
    matches!(
        result,
        Err(Error::Git {
            doing: Doing::ShakingHands,
            ..
        })
    )
}

#[test]
fn a_remote_over_https_that_does_not_answer_fails_at_the_greeting_and_is_followed_from_what_is_here()
 {
    let scratch = Scratch::made();

    let repository = far(
        &scratch,
        &format!("https://127.0.0.1:{}/game.git", nothing_listens()),
    );

    assert!(fails_greeting(repository.push(&Progress::default())));
    assert!(fails_greeting(repository.pull(&Progress::default())));
    assert_eq!(
        tracking(&repository).map(|tracked| (tracked.ahead, tracked.behind)),
        Some((0, 0))
    );
}

#[test]
fn a_remote_over_a_scheme_not_built_is_refused_before_it_is_reached() {
    let scratch = Scratch::made();

    let repository = far(&scratch, "ext::ssh -i key example.org %S game.git");

    assert!(matches!(
        repository.push(&Progress::default()),
        Err(Error::UnreachableScheme { .. })
    ));
    assert!(matches!(
        repository.pull(&Progress::default()),
        Err(Error::UnreachableScheme { .. })
    ));
}
