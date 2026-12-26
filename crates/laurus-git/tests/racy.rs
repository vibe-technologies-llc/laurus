use std::{
    fs::File,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use laurus_git::{Error, Kind, Progress, Repository};

use crate::{
    Scratch, appended, change, committed, git, git_is_installed, made_in, opened, read, written,
};

fn the_second_of_the_record() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_700_000_000)
}

fn dated_to_the_second_of_the_record(path: &Path) {
    File::options()
        .write(true)
        .open(path)
        .and_then(|file| file.set_modified(the_second_of_the_record()))
        .expect("a time set");
}

fn written_in_that_second(folder: &Path, file: &str, text: &str) {
    written(folder, file, text);
    dated_to_the_second_of_the_record(&folder.join(file));
}

fn recorded_in_that_second(folder: &Path) {
    dated_to_the_second_of_the_record(&folder.join(".git/index"));
}

fn going_by_the_time_of_writing_alone(folder: &Path) -> Repository {
    appended(
        &folder.join(".git/config"),
        "[core]\n\ttrustctime = false\n",
    );

    opened(folder)
}

fn begun(folder: &Path) -> Repository {
    made_in(folder);

    let repository = going_by_the_time_of_writing_alone(folder);

    written_in_that_second(folder, "kept.rhai", "old\n");
    written(folder, "other.rhai", "1\n");
    committed(&repository, &["kept.rhai", "other.rhai"], "Begin");
    recorded_in_that_second(folder);

    repository
}

fn edited_as_it_was_recorded(folder: &Path) {
    written_in_that_second(folder, "kept.rhai", "new\n");
}

fn another_is_committed(folder: &Path, repository: &Repository) {
    written(folder, "other.rhai", "22\n");
    committed(repository, &["other.rhai"], "Other");
}

fn still_told(repository: &Repository) -> bool {
    repository
        .changes()
        .expect("changes")
        .contains(&change("kept.rhai", Kind::Modified))
}

fn files(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn an_edit_made_in_the_second_a_file_was_recorded_is_still_told_after_another_commit() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    let repository = begun(&folder);

    edited_as_it_was_recorded(&folder);
    another_is_committed(&folder, &repository);

    assert_eq!(
        repository.changes().expect("changes"),
        [change("kept.rhai", Kind::Modified)]
    );

    if git_is_installed() {
        assert_eq!(
            git(&folder, &["--no-optional-locks", "status", "--porcelain"]),
            " M kept.rhai\n"
        );
    }
}

#[test]
fn an_edit_that_empties_a_file_in_the_second_it_was_recorded_is_still_told() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    let repository = begun(&folder);

    written_in_that_second(&folder, "kept.rhai", "");
    another_is_committed(&folder, &repository);

    assert!(still_told(&repository));
}

#[test]
fn a_file_left_as_it_was_recorded_keeps_what_tells_it_apart_without_reading_it() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    let repository = begun(&folder);

    another_is_committed(&folder, &repository);

    assert_eq!(repository.changes().expect("changes"), []);

    if git_is_installed() {
        let kept = git(&folder, &["ls-files", "--debug", "kept.rhai"]);

        assert!(kept.contains("size: 4\t"), "{kept}");
    }
}

#[test]
fn a_switch_does_not_write_over_an_edit_made_in_the_second_its_file_was_recorded() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    made_in(&folder);

    let repository = going_by_the_time_of_writing_alone(&folder);

    written(&folder, "kept.rhai", "base\n");
    written(&folder, "other.rhai", "1\n");
    committed(&repository, &["kept.rhai", "other.rhai"], "Begin");

    let branch = repository
        .head()
        .expect("a head")
        .branch()
        .expect("a branch")
        .to_owned();

    repository.make_branch("side").expect("a branch");
    repository.switch_to("side").expect("switched");
    written(&folder, "kept.rhai", "of the side\n");
    committed(&repository, &["kept.rhai"], "Aside");
    repository.switch_to(&branch).expect("switched back");

    written_in_that_second(&folder, "kept.rhai", "old\n");
    committed(&repository, &["kept.rhai"], "Old");
    recorded_in_that_second(&folder);
    edited_as_it_was_recorded(&folder);
    another_is_committed(&folder, &repository);

    let refused = repository.switch_to("side");

    assert!(
        matches!(refused, Err(Error::Uncommitted { count: 1 })),
        "{refused:?}"
    );
    assert_eq!(read(&folder, "kept.rhai"), "new\n");
}

#[test]
fn a_pull_does_not_write_over_an_edit_made_in_the_second_its_file_was_recorded() {
    let scratch = Scratch::made();
    let remote = scratch.path("remote.git");
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));
    let progress = Progress::default();

    gix::init_bare(&remote).expect("a bare repository");

    let [one, two] = [&one_folder, &two_folder].map(|folder| {
        made_in(folder);
        appended(
            &folder.join(".git/config"),
            &format!(
                "[remote \"origin\"]\n\turl = {}\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n",
                remote.display()
            ),
        );

        going_by_the_time_of_writing_alone(folder)
    });

    written(&one_folder, "other.rhai", "1\n");
    written(&one_folder, "kept.rhai", "base\n");
    committed(&one, &["kept.rhai", "other.rhai"], "Begin");
    one.push(&progress).expect("pushed");
    two.pull(&progress).expect("pulled");

    written_in_that_second(&two_folder, "kept.rhai", "old\n");
    committed(&two, &["kept.rhai"], "Old");
    two.push(&progress).expect("pushed");
    one.pull(&progress).expect("pulled");
    written(&one_folder, "kept.rhai", "of the other\n");
    committed(&one, &["kept.rhai"], "Theirs");
    one.push(&progress).expect("pushed");

    recorded_in_that_second(&two_folder);
    edited_as_it_was_recorded(&two_folder);
    another_is_committed(&two_folder, &two);

    let refused = two.pull(&progress);

    assert!(
        matches!(refused, Err(Error::Uncommitted { count: 1 })),
        "{refused:?}"
    );
    assert_eq!(read(&two_folder, "kept.rhai"), "new\n");
}

#[test]
fn such_an_edit_is_still_told_after_another_file_is_thrown_away() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    let repository = begun(&folder);

    edited_as_it_was_recorded(&folder);
    written(&folder, "other.rhai", "22\n");
    repository
        .throws_away(&files(&["other.rhai"]))
        .expect("thrown away");

    assert!(still_told(&repository));
}

#[test]
fn such_an_edit_is_still_told_after_another_file_is_put_aside_and_taken_back() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    let repository = begun(&folder);

    edited_as_it_was_recorded(&folder);
    written(&folder, "other.rhai", "22\n");

    let aside = repository
        .puts_aside(&files(&["other.rhai"]), "Later")
        .expect("put aside");

    assert!(still_told(&repository));

    recorded_in_that_second(&folder);
    repository.takes_back(aside).expect("taken back");

    assert!(still_told(&repository));
}

#[test]
fn such_an_edit_is_still_told_after_the_last_commit_is_mended() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    let repository = begun(&folder);

    edited_as_it_was_recorded(&folder);
    written(&folder, "other.rhai", "22\n");
    repository
        .mends(&files(&["other.rhai"]), "")
        .expect("mended");

    assert!(still_told(&repository));
}
