use std::{fs, path::Path, process::Command};

use laurus_git::{Error, Id, Kind, Merged, Repository, Side};

use crate::{SCENE, Scratch, change, committed, made_in, read, written};

const SCRIPT: &str = "fn ready() {}\n";

struct Diverged {
    repository: Repository,
    first: String,
}

fn parents_of(folder: &Path, id: Id) -> usize {
    let git = gix::open(folder).expect("a repository");
    let id = gix::ObjectId::from_hex(id.to_string().as_bytes()).expect("an id");

    git.find_commit(id).expect("a commit").parent_ids().count()
}

fn git_says(folder: &Path, arguments: &[&str]) -> String {
    let output = Command::new("git")
        .args(arguments)
        .current_dir(folder)
        .output()
        .expect("git runs");

    String::from_utf8(output.stdout).expect("text")
}

fn diverged(folder: &Path, theirs: &str, ours: &str) -> Diverged {
    let repository = made_in(folder);

    written(folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");

    let first = repository
        .head()
        .expect("a head")
        .branch()
        .expect("a branch")
        .to_owned();

    repository.make_branch("brighter").expect("a branch");
    written(folder, "scene.toml", &SCENE.replace("500.0", theirs));
    committed(&repository, &["scene.toml"], "Brighten");
    repository.switch_to(&first).expect("switched");

    written(folder, "scene.toml", &SCENE.replace("500.0", ours));
    written(folder, "lamp.rhai", SCRIPT);
    committed(&repository, &["scene.toml", "lamp.rhai"], "Dim");

    Diverged { repository, first }
}

fn conflicted(folder: &Path) -> Repository {
    let Diverged { repository, .. } = diverged(folder, "800.0", "300.0");

    let merged = repository.merge_branch("brighter").expect("merged");

    assert_eq!(
        merged,
        Merged::Conflicted {
            files: vec!["scene.toml".to_owned()],
        }
    );

    repository
}

#[test]
fn a_clean_merge_of_two_diverged_branches_commits_both_changes_with_both_parents() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    let Diverged { repository, .. } = diverged(&folder, "800.0", "500.0");

    let merged = repository.merge_branch("brighter").expect("merged");

    let Merged::Committed { id } = merged else {
        panic!("{merged:?}");
    };

    assert_eq!(parents_of(&folder, id), 2);
    assert!(read(&folder, "scene.toml").contains("800.0"));
    assert_eq!(read(&folder, "lamp.rhai"), SCRIPT);
    assert_eq!(repository.changes().expect("changes"), []);
    assert_eq!(repository.merging().expect("a look at the merge"), None);
    assert_eq!(
        repository.history(1).expect("a history")[0].summary,
        "Merge branch 'brighter'"
    );
    assert_eq!(
        repository.merge_branch("brighter").expect("merged"),
        Merged::UpToDate
    );
}

#[test]
fn a_merge_of_a_branch_ahead_of_ours_fast_forwards() {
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
    written(&folder, "scene.toml", &SCENE.replace("500.0", "800.0"));
    committed(&repository, &["scene.toml"], "Brighten");
    repository.switch_to(&first).expect("switched");

    assert_eq!(
        repository.merge_branch("brighter").expect("merged"),
        Merged::FastForwarded { commits: 1 }
    );
    assert!(read(&folder, "scene.toml").contains("800.0"));
    assert_eq!(repository.changes().expect("changes"), []);
}

#[test]
fn a_conflicting_merge_names_each_file_shows_each_side_and_is_known_to_git() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    let repository = conflicted(&folder);

    let merging = repository
        .merging()
        .expect("a look at the merge")
        .expect("a merge underway");
    let sides = repository.sides_of("scene.toml").expect("its sides");

    assert_eq!(merging.conflicts, ["scene.toml"]);
    assert_eq!(merging.message, "Merge branch 'brighter'");
    assert_eq!(sides.base.as_deref(), Some(SCENE.as_bytes()));
    assert_eq!(
        sides.ours.as_deref(),
        Some(SCENE.replace("500.0", "300.0").as_bytes())
    );
    assert_eq!(
        sides.theirs.as_deref(),
        Some(SCENE.replace("500.0", "800.0").as_bytes())
    );
    assert!(read(&folder, "scene.toml").contains("<<<<<<<"));
    assert_eq!(read(&folder, "lamp.rhai"), SCRIPT);
    assert_eq!(
        git_says(&folder, &["rev-parse", "MERGE_HEAD"]).trim(),
        merging.theirs.to_string()
    );
    assert_eq!(
        git_says(&folder, &["diff", "--name-only", "--diff-filter=U"]),
        "scene.toml\n"
    );
    assert!(matches!(
        repository.sides_of("lamp.rhai"),
        Err(Error::NotConflicted { .. })
    ));
    assert!(matches!(
        repository.merge_branch("brighter"),
        Err(Error::MergeUnderway)
    ));
    assert!(matches!(
        repository.commit_files(&["lamp.rhai".to_owned()], "Sneak"),
        Err(Error::MergeUnderway)
    ));
    assert!(matches!(
        repository.finish_merge(""),
        Err(Error::Unsettled { count: 1 })
    ));
}

#[test]
fn a_conflict_settled_as_text_of_neither_side_is_written_and_finished_with_it() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let merged = SCENE.replace("500.0", "550.0");

    let repository = conflicted(&folder);

    assert!(matches!(
        repository.settle_as("lamp.rhai", b""),
        Err(Error::NotConflicted { .. })
    ));
    assert!(matches!(
        repository.settle_as("../scene.toml", merged.as_bytes()),
        Err(Error::LeadsOut { .. })
    ));
    assert_eq!(read(&folder, "lamp.rhai"), SCRIPT);

    repository
        .settle_as("scene.toml", merged.as_bytes())
        .expect("settled");

    assert_eq!(read(&folder, "scene.toml"), merged);
    assert_eq!(
        git_says(&folder, &["diff", "--name-only", "--diff-filter=U"]),
        ""
    );

    let id = repository.finish_merge("").expect("finished");

    assert_eq!(parents_of(&folder, id), 2);
    assert_eq!(git_says(&folder, &["show", "HEAD:scene.toml"]), merged);
    assert_eq!(repository.changes().expect("changes"), []);
    assert!(matches!(
        repository.settle_as("scene.toml", merged.as_bytes()),
        Err(Error::NotMerging)
    ));
}

#[test]
fn a_conflict_settled_by_theirs_is_finished_as_a_commit_of_both_parents() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    let repository = conflicted(&folder);

    repository
        .settle("scene.toml", Side::Theirs)
        .expect("settled");

    assert_eq!(read(&folder, "scene.toml"), SCENE.replace("500.0", "800.0"));
    assert_eq!(
        repository
            .merging()
            .expect("a look at the merge")
            .expect("a merge underway")
            .conflicts,
        Vec::<String>::new()
    );

    let id = repository.finish_merge("").expect("finished");

    assert_eq!(parents_of(&folder, id), 2);
    assert_eq!(repository.merging().expect("a look at the merge"), None);
    assert_eq!(repository.changes().expect("changes"), []);
    assert_eq!(read(&folder, "lamp.rhai"), SCRIPT);
    assert_eq!(
        repository.history(1).expect("a history")[0].summary,
        "Merge branch 'brighter'"
    );
    assert_eq!(git_says(&folder, &["status", "--porcelain"]), "");
}

#[test]
fn a_conflict_settled_by_ours_keeps_ours() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    let repository = conflicted(&folder);

    repository
        .settle("scene.toml", Side::Ours)
        .expect("settled");

    assert_eq!(read(&folder, "scene.toml"), SCENE.replace("500.0", "300.0"));

    repository.finish_merge("Keep it dim").expect("finished");

    assert_eq!(
        repository.history(1).expect("a history")[0].summary,
        "Keep it dim"
    );
    assert_eq!(repository.changes().expect("changes"), []);
}

#[test]
fn a_conflict_settled_as_edited_takes_the_file_as_it_is_on_disk() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    let repository = conflicted(&folder);
    let edited = SCENE.replace("500.0", "650.0");

    written(&folder, "scene.toml", &edited);
    repository
        .settle("scene.toml", Side::AsEdited)
        .expect("settled");
    repository.finish_merge("").expect("finished");

    assert_eq!(read(&folder, "scene.toml"), edited);
    assert_eq!(repository.changes().expect("changes"), []);
    assert_eq!(git_says(&folder, &["show", "HEAD:scene.toml"]), edited);
}

#[test]
fn an_aborted_merge_puts_back_what_was_there_before_it() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    let repository = conflicted(&folder);

    repository.abort_merge().expect("aborted");

    assert_eq!(read(&folder, "scene.toml"), SCENE.replace("500.0", "300.0"));
    assert_eq!(repository.merging().expect("a look at the merge"), None);
    assert_eq!(repository.changes().expect("changes"), []);
    assert_eq!(repository.history(1).expect("a history")[0].summary, "Dim");
    assert!(!folder.join(".git/MERGE_HEAD").exists());
    assert!(!folder.join(".git/MERGE_MSG").exists());
    assert!(matches!(repository.abort_merge(), Err(Error::NotMerging)));
}

#[test]
fn a_file_only_the_other_branch_added_is_taken_away_again_by_an_abort() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    let Diverged { repository, first } = diverged(&folder, "800.0", "300.0");

    repository.switch_to("brighter").expect("switched");
    written(&folder, "sky.toml", "[sky]\n");
    committed(&repository, &["sky.toml"], "Sky");
    repository.switch_to(&first).expect("switched");

    repository.merge_branch("brighter").expect("merged");

    assert_eq!(read(&folder, "sky.toml"), "[sky]\n");

    repository.abort_merge().expect("aborted");

    assert!(!folder.join("sky.toml").exists());
    assert_eq!(repository.changes().expect("changes"), []);
}

#[test]
fn a_merge_never_writes_over_work_not_committed() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    let Diverged { repository, .. } = diverged(&folder, "800.0", "500.0");
    let unsaved = SCENE.replace("500.0", "900.0");

    written(&folder, "scene.toml", &unsaved);

    assert!(matches!(
        repository.merge_branch("brighter"),
        Err(Error::Uncommitted { count: 1 })
    ));
    assert_eq!(read(&folder, "scene.toml"), unsaved);
    assert_eq!(repository.merging().expect("a look at the merge"), None);
    assert_eq!(
        repository.changes().expect("changes"),
        [change("scene.toml", Kind::Modified)]
    );
    assert!(
        fs::read_dir(folder.join(".git"))
            .expect("the git folder")
            .all(|entry| entry.expect("an entry").file_name() != "MERGE_HEAD")
    );
}

#[test]
fn a_branch_that_is_not_there_cannot_be_merged() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    let Diverged { repository, .. } = diverged(&folder, "800.0", "500.0");

    assert!(matches!(
        repository.merge_branch("nowhere"),
        Err(Error::NoSuchBranch { .. })
    ));
}

#[test]
fn a_merge_git_itself_left_in_conflict_is_read_settled_and_finished_here() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    let Diverged { repository, .. } = diverged(&folder, "800.0", "300.0");

    git_says(&folder, &["merge", "brighter"]);

    let merging = repository
        .merging()
        .expect("a look at the merge")
        .expect("a merge underway");

    assert_eq!(merging.conflicts, ["scene.toml"]);
    assert_eq!(merging.message, "Merge branch 'brighter'");

    repository
        .settle("scene.toml", Side::Theirs)
        .expect("settled");

    let id = repository.finish_merge("").expect("finished");

    assert_eq!(parents_of(&folder, id), 2);
    assert_eq!(
        repository.commit(id).expect("the commit").message,
        "Merge branch 'brighter'"
    );
    assert_eq!(git_says(&folder, &["status", "--porcelain"]), "");
}
