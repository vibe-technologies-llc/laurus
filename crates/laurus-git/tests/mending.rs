use std::{fs, path::Path};

use laurus_git::{Error, Id, Progress, Repository, Tracks};

use crate::{SCENE, Scratch, appended, committed, made_in, opened, read, written};

fn files(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn git_object(folder: &Path, id: Id) -> (String, i64, String, usize) {
    let git = gix::open(folder).expect("a repository");
    let id = gix::ObjectId::from_hex(id.to_string().as_bytes()).expect("an id");

    let commit = git.find_commit(id).expect("a commit");
    let author = commit.author().expect("an author");

    (
        author.name.to_string(),
        author.time().expect("a time").seconds,
        commit.committer().expect("a committer").name.to_string(),
        commit.parent_ids().count(),
    )
}

fn begun(folder: &Path) -> (Repository, Id) {
    let repository = made_in(folder);

    written(folder, "scene.toml", SCENE);

    let id = repository
        .commit_files(&files(&["scene.toml"]), "Begin")
        .expect("a commit");

    (repository, id)
}

#[test]
fn the_last_commit_takes_the_changes_chosen_and_a_new_message_and_keeps_its_author_and_time() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let (repository, first) = begun(&folder);

    let (author, time, _, _) = git_object(&folder, first);

    appended(
        &folder.join(".git/config"),
        "[user]\n\tname = Grace Hopper\n",
    );
    written(&folder, "scene.toml", &SCENE.replace("500.0", "800.0"));
    written(&folder, "note.md", "note\n");
    written(&folder, "other.md", "not chosen\n");

    let repository = {
        drop(repository);
        opened(&folder)
    };
    let id = repository
        .mends(&files(&["scene.toml", "note.md"]), "Begin again")
        .expect("mended");

    let history = repository.history(10).expect("a history");
    let (mended_author, mended_time, committer, parents) = git_object(&folder, id);

    assert_eq!(history.len(), 1);
    assert_eq!(history[0].summary, "Begin again");
    assert_eq!((mended_author, mended_time), (author, time));
    assert_eq!(committer, "Grace Hopper");
    assert_eq!(parents, 0);
    assert_eq!(repository.changes().expect("changes").len(), 1);
    assert_eq!(read(&folder, "other.md"), "not chosen\n");
}

#[test]
fn a_message_alone_or_changes_alone_mend_the_last_commit() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let (repository, _) = begun(&folder);

    written(&folder, "lamp.rhai", "fn ready() {}\n");
    committed(
        &repository,
        &["lamp.rhai"],
        "Add the lamp\n\nWith its script",
    );

    repository.mends(&[], "Add a lamp").expect("renamed");

    assert_eq!(
        repository.history(10).expect("a history")[0].message,
        "Add a lamp"
    );

    written(&folder, "lamp.rhai", "fn ready() { lamp(); }\n");
    repository
        .mends(&files(&["lamp.rhai"]), "  ")
        .expect("taken in");

    let history = repository.history(10).expect("a history");

    assert_eq!(history.len(), 2);
    assert_eq!(history[0].message, "Add a lamp");
    assert_eq!(repository.changes().expect("changes"), []);
}

#[test]
fn a_large_file_is_mended_into_the_last_commit_by_its_pointer() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let (repository, _) = begun(&folder);

    repository
        .track(&[Tracks::Extension("glb".to_owned())])
        .expect("tracked");
    fs::write(folder.join("rock.glb"), vec![7_u8; 9000]).expect("a rock");

    repository
        .mends(&files(&["rock.glb", ".gitattributes"]), "")
        .expect("mended");

    assert!(folder.join(".git/lfs/objects").is_dir());
    assert_eq!(repository.changes().expect("changes"), []);
}

#[test]
fn a_commit_is_not_mended_when_there_is_none_nothing_changes_or_nothing_would_be_left() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    assert!(matches!(repository.mends(&[], "x"), Err(Error::NoCommits)));

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");

    assert!(matches!(
        repository.mends(&[], ""),
        Err(Error::NothingChanged)
    ));
    assert!(matches!(
        repository.mends(&[], "Begin"),
        Err(Error::NothingChanged)
    ));

    written(&folder, "note.md", "note\n");
    committed(&repository, &["note.md"], "Note");
    fs::remove_file(folder.join("note.md")).expect("removed");

    assert!(matches!(
        repository.mends(&files(&["note.md"]), ""),
        Err(Error::LeftEmpty)
    ));
    assert_eq!(repository.history(10).expect("a history").len(), 2);
}

#[test]
fn a_merge_commit_is_not_mended_nor_anything_while_a_merge_is_underway() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let (repository, _) = begun(&folder);
    let first = repository.head().expect("a head");
    let first = first.branch().expect("a branch").to_owned();

    repository.make_branch("other").expect("a branch");
    written(&folder, "a.md", "a\n");
    committed(&repository, &["a.md"], "A");
    repository.switch_to(&first).expect("switched");
    written(&folder, "b.md", "b\n");
    committed(&repository, &["b.md"], "B");
    repository.merge_branch("other").expect("merged");

    assert!(matches!(
        repository.mends(&[], "Other words"),
        Err(Error::MendsAMerge)
    ));

    repository.make_branch("third").expect("a branch");
    written(&folder, "scene.toml", &SCENE.replace("500.0", "1.0"));
    committed(&repository, &["scene.toml"], "One");
    repository.switch_to(&first).expect("switched");
    written(&folder, "scene.toml", &SCENE.replace("500.0", "2.0"));
    committed(&repository, &["scene.toml"], "Two");
    repository.merge_branch("third").expect("merged");

    assert!(matches!(
        repository.mends(&[], "Other words"),
        Err(Error::MergeUnderway)
    ));
}

#[test]
fn a_commit_the_remote_has_is_not_mended_and_one_made_since_is() {
    let scratch = Scratch::made();
    let remote = scratch.path("remote.git");
    let folder = scratch.path("project");

    gix::init_bare(&remote).expect("a bare repository");

    made_in(&folder);
    appended(
        &folder.join(".git/config"),
        &format!(
            "[remote \"origin\"]\n\turl = {}\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n",
            remote.display()
        ),
    );

    let repository = opened(&folder);

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");
    repository.push(&Progress::default()).expect("pushed");

    assert!(matches!(
        repository.mends(&[], "Other words"),
        Err(Error::OnTheRemote { .. })
    ));
    assert_eq!(
        repository.history(10).expect("a history")[0].summary,
        "Begin"
    );

    written(&folder, "note.md", "note\n");
    committed(&repository, &["note.md"], "Note");

    repository.mends(&[], "A note").expect("mended");

    assert_eq!(
        repository.history(10).expect("a history")[0].summary,
        "A note"
    );
}
