use std::{fs, path::Path};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use laurus_git::{Error, Lock, Progress, Pushed, Repository, Surroundings};
use parking_lot::Mutex;

use crate::{
    SCENE, Scratch, appended, committed,
    large::{ROCK, TREE, begun_with, first_branch, heap},
    made_in, opened,
    served::{Conduct, Served, Shelf, bare_in, reaching},
    weighty, written,
};

const ADA: &str = "ada";
const GRACE: &str = "grace";

fn keeping_locks(scratch: &Scratch) -> Served {
    let shelf = Shelf {
        locks: Some(Mutex::default()),
        ..Shelf::in_folder(scratch.path("shelf"))
    };

    Served::with(&bare_in(scratch), shelf)
}

fn coming_as(who: &str, folder: &Path, served: &Served) -> Repository {
    drop(reaching(folder, &served.url_of("game.git")));
    appended(
        &folder.join(".git/config"),
        &format!(
            "[http]\n\textraHeader = Authorization: Basic {}\n",
            STANDARD.encode(format!("{who}:secret"))
        ),
    );

    opened(folder)
}

fn held(repository: &Repository) -> Vec<(String, String, bool)> {
    repository
        .locks(&Progress::default())
        .expect("an answer")
        .expect("a host that keeps locks")
        .into_iter()
        .map(|lock| (lock.file, lock.owner.to_string(), lock.is_ours))
        .collect()
}

fn is_locked_by_ada<T: std::fmt::Debug>(done: Result<T, Error>) -> bool {
    matches!(
        done,
        Err(Error::LockedAlready { file, owner })
            if file == ROCK && owner.name() == Some(ADA)
    )
}

#[test]
fn a_file_one_locks_is_told_as_theirs_to_the_other_and_what_changes_it_is_not_pushed() {
    let scratch = Scratch::made();
    let served = keeping_locks(&scratch);
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));

    let one = coming_as(ADA, &one_folder, &served);
    let two = coming_as(GRACE, &two_folder, &served);
    let progress = Progress::default();

    begun_with(&one, &one_folder, ROCK, &heap(1, 3000));
    one.push(&progress).expect("pushed");
    two.pull(&progress).expect("pulled");

    let lock = one.lock(ROCK, &progress).expect("locked");

    assert_eq!(
        (lock.file.as_str(), lock.owner.name(), lock.is_ours),
        (ROCK, Some(ADA), true)
    );
    assert_eq!(held(&one), [(ROCK.to_owned(), ADA.to_owned(), true)]);
    assert_eq!(held(&two), [(ROCK.to_owned(), ADA.to_owned(), false)]);
    assert!(is_locked_by_ada(two.lock(ROCK, &progress)));

    weighty(&two_folder, ROCK, &heap(2, 3000));
    committed(&two, &[ROCK], "Chip");

    assert!(is_locked_by_ada(two.push(&progress)));
    assert!(!served.shelf.holds(&heap(2, 3000)));

    one.unlock(&lock, false, &progress).expect("unlocked");

    assert_eq!(held(&two), []);
    assert_eq!(
        two.push(&progress).expect("pushed"),
        Pushed::Sent { commits: 1 }
    );
}

#[test]
fn a_lock_of_another_is_taken_away_only_where_that_is_said() {
    let scratch = Scratch::made();
    let served = keeping_locks(&scratch);
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));

    let one = coming_as(ADA, &one_folder, &served);
    let two = coming_as(GRACE, &two_folder, &served);
    let progress = Progress::default();

    begun_with(&one, &one_folder, ROCK, &heap(1, 3000));
    one.push(&progress).expect("pushed");
    two.pull(&progress).expect("pulled");
    one.lock(ROCK, &progress).expect("locked");

    let theirs: Vec<Lock> = two.locks(&progress).expect("an answer").expect("locks");

    served.shelf.heard.lock().clear();

    assert!(is_locked_by_ada(two.unlock(&theirs[0], false, &progress)));
    assert_eq!(served.shelf.heard.lock().len(), 0);
    assert_eq!(held(&one).len(), 1);

    two.unlock(&theirs[0], true, &progress).expect("taken away");

    assert_eq!(held(&one), []);
}

#[test]
fn one_who_may_only_read_is_told_of_every_lock_over_as_many_pages_as_there_are() {
    let scratch = Scratch::made();
    let served = keeping_locks(&scratch);
    let folder = scratch.path("one");

    let one = coming_as(ADA, &folder, &served);
    let progress = Progress::default();
    let files: Vec<String> = (0..5).map(|file| format!("models/{file}.glb")).collect();

    begun_with(&one, &folder, ROCK, &heap(1, 3000));

    for file in &files {
        one.lock(file, &progress).expect("locked");
    }

    let told = |is_ours: bool| -> Vec<(String, String, bool)> {
        files
            .iter()
            .map(|file| (file.clone(), ADA.to_owned(), is_ours))
            .collect()
    };

    assert_eq!(held(&one), told(true));

    served.shelf.conducts(Conduct::LetsNobodyVerify);

    assert_eq!(held(&one), told(false));
}

#[test]
fn a_host_or_a_folder_that_keeps_no_locks_is_worked_with_as_before() {
    let scratch = Scratch::made();
    let served = Served::with(&bare_in(&scratch), Shelf::in_folder(scratch.path("shelf")));
    let progress = Progress::default();

    let remotes = [
        ("over-http", served.url_of("game.git")),
        (
            "in-a-folder",
            scratch.path("served/game.git").display().to_string(),
        ),
    ];

    for (name, url) in remotes {
        let folder = scratch.path(name);
        let one = reaching(&folder, &url);

        begun_with(&one, &folder, ROCK, &heap(1, 3000));
        one.make_branch(name).expect("a branch");

        assert_eq!(one.locks(&progress).expect("an answer"), None, "{name}");
        assert!(
            matches!(
                one.lock(ROCK, &progress),
                Err(Error::NoLocks { .. } | Error::NoLocksInAFolder)
            ),
            "{name}"
        );

        one.push(&progress).expect("pushed");
    }

    let alone = made_in(&scratch.path("alone"));

    written(&scratch.path("alone"), "scene.toml", SCENE);
    committed(&alone, &["scene.toml"], "Begin");

    assert!(matches!(alone.locks(&progress), Err(Error::NoRemote)));
}

#[test]
fn what_is_not_large_is_pushed_without_asking_for_locks() {
    let scratch = Scratch::made();
    let served = keeping_locks(&scratch);
    let folder = scratch.path("one");

    let one = coming_as(ADA, &folder, &served);

    written(&folder, "scene.toml", SCENE);
    committed(&one, &["scene.toml"], "Begin");
    one.push(&Progress::default()).expect("pushed");

    assert_eq!(served.shelf.heard.lock().len(), 0);
    assert!(
        one.lock(&format!("../{TREE}"), &Progress::default())
            .is_err()
    );
    assert_eq!(served.shelf.heard.lock().len(), 0);
}

const ATTRIBUTES: &str = ".gitattributes";

fn is_written(folder: &Path, file: &str) -> bool {
    !fs::metadata(folder.join(file))
        .expect("a file")
        .permissions()
        .readonly()
}

fn begun_lockable(repository: &Repository, folder: &Path) {
    begun_with(repository, folder, ROCK, &heap(1, 3000));
    appended(&folder.join(ATTRIBUTES), "*.glb lockable\n");
    committed(repository, &[ATTRIBUTES], "Lock models");
}

#[test]
fn a_lockable_file_is_read_only_until_it_is_locked_after_all_that_writes_it() {
    let scratch = Scratch::made();
    let served = keeping_locks(&scratch);
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));

    let one = coming_as(ADA, &one_folder, &served);
    let two = coming_as(GRACE, &two_folder, &served);
    let progress = Progress::default();

    begun_lockable(&one, &one_folder);

    assert!(is_written(&one_folder, ROCK));

    weighty(&one_folder, ROCK, &heap(2, 3000));
    committed(&one, &[ROCK], "Chip");

    assert!(!is_written(&one_folder, ROCK));
    assert!(is_written(&one_folder, ATTRIBUTES));
    assert_eq!(one.changes().expect("changes"), []);
    assert_eq!(one.wants_a_lock(ROCK).ok(), Some(true));
    assert_eq!(one.wants_a_lock(ATTRIBUTES).ok(), Some(false));

    one.push(&progress).expect("pushed");
    two.pull(&progress).expect("pulled");

    assert!(!is_written(&two_folder, ROCK));

    let lock = one.lock(ROCK, &progress).expect("locked");

    assert!(is_written(&one_folder, ROCK));
    assert!(!is_written(&two_folder, ROCK));
    assert_eq!(one.wants_a_lock(ROCK).ok(), Some(false));

    weighty(&one_folder, ROCK, &heap(3, 3000));
    committed(&one, &[ROCK], "Chip again");

    assert!(is_written(&one_folder, ROCK));

    let branch = first_branch(&one);

    one.make_branch("aside").expect("a branch");
    weighty(&one_folder, "models/other.glb", &heap(4, 3000));
    committed(&one, &["models/other.glb"], "Another");

    assert!(!is_written(&one_folder, "models/other.glb"));

    one.switch_to(&branch).expect("switched");
    one.merge_branch("aside").expect("merged");

    assert!(!is_written(&one_folder, "models/other.glb"));
    assert!(is_written(&one_folder, ROCK));

    one.unlock(&lock, false, &progress).expect("unlocked");

    assert!(!is_written(&one_folder, ROCK));
    assert_eq!(one.changes().expect("changes"), []);
}

#[test]
fn a_lock_taken_elsewhere_by_the_same_person_is_heard_of_and_lets_the_file_be_written() {
    let scratch = Scratch::made();
    let served = keeping_locks(&scratch);
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));

    let one = coming_as(ADA, &one_folder, &served);
    let elsewhere = coming_as(ADA, &two_folder, &served);
    let progress = Progress::default();

    begun_lockable(&one, &one_folder);
    one.push(&progress).expect("pushed");
    elsewhere.pull(&progress).expect("pulled");

    let lock = one.lock(ROCK, &progress).expect("locked");

    assert!(!is_written(&two_folder, ROCK));

    held(&elsewhere);

    assert!(is_written(&two_folder, ROCK));

    one.unlock(&lock, false, &progress).expect("unlocked");
    held(&elsewhere);

    assert!(!is_written(&two_folder, ROCK));
}

#[test]
fn lockable_files_stay_writable_where_the_person_has_said_so_and_read_only_on_a_host_with_no_locks()
{
    let scratch = Scratch::made();
    let (kept, said) = (scratch.path("kept"), scratch.path("said"));

    let alone = made_in(&kept);

    begun_lockable(&alone, &kept);
    weighty(&kept, ROCK, &heap(2, 3000));
    committed(&alone, &[ROCK], "Chip");

    assert!(!is_written(&kept, ROCK));

    drop(made_in(&said));
    appended(
        &said.join(".git/config"),
        "[lfs]\n\tsetlockablereadonly = false\n",
    );

    let one = opened(&said);

    begun_lockable(&one, &said);
    weighty(&said, ROCK, &heap(2, 3000));
    committed(&one, &[ROCK], "Chip");

    assert!(is_written(&said, ROCK));
    assert_eq!(one.wants_a_lock(ROCK).ok(), Some(false));
}

#[test]
fn lockable_files_a_plain_git_left_writable_are_read_only_once_all_are_minded_and_nothing_else_is()
{
    let scratch = Scratch::made();
    let folder = scratch.path("kept");

    begun_lockable(&made_in(&folder), &folder);

    let looked_at = opened(&folder);
    let was_written = is_written(&folder, ROCK);

    looked_at.minds_every_lock();

    assert!(was_written);
    assert!(!is_written(&folder, ROCK));
    assert!(is_written(&folder, ATTRIBUTES));
    assert_eq!(looked_at.changes().expect("changes"), []);
    assert_eq!(looked_at.wants_a_lock(ROCK).ok(), Some(true));
}

#[test]
fn either_the_environment_or_the_configuration_leaves_lockable_files_writable_and_neither_undoes_the_other()
 {
    let scratch = Scratch::made();

    let is_left_written = |named: &str, said: Option<&str>, configured: Option<bool>| {
        let folder = scratch.path(named);

        begun_lockable(&made_in(&folder), &folder);

        if let Some(configured) = configured {
            appended(
                &folder.join(".git/config"),
                &format!("[lfs]\n\tsetlockablereadonly = {configured}\n"),
            );
        }

        let repository = Repository::open_in(&folder, Surroundings::said_by(said))
            .expect("a repository")
            .expect("one is there");

        repository.minds_every_lock();

        let is_written = is_written(&folder, ROCK);

        assert_eq!(repository.wants_a_lock(ROCK).ok(), Some(!is_written));

        is_written
    };

    assert!(!is_left_written("unsaid", None, None));
    assert!(is_left_written("no", Some("0"), None));
    assert!(is_left_written("no-over-yes", Some("no"), Some(true)));
    assert!(is_left_written("yes-under-no", Some("1"), Some(false)));
    assert!(!is_left_written("yes", Some("true"), Some(true)));
}
