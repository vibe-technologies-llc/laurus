use std::{fs, path::Path};

use laurus_git::{Aside, Error, Id, Kind, Repository, TakenBack, Tracks};

use crate::{
    SCENE, Scratch, change, committed, git, git_is_installed, made_in, opened, read, written,
};

fn files(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn brighter() -> String {
    SCENE.replace("500.0", "1800.0")
}

fn put(repository: &Repository, names: &[&str], message: &str) -> Id {
    repository
        .puts_aside(&files(names), message)
        .expect("put aside")
}

fn kept(repository: &Repository) -> Vec<Aside> {
    repository.aside().expect("what is aside")
}

fn begun(folder: &Path) -> (Repository, String) {
    let repository = made_in(folder);

    written(folder, "scene.toml", SCENE);
    written(folder, "old.rhai", "fn old() {}\n");
    committed(&repository, &["scene.toml", "old.rhai"], "Begin");

    let branch = repository
        .head()
        .expect("a head")
        .branch()
        .expect("a branch")
        .to_owned();

    (repository, branch)
}

#[test]
fn what_is_put_aside_leaves_the_files_as_committed_and_comes_back_whole() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let (repository, branch) = begun(&folder);

    written(&folder, "scene.toml", &brighter());
    fs::remove_file(folder.join("old.rhai")).expect("removed");
    written(&folder, "new/note.md", "new\n");

    let changed = repository.changes().expect("changes");

    put(
        &repository,
        &["scene.toml", "old.rhai", "new/note.md"],
        "  half a lamp\n",
    );

    assert_eq!(read(&folder, "scene.toml"), SCENE);
    assert_eq!(read(&folder, "old.rhai"), "fn old() {}\n");
    assert!(!folder.join("new").exists());
    assert_eq!(repository.changes().expect("changes"), []);

    let aside = kept(&repository);

    assert_eq!(aside.len(), 1);
    assert_eq!(aside[0].message, "half a lamp");
    assert_eq!(aside[0].branch.as_deref(), Some(branch.as_str()));
    assert!(aside[0].seconds > 0);

    let taken = repository.takes_back(aside[0].id).expect("taken back");

    assert_eq!(taken, TakenBack::Whole);
    assert_eq!(read(&folder, "scene.toml"), brighter());
    assert!(!folder.join("old.rhai").exists());
    assert_eq!(read(&folder, "new/note.md"), "new\n");
    assert_eq!(repository.changes().expect("changes"), changed);
    assert_eq!(kept(&repository), []);
    assert!(!folder.join(".git/refs/stash").exists());
}

#[test]
fn only_what_is_chosen_is_put_aside_and_the_rest_stays() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let (repository, _) = begun(&folder);

    written(&folder, "scene.toml", &brighter());
    written(&folder, "old.rhai", "fn mine() {}\n");

    put(&repository, &["scene.toml"], "");

    assert_eq!(read(&folder, "scene.toml"), SCENE);
    assert_eq!(read(&folder, "old.rhai"), "fn mine() {}\n");
    assert!(kept(&repository)[0].message.ends_with(" Begin"));
}

#[test]
fn what_was_put_aside_is_listed_newest_first_and_one_can_be_thrown_away_from_among_others() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let (repository, _) = begun(&folder);

    for message in ["one", "two", "three"] {
        written(
            &folder,
            "scene.toml",
            &SCENE.replace("500.0", &message.repeat(2)),
        );
        put(&repository, &["scene.toml"], message);
    }

    let said = |repository: &Repository| {
        kept(repository)
            .into_iter()
            .map(|aside| aside.message)
            .collect::<Vec<_>>()
    };

    assert_eq!(said(&repository), ["three", "two", "one"]);

    let middle = kept(&repository)[1].id;

    repository.forgets_aside(middle).expect("forgotten");

    assert_eq!(said(&repository), ["three", "one"]);
    assert!(matches!(
        repository.forgets_aside(middle),
        Err(Error::NotPutAside { .. })
    ));

    let newest = kept(&repository)[0].id;

    repository.forgets_aside(newest).expect("forgotten");

    assert_eq!(said(&repository), ["one"]);
    assert_eq!(
        repository
            .takes_back(kept(&repository)[0].id)
            .expect("back"),
        TakenBack::Whole
    );
    assert!(read(&folder, "scene.toml").contains("one"));
}

#[cfg(unix)]
#[test]
fn the_log_of_what_is_put_aside_is_read_by_those_who_read_it_before_one_is_forgotten() {
    use std::{fs::Permissions, os::unix::fs::PermissionsExt};

    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let log = folder.join(".git/logs/refs/stash");

    let (repository, _) = begun(&folder);

    for said in ["one", "two"] {
        written(&folder, "old.rhai", &format!("fn {said}() {{}}\n"));
        put(&repository, &["old.rhai"], said);
    }

    fs::set_permissions(&log, Permissions::from_mode(0o600)).expect("a mode");
    repository
        .forgets_aside(kept(&repository)[0].id)
        .expect("forgotten");

    let mode = fs::metadata(&log).expect("a log").permissions().mode();

    assert_eq!(mode & 0o7777, 0o600);
    assert_eq!(kept(&repository).len(), 1);
}

#[test]
fn a_large_file_is_put_aside_by_its_pointer_and_taken_back_whole() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);
    let [rock, other, loose] = [7_u8, 9, 11].map(|byte| vec![byte; 9000]);

    repository
        .track(&[Tracks::Extension("glb".to_owned())])
        .expect("tracked");
    fs::write(folder.join("rock.glb"), &rock).expect("a rock");
    committed(&repository, &["rock.glb", ".gitattributes"], "Begin");

    fs::write(folder.join("rock.glb"), &other).expect("another");
    fs::write(folder.join("loose.glb"), &loose).expect("a loose one");

    let id = put(&repository, &["rock.glb", "loose.glb"], "rocks");

    assert_eq!(fs::read(folder.join("rock.glb")).expect("a rock"), rock);
    assert!(!folder.join("loose.glb").exists());

    repository.takes_back(id).expect("back");

    assert_eq!(fs::read(folder.join("rock.glb")).expect("a rock"), other);
    assert_eq!(fs::read(folder.join("loose.glb")).expect("a rock"), loose);
}

#[cfg(unix)]
#[test]
fn links_and_whether_a_file_runs_are_put_aside_and_taken_back() {
    use std::os::unix::fs::{PermissionsExt, symlink};

    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let (repository, _) = begun(&folder);

    fs::set_permissions(folder.join("old.rhai"), fs::Permissions::from_mode(0o755)).expect("set");
    symlink("old.rhai", folder.join("link")).expect("a link");

    let id = put(&repository, &["old.rhai", "link"], "modes");

    assert!(folder.join("link").symlink_metadata().is_err());

    repository.takes_back(id).expect("back");

    let mode = fs::metadata(folder.join("old.rhai"))
        .expect("there")
        .permissions()
        .mode();

    assert_ne!(mode & 0o111, 0);
    assert_eq!(
        fs::read_link(folder.join("link")).expect("a link"),
        std::path::PathBuf::from("old.rhai")
    );
}

#[test]
fn what_would_be_written_over_keeps_it_put_aside() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let (repository, _) = begun(&folder);

    written(&folder, "scene.toml", &brighter());
    written(&folder, "note.md", "put aside\n");

    let id = put(&repository, &["scene.toml", "note.md"], "");

    written(&folder, "scene.toml", &SCENE.replace("500.0", "900.0"));

    assert!(matches!(
        repository.takes_back(id),
        Err(Error::Uncommitted { count: 1 })
    ));
    assert!(read(&folder, "scene.toml").contains("900.0"));

    written(&folder, "scene.toml", SCENE);
    written(&folder, "note.md", "mine\n");

    assert!(matches!(
        repository.takes_back(id),
        Err(Error::WouldWriteOver { file }) if file == "note.md"
    ));
    assert_eq!(read(&folder, "note.md"), "mine\n");
    assert_eq!(read(&folder, "scene.toml"), SCENE);
    assert_eq!(kept(&repository).len(), 1);
}

#[test]
fn an_ignored_file_in_the_way_of_what_was_put_aside_is_not_written_over() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let (repository, _) = begun(&folder);

    written(&folder, "note.md", "put aside\n");

    let id = put(&repository, &["note.md"], "");

    written(&folder, ".gitignore", "note.md\n");
    committed(&repository, &[".gitignore"], "Ignore");
    written(&folder, "note.md", "mine\n");

    assert!(matches!(
        repository.takes_back(id),
        Err(Error::WouldWriteOver { .. })
    ));
    assert_eq!(read(&folder, "note.md"), "mine\n");
}

#[test]
fn where_the_branch_has_moved_on_what_was_put_aside_is_merged_into_it() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let (repository, _) = begun(&folder);

    written(&folder, "scene.toml", &brighter());

    let id = put(&repository, &["scene.toml"], "brighter");

    written(
        &folder,
        "scene.toml",
        &SCENE.replace("version = 1", "version = 2"),
    );
    written(&folder, "other.rhai", "fn other() {}\n");
    committed(&repository, &["scene.toml", "other.rhai"], "Move on");

    assert_eq!(repository.takes_back(id).expect("back"), TakenBack::Whole);

    let scene = read(&folder, "scene.toml");

    assert!(
        scene.contains("version = 2") && scene.contains("800.0"),
        "{scene}"
    );
    assert_eq!(
        repository.changes().expect("changes"),
        [change("scene.toml", Kind::Modified)]
    );
}

#[test]
fn a_conflict_with_what_the_branch_did_since_writes_nothing_and_keeps_it_put_aside() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let (repository, _) = begun(&folder);

    written(&folder, "scene.toml", &brighter());
    written(&folder, "note.md", "new\n");

    let id = put(&repository, &["scene.toml", "note.md"], "brighter");
    let dimmer = SCENE.replace("500.0", "100.0");

    written(&folder, "scene.toml", &dimmer);
    committed(&repository, &["scene.toml"], "Dim");

    assert_eq!(
        repository.takes_back(id).expect("answered"),
        TakenBack::Conflicted {
            files: files(&["scene.toml"])
        }
    );
    assert_eq!(read(&folder, "scene.toml"), dimmer);
    assert!(!folder.join("note.md").exists());
    assert_eq!(kept(&repository).len(), 1);
}

#[test]
fn a_write_that_fails_while_taking_back_keeps_it_put_aside() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let (repository, _) = begun(&folder);

    written(&folder, "scene.toml", &brighter());

    let id = put(&repository, &["scene.toml"], "");

    fs::create_dir(folder.join("scene.toml.laurus-git")).expect("in the way");

    assert!(matches!(
        repository.takes_back(id),
        Err(Error::Write { .. })
    ));
    assert_eq!(read(&folder, "scene.toml"), SCENE);
    assert_eq!(kept(&repository).len(), 1);

    fs::remove_dir(folder.join("scene.toml.laurus-git")).expect("removed");

    assert_eq!(repository.takes_back(id).expect("back"), TakenBack::Whole);
    assert_eq!(read(&folder, "scene.toml"), brighter());
}

#[test]
fn a_write_that_fails_while_putting_aside_has_put_it_aside_already() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let (repository, _) = begun(&folder);

    written(&folder, "scene.toml", &brighter());
    fs::create_dir(folder.join("scene.toml.laurus-git")).expect("in the way");

    assert!(matches!(
        repository.puts_aside(&files(&["scene.toml"]), ""),
        Err(Error::Write { .. })
    ));
    assert_eq!(read(&folder, "scene.toml"), brighter());
    assert_eq!(kept(&repository).len(), 1);
}

#[test]
fn there_is_nothing_to_put_aside_without_a_commit_a_change_or_a_name_to_take() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    written(&folder, "scene.toml", SCENE);

    assert!(matches!(
        repository.puts_aside(&files(&["scene.toml"]), ""),
        Err(Error::NoCommits)
    ));

    committed(&repository, &["scene.toml"], "Begin");

    assert!(matches!(
        repository.puts_aside(&files(&["scene.toml"]), ""),
        Err(Error::NothingChanged)
    ));
    assert!(matches!(
        repository.puts_aside(&[], ""),
        Err(Error::NothingChosen)
    ));
    assert!(matches!(
        repository.takes_back(Id::named(&"1".repeat(40)).expect("an id")),
        Err(Error::NotPutAside { .. })
    ));
    assert_eq!(kept(&repository), []);
}

#[test]
fn nothing_is_put_aside_or_taken_back_while_a_merge_is_underway() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let (repository, branch) = begun(&folder);

    written(&folder, "old.rhai", "fn kept() {}\n");

    let id = put(&repository, &["old.rhai"], "");

    repository.make_branch("other").expect("a branch");
    written(&folder, "scene.toml", &brighter());
    committed(&repository, &["scene.toml"], "Brighten");
    repository.switch_to(&branch).expect("switched");
    written(&folder, "scene.toml", &SCENE.replace("500.0", "100.0"));
    committed(&repository, &["scene.toml"], "Dim");
    repository.merge_branch("other").expect("merged");

    assert!(matches!(
        repository.puts_aside(&files(&["scene.toml"]), ""),
        Err(Error::MergeUnderway)
    ));
    assert!(matches!(
        repository.takes_back(id),
        Err(Error::MergeUnderway)
    ));
    assert!(matches!(
        repository.throws_away(&files(&["scene.toml"])),
        Err(Error::MergeUnderway)
    ));
}

#[test]
fn git_itself_reads_and_takes_back_what_was_put_aside_here() {
    if !git_is_installed() {
        return;
    }

    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let (repository, branch) = begun(&folder);

    written(&folder, "scene.toml", &brighter());
    written(&folder, "note.md", "new\n");
    put(&repository, &["scene.toml", "note.md"], "for git");

    assert_eq!(
        git(&folder, &["stash", "list"]),
        format!("stash@{{0}}: On {branch}: for git\n")
    );
    assert_eq!(git(&folder, &["status", "--porcelain"]), "");

    git(&folder, &["stash", "pop"]);

    assert_eq!(read(&folder, "scene.toml"), brighter());
    assert_eq!(read(&folder, "note.md"), "new\n");
    assert_eq!(kept(&opened(&folder)), []);
}

#[test]
fn what_git_itself_put_aside_is_read_and_taken_back_here() {
    if !git_is_installed() {
        return;
    }

    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let (_, branch) = begun(&folder);

    written(&folder, "scene.toml", &brighter());
    written(&folder, "note.md", "new\n");
    git(&folder, &["stash", "push", "-u", "-m", "from git"]);
    written(&folder, "old.rhai", "fn mine() {}\n");
    git(&folder, &["stash", "push"]);

    let repository = opened(&folder);
    let aside = kept(&repository);

    assert_eq!(aside.len(), 2);
    assert!(aside[0].message.ends_with(" Begin"));
    assert_eq!(aside[1].message, "from git");
    assert_eq!(aside[1].branch.as_deref(), Some(branch.as_str()));

    assert_eq!(
        repository.takes_back(aside[1].id).expect("back"),
        TakenBack::Whole
    );
    assert_eq!(read(&folder, "scene.toml"), brighter());
    assert_eq!(read(&folder, "note.md"), "new\n");
    assert_eq!(git(&folder, &["stash", "list"]).lines().count(), 1);
}
