use std::{
    fs::{self, File},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant, SystemTime},
};

use laurus_git::{
    Broken, Diff, Error, Fetched, Heavy, Kind, Merged, Missing, Progress, Pushed, Repository, Side,
    Sort, Tracks,
};

use crate::{
    SCENE, Scratch, appended, change, committed, made_in, opened, read,
    served::{Conduct, Served, Shelf, bare_in, named, reaching},
    weighty, written,
};

pub const ROCK: &str = "models/rock.glb";
pub const TREE: &str = "models/tree.glb";
const ATTRIBUTES: &str = ".gitattributes";
const TRACKS_MODELS: &str = "*.glb filter=lfs diff=lfs merge=lfs -text\n";
pub const CLEANS_AS_GIT_LFS_DOES: &str = r#"t=$(mktemp); cat > $t; printf 'version https://git-lfs.github.com/spec/v1\noid sha256:%s\nsize %s\n' $(sha256sum < $t | cut -d' ' -f1) $(stat -c %s $t); rm $t"#;
const SECRET: &str = "Basic YWRhOnNlY3JldA==";

pub fn heap(seed: u64, length: usize) -> Vec<u8> {
    let mut state = seed;

    (0..length)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);

            (state >> 56) as u8
        })
        .collect()
}

pub fn pointer_to(bytes: &[u8]) -> String {
    format!(
        "version https://git-lfs.github.com/spec/v1\noid sha256:{}\nsize {}\n",
        named(bytes),
        bytes.len()
    )
}

pub fn bytes_of(folder: &Path, file: &str) -> Vec<u8> {
    fs::read(folder.join(file)).expect("a file")
}

pub fn git_says(folder: &Path, arguments: &[&str]) -> String {
    let output = Command::new("git")
        .args(arguments)
        .current_dir(folder)
        .output()
        .expect("git runs");

    assert!(
        output.status.success(),
        "{arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    String::from_utf8(output.stdout).expect("text")
}

fn status_of(folder: &Path) -> String {
    let cleans = format!("filter.lfs.clean={CLEANS_AS_GIT_LFS_DOES}");

    git_says(folder, &["-c", &cleans, "status", "--porcelain"])
}

pub fn object_in(git: &Path, bytes: &[u8]) -> PathBuf {
    let name = named(bytes);

    git.join("lfs/objects")
        .join(&name[..2])
        .join(&name[2..4])
        .join(name)
}

pub fn tracking_models(repository: &Repository) {
    repository
        .track(&[Tracks::Extension("glb".to_owned())])
        .expect("tracked");
}

pub fn begun_with(repository: &Repository, folder: &Path, file: &str, bytes: &[u8]) {
    tracking_models(repository);
    weighty(folder, file, bytes);
    committed(repository, &[ATTRIBUTES, file], "Begin");
}

pub fn first_branch(repository: &Repository) -> String {
    repository
        .head()
        .expect("a head")
        .branch()
        .expect("a branch")
        .to_owned()
}

fn missing(repository: &Repository) -> Vec<Missing> {
    repository.looked().expect("a look").large.missing
}

#[test]
fn a_file_of_a_kind_tracked_is_committed_as_the_pointer_git_lfs_writes_and_kept_beside_the_history()
{
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);
    let rock = heap(1, 300_000);

    begun_with(&repository, &folder, ROCK, &rock);

    assert_eq!(read(&folder, ATTRIBUTES), TRACKS_MODELS);
    assert_eq!(
        git_says(&folder, &["cat-file", "blob", &format!("HEAD:{ROCK}")]),
        pointer_to(&rock)
    );
    assert_eq!(
        fs::read(object_in(&folder.join(".git"), &rock)).expect("kept"),
        rock
    );
    assert_eq!(bytes_of(&folder, ROCK), rock);
    assert_eq!(repository.changes().expect("changes"), []);
    assert_eq!(status_of(&folder), "");
    assert_eq!(
        fs::read_dir(folder.join(".git/lfs/tmp"))
            .expect("a folder")
            .count(),
        0
    );
}

#[test]
fn many_large_files_added_changed_and_deleted_in_one_commit_stand_as_git_sees_them() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);
    let named = |file: usize| format!("models/{}/{file}.glb", file % 3);

    let first: Vec<String> = std::iter::once(ATTRIBUTES.to_owned())
        .chain((0..60).map(named))
        .collect();
    let second: Vec<String> = (0..80).map(named).rev().collect();

    tracking_models(&repository);

    for file in 0..60 {
        weighty(&folder, &named(file), &heap(file as u64, 3000));
    }

    repository
        .commit_files(&first, "Begin")
        .expect("a commit of many");

    assert_eq!(status_of(&folder), "");

    for file in 0..20 {
        fs::remove_file(folder.join(named(file))).expect("removed");
    }

    for file in 40..80 {
        weighty(&folder, &named(file), &heap(file as u64 + 1000, 3000));
    }

    repository
        .commit_files(&second, "Change")
        .expect("a commit of many");

    assert_eq!(repository.changes().expect("changes"), []);
    assert_eq!(status_of(&folder), "");
    assert_eq!(
        git_says(&folder, &["ls-files", "models"]).lines().count(),
        60
    );

    for file in 20..80 {
        let bytes = bytes_of(&folder, &named(file));

        assert_eq!(
            git_says(
                &folder,
                &["cat-file", "blob", &format!("HEAD:{}", named(file))]
            ),
            pointer_to(&bytes)
        );
        assert_eq!(
            fs::read(object_in(&folder.join(".git"), &bytes)).expect("kept"),
            bytes
        );
    }
}

#[test]
fn a_large_file_is_changed_only_where_its_contents_are() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);
    let rock = heap(1, 5000);
    let mut chipped = rock.clone();

    chipped[4000] ^= 1;
    begun_with(&repository, &folder, ROCK, &rock);

    let touched = File::options()
        .write(true)
        .open(folder.join(ROCK))
        .expect("the file");

    touched
        .set_modified(SystemTime::now() - Duration::from_hours(3))
        .expect("touched");

    assert_eq!(repository.changes().expect("changes"), []);

    weighty(&folder, ROCK, &chipped);

    assert_eq!(
        repository.changes().expect("changes"),
        [change(ROCK, Kind::Modified)]
    );
    assert_eq!(
        repository.diff(ROCK).expect("a diff"),
        Diff::Large {
            before: Some(5000),
            after: Some(5000),
            is_here: true,
        }
    );

    fs::remove_file(folder.join(ROCK)).expect("removed");

    assert_eq!(
        repository.changes().expect("changes"),
        [change(ROCK, Kind::Deleted)]
    );

    weighty(&folder, ROCK, &rock);

    assert_eq!(repository.changes().expect("changes"), []);
}

#[test]
fn small_empty_and_runnable_files_under_lfs_are_kept_as_they_are() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    tracking_models(&repository);
    weighty(&folder, "small.glb", b"tiny");
    weighty(&folder, "empty.glb", b"");
    weighty(&folder, "runs.glb", b"#!/bin/sh\n");
    fs::set_permissions(folder.join("runs.glb"), fs::Permissions::from_mode(0o755))
        .expect("runnable");
    committed(
        &repository,
        &[ATTRIBUTES, "small.glb", "empty.glb", "runs.glb"],
        "Begin",
    );

    let first = first_branch(&repository);
    let files = ["small.glb", "empty.glb", "runs.glb"].map(str::to_owned);

    repository.make_branch("bare").expect("a branch");

    for file in &files {
        fs::remove_file(folder.join(file)).expect("removed");
    }

    repository.commit_files(&files, "Clear").expect("a commit");
    repository.switch_to(&first).expect("switched");

    let mode = fs::metadata(folder.join("runs.glb"))
        .expect("a file")
        .permissions()
        .mode();

    assert_eq!(bytes_of(&folder, "small.glb"), b"tiny");
    assert_eq!(bytes_of(&folder, "empty.glb"), b"");
    assert_eq!(mode & 0o111, 0o111);
    assert_eq!(repository.changes().expect("changes"), []);
    assert_eq!(missing(&repository), []);
    assert_eq!(
        git_says(&folder, &["cat-file", "-s", "HEAD~0:empty.glb"]).trim(),
        "0"
    );
}

#[test]
fn a_switch_writes_large_files_whole_and_not_their_pointers() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);
    let (rock, boulder) = (heap(1, 20_000), heap(2, 40_000));

    begun_with(&repository, &folder, ROCK, &rock);

    let first = first_branch(&repository);

    repository.make_branch("bigger").expect("a branch");
    weighty(&folder, ROCK, &boulder);
    committed(&repository, &[ROCK], "Grow");
    repository.switch_to(&first).expect("switched");

    assert_eq!(bytes_of(&folder, ROCK), rock);

    repository.switch_to("bigger").expect("switched");

    assert_eq!(bytes_of(&folder, ROCK), boulder);
    assert_eq!(repository.changes().expect("changes"), []);
    assert_eq!(status_of(&folder), "");
}

#[test]
fn a_large_file_both_sides_changed_stays_ours_whole_until_a_side_is_taken() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);
    let (rock, ours, theirs) = (heap(1, 3000), heap(2, 4000), heap(3, 5000));

    begun_with(&repository, &folder, ROCK, &rock);

    let first = first_branch(&repository);

    repository.make_branch("other").expect("a branch");
    weighty(&folder, ROCK, &theirs);
    weighty(&folder, TREE, &theirs);
    committed(&repository, &[ROCK, TREE], "Theirs");
    repository.switch_to(&first).expect("switched");
    weighty(&folder, ROCK, &ours);
    committed(&repository, &[ROCK], "Ours");

    assert_eq!(
        repository.merge_branch("other").expect("merged"),
        Merged::Conflicted {
            files: vec![ROCK.to_owned()],
        }
    );
    assert_eq!(bytes_of(&folder, ROCK), ours);
    assert_eq!(bytes_of(&folder, TREE), theirs);
    assert_eq!(
        repository.diff_in_conflict(ROCK).expect("a diff"),
        Diff::Large {
            before: Some(4000),
            after: Some(5000),
            is_here: true,
        }
    );

    repository.settle(ROCK, Side::Theirs).expect("settled");

    assert_eq!(bytes_of(&folder, ROCK), theirs);

    repository.finish_merge("").expect("finished");

    assert_eq!(repository.changes().expect("changes"), []);
    assert_eq!(
        git_says(&folder, &["cat-file", "blob", &format!("HEAD:{ROCK}")]),
        pointer_to(&theirs)
    );
}

#[test]
fn an_aborted_merge_puts_large_files_back_whole() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);
    let (rock, ours, theirs) = (heap(1, 3000), heap(2, 4000), heap(3, 5000));

    begun_with(&repository, &folder, ROCK, &rock);

    let first = first_branch(&repository);

    repository.make_branch("other").expect("a branch");
    weighty(&folder, ROCK, &theirs);
    committed(&repository, &[ROCK], "Theirs");
    repository.switch_to(&first).expect("switched");
    weighty(&folder, ROCK, &ours);
    committed(&repository, &[ROCK], "Ours");
    repository.merge_branch("other").expect("merged");
    weighty(&folder, ROCK, &rock);
    repository.settle(ROCK, Side::AsEdited).expect("settled");
    repository.abort_merge().expect("aborted");

    assert_eq!(bytes_of(&folder, ROCK), ours);
    assert_eq!(repository.changes().expect("changes"), []);
}

#[test]
fn a_file_whole_in_git_when_its_kind_is_tracked_waits_for_the_next_commit_and_holds_nothing_up() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);
    let rock = heap(1, 3000);

    weighty(&folder, ROCK, &rock);
    written(&folder, "scene.toml", SCENE);
    committed(&repository, &[ROCK, "scene.toml"], "Begin");

    let first = first_branch(&repository);

    tracking_models(&repository);
    committed(&repository, &[ATTRIBUTES], "Track models");
    repository.make_branch("other").expect("a branch");

    assert_eq!(
        repository.changes().expect("changes"),
        [change(ROCK, Kind::Modified)]
    );

    repository.switch_to(&first).expect("nothing is lost by it");
    committed(&repository, &[ROCK], "Move the rock to LFS");

    assert_eq!(repository.changes().expect("changes"), []);
    assert_eq!(
        git_says(&folder, &["cat-file", "blob", &format!("HEAD:{ROCK}")]),
        pointer_to(&rock)
    );
}

#[test]
fn a_large_file_is_refused_a_commit_that_leaves_out_what_tracks_it() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    tracking_models(&repository);
    weighty(&folder, ROCK, &heap(1, 3000));

    assert!(matches!(
        repository.commit_files(&[ROCK.to_owned()], "Rock"),
        Err(Error::NotTrackedInTheCommit { file }) if file == ROCK
    ));
    assert_eq!(repository.history(1).expect("a history"), []);
}

#[test]
fn a_broken_pointer_is_not_committed_and_says_what_is_wrong_with_it() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    tracking_models(&repository);
    written(
        &folder,
        ROCK,
        "version https://git-lfs.github.com/spec/v1\n<<<<<<< master\n",
    );

    assert!(matches!(
        repository.commit_files(&[ATTRIBUTES.to_owned(), ROCK.to_owned()], "Rock"),
        Err(Error::BrokenPointer {
            reason: Broken::NoDigest,
            ..
        })
    ));
}

#[test]
fn kinds_are_told_with_what_they_weigh_and_heavy_files_git_would_take_whole_are_named() {
    let scratch = Scratch::made();
    let all = scratch.path("all");

    made_in(&all);
    written(&all, "game/scene.toml", SCENE);

    let folder = all.join("game");
    let repository = opened(&folder);
    let heavy = 60 << 20;

    weighty(&folder, "rock.glb", &heap(1, 3000));

    for file in ["film.webm", "old rock"] {
        File::create(folder.join(file))
            .and_then(|file| file.set_len(heavy))
            .expect("a heavy file");
    }

    let large = repository.looked().expect("a look").large;
    let sort = |extension: &str, files, bytes, is_tracked| Sort {
        extension: extension.to_owned(),
        files,
        bytes,
        is_tracked,
    };

    assert_eq!(
        large.sorts,
        [
            sort("glb", 1, 3000, false),
            sort("toml", 1, SCENE.len() as u64, false),
            sort("webm", 1, heavy, false),
        ]
    );
    assert_eq!(
        large.heavy,
        ["game/film.webm", "game/old rock"].map(|file| Heavy {
            file: file.to_owned(),
            bytes: heavy,
        })
    );

    let tracks = [
        Tracks::Extension("webm".to_owned()),
        Tracks::File("game/old rock".to_owned()),
    ];

    repository.track(&tracks).expect("tracked");
    repository.track(&tracks).expect("tracked already");

    let large = repository.looked().expect("a look").large;

    assert_eq!(large.heavy, []);
    assert!(
        large
            .sorts
            .iter()
            .any(|sort| sort.extension == "webm" && sort.is_tracked)
    );
    assert_eq!(read(&folder, ATTRIBUTES).lines().count(), 2);
    assert!(matches!(
        repository.track(&[Tracks::File("elsewhere".to_owned())]),
        Err(Error::LeadsOut { .. })
    ));
}

#[test]
fn a_large_file_another_program_put_back_as_its_pointer_is_missing_and_comes_again() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);
    let rock = heap(1, 5000);

    begun_with(&repository, &folder, ROCK, &rock);
    written(&folder, ROCK, &pointer_to(&rock));

    let look = repository.looked().expect("a look");

    assert_eq!(look.changes, []);
    assert_eq!(
        look.large.missing,
        [Missing {
            file: ROCK.to_owned(),
            bytes: 5000,
        }]
    );

    let fetched = repository
        .fetch_large_files(&Progress::default())
        .expect("fetched");

    assert_eq!(fetched.files, 1);
    assert_eq!(bytes_of(&folder, ROCK), rock);
    assert_eq!(missing(&repository), []);
}

#[test]
fn an_object_spoilt_on_disk_is_set_aside_and_never_written_into_the_project() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);
    let (rock, boulder) = (heap(1, 3000), heap(2, 3000));

    begun_with(&repository, &folder, ROCK, &rock);

    let first = first_branch(&repository);

    repository.make_branch("other").expect("a branch");
    weighty(&folder, ROCK, &boulder);
    committed(&repository, &[ROCK], "Grow");

    fs::write(object_in(&folder.join(".git"), &rock), heap(9, 3000)).expect("spoilt");
    repository.switch_to(&first).expect("switched");

    assert_eq!(read(&folder, ROCK), pointer_to(&rock));
    assert_eq!(
        missing(&repository),
        [Missing {
            file: ROCK.to_owned(),
            bytes: 3000,
        }]
    );
    assert!(folder.join(".git/lfs/bad").join(named(&rock)).is_file());
}

pub struct Shared {
    pub scratch: Scratch,
    pub served: Served,
    pub url: String,
}

pub fn shared(knows: Option<&str>) -> Shared {
    let scratch = Scratch::made();

    let shelf = Shelf {
        knows: knows.map(str::to_owned),
        ..Shelf::in_folder(scratch.path("shelf"))
    };
    let served = Served::with(&bare_in(&scratch), shelf);
    let url = served.url_of("game.git");

    Shared {
        scratch,
        served,
        url,
    }
}

fn answering_as(folder: &Path, password: &str) -> Repository {
    appended(
        &folder.join(".git/config"),
        &format!(
            "[credential]\n\thelper = \"!f() {{ if test $1 = get; then echo username=ada; echo password={password}; else echo $1 >> '{}/told'; fi; }}; f\"\n",
            folder.join(".git").display()
        ),
    );

    opened(folder)
}

#[test]
fn a_project_of_large_files_is_pushed_cloned_opened_changed_and_pulled_over_http() {
    let Shared {
        scratch,
        served,
        url,
    } = shared(None);
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));

    let one = reaching(&one_folder, &url);
    let progress = Progress::default();
    let (rock, boulder, tree) = (heap(1, 700_000), heap(2, 900_000), heap(3, 2000));

    begun_with(&one, &one_folder, ROCK, &rock);

    assert_eq!(
        one.push(&progress).expect("pushed"),
        Pushed::Sent { commits: 1 }
    );
    assert!(served.shelf.holds(&rock));
    assert!(
        served
            .shelf
            .heard
            .lock()
            .iter()
            .any(|heard| heard.path.ends_with("/verify"))
    );

    git_says(
        &scratch.path(""),
        &[
            "-c",
            "filter.lfs.smudge=",
            "-c",
            "filter.lfs.process=",
            "-c",
            "filter.lfs.required=false",
            "clone",
            "--quiet",
            &url,
            "two",
        ],
    );
    appended(
        &two_folder.join(".git/config"),
        "[user]\n\tname = Grace\n\temail = grace@example.org\n",
    );

    let two = opened(&two_folder);

    assert_eq!(two.changes().expect("changes"), []);
    assert_eq!(read(&two_folder, ROCK), pointer_to(&rock));
    assert_eq!(
        missing(&two),
        [Missing {
            file: ROCK.to_owned(),
            bytes: rock.len() as u64,
        }]
    );
    assert_eq!(
        two.diff(ROCK).expect("a diff"),
        Diff::Large {
            before: Some(rock.len() as u64),
            after: Some(rock.len() as u64),
            is_here: false,
        }
    );
    assert_eq!(
        two.fetch_large_files(&progress).expect("fetched"),
        Fetched {
            files: 1,
            bytes: rock.len() as u64,
        }
    );
    assert_eq!(bytes_of(&two_folder, ROCK), rock);
    assert_eq!(missing(&two), []);
    assert_eq!(two.changes().expect("changes"), []);
    assert_eq!(status_of(&two_folder), "");

    weighty(&two_folder, ROCK, &boulder);
    weighty(&two_folder, TREE, &tree);
    committed(&two, &[ROCK, TREE], "Grow");
    two.push(&progress).expect("pushed");

    let pulled = one.pull(&progress).expect("pulled");

    assert_eq!(pulled.merged, Merged::FastForwarded { commits: 1 });
    assert!(pulled.unfetched.is_none(), "{:?}", pulled.unfetched);
    assert_eq!(bytes_of(&one_folder, ROCK), boulder);
    assert_eq!(bytes_of(&one_folder, TREE), tree);
    assert_eq!(one.changes().expect("changes"), []);

    written(&one_folder, "scene.toml", SCENE);
    committed(&one, &["scene.toml"], "Scene");
    weighty(&two_folder, TREE, &rock);
    committed(&two, &[TREE], "Swap");
    two.push(&progress).expect("pushed");

    assert!(matches!(
        one.pull(&progress).expect("pulled").merged,
        Merged::Committed { .. }
    ));
    assert_eq!(bytes_of(&one_folder, TREE), rock);
}

#[test]
fn a_branch_whose_large_files_are_elsewhere_is_readied_before_it_is_switched_to() {
    let Shared {
        scratch,
        served: _served,
        url,
    } = shared(None);
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));

    let (one, two) = (reaching(&one_folder, &url), reaching(&two_folder, &url));
    let progress = Progress::default();
    let (rock, boulder) = (heap(1, 3000), heap(2, 4000));

    begun_with(&one, &one_folder, ROCK, &rock);
    one.push(&progress).expect("pushed");
    two.pull(&progress).expect("pulled");
    one.make_branch("bigger").expect("a branch");
    weighty(&one_folder, ROCK, &boulder);
    committed(&one, &[ROCK], "Grow");
    one.push(&progress).expect("pushed");
    two.pull(&progress).expect("pulled");
    git_says(&two_folder, &["branch", "bigger", "origin/bigger"]);
    two.readies_a_switch_to("bigger", &progress)
        .expect("readied");
    two.switch_to("bigger").expect("switched");

    assert_eq!(bytes_of(&two_folder, ROCK), boulder);
}

#[test]
fn more_large_files_than_one_question_holds_all_come() {
    let Shared {
        scratch,
        served: _served,
        url,
    } = shared(None);
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));

    let (one, two) = (reaching(&one_folder, &url), reaching(&two_folder, &url));
    let progress = Progress::default();

    let files: Vec<String> = (0..130).map(|at| format!("models/{at}.glb")).collect();
    let mut chosen = files.clone();

    for (at, file) in files.iter().enumerate() {
        weighty(&one_folder, file, &heap(at as u64, 1500));
    }

    tracking_models(&one);
    chosen.push(ATTRIBUTES.to_owned());
    one.commit_files(&chosen, "Many").expect("a commit");
    one.push(&progress).expect("pushed");
    two.pull(&progress).expect("pulled");

    for (at, file) in files.iter().enumerate() {
        assert_eq!(bytes_of(&two_folder, file), heap(at as u64, 1500));
    }
}

#[test]
fn a_host_that_asks_who_one_is_is_told_by_gits_credential_helpers_and_no_other_host_is() {
    let Shared {
        scratch,
        served,
        url,
    } = shared(Some(SECRET));
    let carrier = Served::with(
        &scratch.path("nothing"),
        Shelf::in_folder(scratch.path("shelf")),
    );
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));
    let progress = Progress::default();
    let rock = heap(1, 3000);

    reaching(&one_folder, &url);
    reaching(&two_folder, &url);

    let (one, two) = (
        answering_as(&one_folder, "secret"),
        answering_as(&two_folder, "secret"),
    );

    begun_with(&one, &one_folder, ROCK, &rock);
    one.push(&progress).expect("pushed");

    assert!(served.shelf.holds(&rock));
    assert_eq!(read(&one_folder, ".git/told"), "store\n");

    served.shelf.conducts(Conduct::SendsOnTo(
        carrier.url_of("game.git/info/lfs/objects"),
    ));

    let pulled = two.pull(&progress).expect("pulled");

    assert!(pulled.unfetched.is_none(), "{:?}", pulled.unfetched);
    assert_eq!(bytes_of(&two_folder, ROCK), rock);
    assert!(
        carrier
            .shelf
            .heard
            .lock()
            .iter()
            .all(|heard| heard.authorization.is_none())
    );
    assert_eq!(carrier.shelf.heard.lock().len(), 1);
}

#[test]
fn credentials_a_host_refuses_are_forgotten_and_nothing_is_pushed() {
    let Shared {
        scratch,
        served: _served,
        url,
    } = shared(Some(SECRET));
    let folder = scratch.path("one");
    let progress = Progress::default();

    reaching(&folder, &url);

    let repository = answering_as(&folder, "wrong");

    begun_with(&repository, &folder, ROCK, &heap(1, 3000));

    let pushed = repository.push(&progress);

    assert!(matches!(pushed, Err(Error::Unknown { .. })), "{pushed:?}");
    assert_eq!(read(&folder, ".git/told"), "erase\n");
    assert_eq!(
        git_says(&scratch.path("served/game.git"), &["for-each-ref"]),
        ""
    );
}

#[test]
fn a_remote_that_lies_or_fails_gives_nothing_and_leaves_a_pull_done_with_the_file_missing() {
    type Refused = fn(&Error) -> bool;

    let Shared {
        scratch,
        served,
        url,
    } = shared(None);
    let one_folder = scratch.path("one");

    let one = reaching(&one_folder, &url);
    let progress = Progress::default();
    let rock = heap(1, 3000);

    begun_with(&one, &one_folder, ROCK, &rock);
    one.push(&progress).expect("pushed");

    let cases: [(Conduct, Refused); 9] = [
        (Conduct::SaysAnotherSize, |error| {
            matches!(
                error,
                Error::AnotherSize {
                    asked: 3000,
                    said: 3001,
                    ..
                }
            )
        }),
        (Conduct::GivesOtherBytes, |error| {
            matches!(error, Error::AnotherDigest { .. })
        }),
        (Conduct::GivesMore, |error| {
            matches!(error, Error::TooLong { most: 3000, .. })
        }),
        (Conduct::CutsShort, |error| {
            matches!(error, Error::AnotherLength { came: 2999, .. })
        }),
        (Conduct::LacksAll, |error| {
            matches!(error, Error::LackedByTheRemote { count: 1 })
        }),
        (Conduct::RefusesAll, |error| {
            matches!(error, Error::Turned { status: 422, .. })
        }),
        (
            Conduct::CarriesByAnotherWay,
            |error| matches!(error, Error::AnotherTransfer { transfer } if transfer == "tus"),
        ),
        (Conduct::Carries("file:///etc/passwd".to_owned()), |error| {
            matches!(error, Error::LeadsElsewhere { .. })
        }),
        (
            Conduct::SendsOnTo("ftp://example.org".to_owned()),
            |error| matches!(error, Error::LeadsElsewhere { .. }),
        ),
    ];

    for (at, (conduct, is_refused)) in cases.into_iter().enumerate() {
        served.shelf.conducts(conduct.clone());

        let folder = scratch.path(&format!("two-{at}"));
        let two = reaching(&folder, &url);
        let pulled = two.pull(&progress).expect("pulled");
        let unfetched = pulled.unfetched.expect("a reason");

        assert!(is_refused(&unfetched), "{conduct:?}: {unfetched:?}");
        assert_eq!(pulled.merged, Merged::FastForwarded { commits: 1 });
        assert_eq!(read(&folder, ROCK), pointer_to(&rock));
        assert_eq!(missing(&two).len(), 1);
        assert_eq!(two.changes().expect("changes"), []);
        assert!(!object_in(&folder.join(".git"), &rock).exists());

        served.shelf.conducts(Conduct::Honest);
        two.fetch_large_files(&progress).expect("fetched");

        assert_eq!(bytes_of(&folder, ROCK), rock);
    }
}

#[test]
fn a_host_that_forgets_who_asks_midway_is_told_again_and_the_rest_comes() {
    let Shared {
        scratch,
        served,
        url,
    } = shared(None);
    let one_folder = scratch.path("one");

    let one = reaching(&one_folder, &url);
    let two_folder = scratch.path("two");
    let progress = Progress::default();
    let (rock, tree) = (heap(1, 3000), heap(2, 3000));

    tracking_models(&one);
    weighty(&one_folder, ROCK, &rock);
    weighty(&one_folder, TREE, &tree);
    committed(&one, &[ATTRIBUTES, ROCK, TREE], "Begin");
    one.push(&progress).expect("pushed");

    reaching(&two_folder, &url);

    let two = answering_as(&two_folder, "secret");

    served.shelf.conducts(Conduct::ForgetsWhoAsksAfter(2));

    let pulled = two.pull(&progress).expect("pulled");

    assert!(pulled.unfetched.is_none(), "{:?}", pulled.unfetched);
    assert_eq!(bytes_of(&two_folder, ROCK), rock);
    assert_eq!(bytes_of(&two_folder, TREE), tree);
}

#[test]
fn a_pull_stopped_while_large_files_come_moves_nothing_and_is_taken_up_again() {
    let Shared {
        scratch,
        served,
        url,
    } = shared(None);
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));

    let (one, two) = (reaching(&one_folder, &url), reaching(&two_folder, &url));
    let progress = Progress::default();
    let rock = heap(1, 3000);

    begun_with(&one, &one_folder, ROCK, &rock);
    one.push(&progress).expect("pushed");
    served.shelf.conducts(Conduct::SaysNothing);

    let stopping = thread::spawn({
        let progress = progress.clone();
        let shelf = std::sync::Arc::clone(&served.shelf);

        move || {
            let is_carrying = || shelf.heard.lock().iter().any(|heard| heard.method == "GET");

            while !is_carrying() {
                thread::sleep(Duration::from_millis(5));
            }

            let steps = progress.steps();

            progress.stops();

            steps
        }
    });
    let pulled = two.pull(&progress);
    let steps = stopping.join().expect("stopped");

    assert!(matches!(pulled, Err(Error::Stopped)), "{pulled:?}");
    assert!(
        steps
            .iter()
            .any(|step| step.is_of_bytes && step.of == Some(3000)),
        "{steps:?}"
    );
    assert!(!two_folder.join(ROCK).exists());
    assert_eq!(two.history(1).expect("a history"), []);

    drop(served);
}

fn half_of(folder: &Path, bytes: &[u8]) -> PathBuf {
    folder
        .join(".git/lfs/incomplete")
        .join(format!("{}.part", named(bytes)))
}

fn asked_from(served: &Served) -> Vec<Option<String>> {
    served
        .shelf
        .heard
        .lock()
        .drain(..)
        .filter(|heard| heard.method == "GET")
        .map(|heard| heard.range)
        .collect()
}

#[test]
fn a_large_file_that_broke_off_is_gone_on_with_from_where_it_was() {
    const CAME: usize = 200_000;

    let Shared {
        scratch,
        served,
        url,
    } = shared(None);
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));

    let (one, two) = (reaching(&one_folder, &url), reaching(&two_folder, &url));
    let progress = Progress::default();
    let rock = heap(1, 300_000);

    begun_with(&one, &one_folder, ROCK, &rock);
    one.push(&progress).expect("pushed");
    served.shelf.conducts(Conduct::BreaksOffAfter(CAME));

    let half = half_of(&two_folder, &rock);
    let pulled = two.pull(&progress).expect("pulled");

    assert!(matches!(
        pulled.unfetched.as_deref(),
        Some(Error::Unreached { .. })
    ));
    assert_eq!(fs::read(&half).expect("a half"), rock[..CAME]);
    assert_eq!(asked_from(&served), [None]);

    served.shelf.conducts(Conduct::Honest);

    assert_eq!(
        two.fetch_large_files(&progress).expect("the rest"),
        Fetched {
            files: 1,
            bytes: 300_000
        }
    );
    assert_eq!(asked_from(&served), [Some(format!("bytes={CAME}-"))]);
    assert_eq!(bytes_of(&two_folder, ROCK), rock);
    assert!(!half.exists());
}

#[test]
fn a_half_that_cannot_be_gone_on_with_is_fetched_whole() {
    let Shared {
        scratch,
        served,
        url,
    } = shared(None);
    let one_folder = scratch.path("one");

    let one = reaching(&one_folder, &url);
    let progress = Progress::default();
    let rock = heap(1, 30_000);

    begun_with(&one, &one_folder, ROCK, &rock);
    one.push(&progress).expect("pushed");
    served.shelf.heard.lock().clear();

    let (mut spoilt, mut long) = (rock[..9000].to_vec(), rock.clone());

    spoilt[17] ^= 1;
    long.push(0);

    let from = |bytes: usize| Some(format!("bytes={bytes}-"));
    let cases = [
        (
            Conduct::GivesNoPieces,
            &rock[..9000],
            vec![from(9000), None],
        ),
        (Conduct::Honest, &spoilt[..], vec![from(9000), None]),
        (Conduct::Honest, &long[..], vec![None]),
        (Conduct::Honest, &rock[..], vec![]),
    ];

    for (at, (conduct, half, asked)) in cases.into_iter().enumerate() {
        let folder = scratch.path(&format!("clone-{at}"));
        let clone = reaching(&folder, &url);

        served.shelf.conducts(conduct);
        weighty(
            &folder,
            &format!(".git/lfs/incomplete/{}.part", named(&rock)),
            half,
        );

        let pulled = clone.pull(&progress).expect("pulled");

        assert!(pulled.unfetched.is_none(), "{at}: {:?}", pulled.unfetched);
        assert_eq!(bytes_of(&folder, ROCK), rock, "{at}");
        assert_eq!(asked_from(&served), asked, "{at}");
        assert!(!half_of(&folder, &rock).exists());
    }
}

#[test]
fn what_the_configuration_excludes_is_neither_fetched_nor_told_as_missing() {
    let Shared {
        scratch,
        served,
        url,
    } = shared(None);
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));

    let one = reaching(&one_folder, &url);
    let progress = Progress::default();
    let (rock, tree) = (heap(1, 3000), heap(2, 4000));

    tracking_models(&one);
    weighty(&one_folder, ROCK, &rock);
    weighty(&one_folder, "drafts/tree.glb", &tree);
    committed(&one, &[ATTRIBUTES, ROCK, "drafts/tree.glb"], "Begin");
    one.push(&progress).expect("pushed");
    served.shelf.heard.lock().clear();

    drop(reaching(&two_folder, &url));
    appended(
        &two_folder.join(".git/config"),
        "[lfs]\n\tfetchexclude = drafts\n",
    );

    let two = opened(&two_folder);
    let pulled = two.pull(&progress).expect("pulled");
    let large = two.looked().expect("a look").large;

    assert!(pulled.unfetched.is_none());
    assert_eq!(bytes_of(&two_folder, ROCK), rock);
    assert_eq!(read(&two_folder, "drafts/tree.glb"), pointer_to(&tree));
    assert_eq!(large.missing, []);
    assert_eq!(
        large.left_out,
        [Missing {
            file: "drafts/tree.glb".to_owned(),
            bytes: 4000
        }]
    );
    assert_eq!(
        two.fetch_large_files(&progress).expect("nothing"),
        Fetched::default()
    );
    assert_eq!(asked_from(&served), [None]);
}

#[test]
fn commits_are_not_pushed_while_a_large_file_they_need_is_not_here() {
    let Shared {
        scratch,
        served: _served,
        url,
    } = shared(None);
    let folder = scratch.path("one");

    let repository = reaching(&folder, &url);
    let rock = heap(1, 3000);

    begun_with(&repository, &folder, ROCK, &rock);
    fs::remove_file(object_in(&folder.join(".git"), &rock)).expect("lost");

    assert!(matches!(
        repository.push(&Progress::default()),
        Err(Error::LackedHere { count: 1 })
    ));
    assert_eq!(
        git_says(&scratch.path("served/game.git"), &["for-each-ref"]),
        ""
    );
}

#[test]
fn a_folder_as_the_remote_takes_and_gives_large_files_too() {
    let scratch = Scratch::made();
    let remote = bare_in(&scratch).join("game.git");
    let url = remote.display().to_string();
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));

    let (one, two) = (reaching(&one_folder, &url), reaching(&two_folder, &url));
    let progress = Progress::default();
    let rock = heap(1, 300_000);

    begun_with(&one, &one_folder, ROCK, &rock);
    one.push(&progress).expect("pushed");

    assert!(object_in(&remote, &rock).is_file());

    let pulled = two.pull(&progress).expect("pulled");

    assert!(pulled.unfetched.is_none(), "{:?}", pulled.unfetched);
    assert_eq!(bytes_of(&two_folder, ROCK), rock);
}

#[test]
fn a_remote_over_ssh_says_where_its_large_files_are_and_lets_one_in() {
    let Shared {
        scratch, served, ..
    } = shared(Some("RemoteAuth token"));
    let bare = scratch.path("served/game.git");
    let program = scratch.path("ssh.sh");
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));
    let url = format!("ssh://git@127.0.0.1{}", bare.display());
    let progress = Progress::default();
    let rock = heap(1, 3000);

    let script = format!(
        "while [ \"$1\" != git@127.0.0.1 ]; do shift; done\nshift\ncase \"$*\" in\ngit-lfs-authenticate*) echo \"$*\" >> '{}'; echo '{{\"href\":\"{}\",\"header\":{{\"Authorization\":\"RemoteAuth token\"}},\"expires_in\":60}}' ;;\n*) exec sh -c \"$*\" ;;\nesac\n",
        scratch.path("asked").display(),
        served.url_of("game.git/info/lfs"),
    );

    fs::write(&program, script).expect("a program");

    let over = |folder: &Path| {
        reaching(folder, &url);
        appended(
            &folder.join(".git/config"),
            &format!(
                "[core]\n\tsshCommand = sh {}\n[ssh]\n\tvariant = ssh\n",
                program.display()
            ),
        );

        opened(folder)
    };
    let (one, two) = (over(&one_folder), over(&two_folder));

    begun_with(&one, &one_folder, ROCK, &rock);
    one.push(&progress).expect("pushed");

    let pulled = two.pull(&progress).expect("pulled");

    assert!(pulled.unfetched.is_none(), "{:?}", pulled.unfetched);
    assert_eq!(bytes_of(&two_folder, ROCK), rock);
    assert_eq!(
        read(&scratch.path(""), "asked"),
        format!(
            "git-lfs-authenticate '{0}' upload\ngit-lfs-authenticate '{0}' download\n",
            bare.display()
        )
    );
}

#[test]
fn a_project_may_say_where_its_large_files_are_but_not_in_the_clear() {
    let Shared {
        scratch, served, ..
    } = shared(None);
    let remote = scratch.path("served/game.git").display().to_string();
    let folder = scratch.path("one");

    let repository = reaching(&folder, &remote);
    let address = served.url_of("elsewhere/info/lfs");

    begun_with(&repository, &folder, ROCK, &heap(1, 3000));
    written(
        &folder,
        ".lfsconfig",
        &format!("[lfs]\n\turl = {address}\n"),
    );

    assert!(matches!(
        repository.push(&Progress::default()),
        Err(Error::LeadsElsewhere { .. })
    ));
    assert_eq!(*served.shelf.heard.lock(), []);

    git_says(&folder, &["config", "lfs.url", &address]);
    opened(&folder)
        .push(&Progress::default())
        .expect("the person's own word is taken");

    assert!(served.shelf.holds(&heap(1, 3000)));
}

#[test]
fn another_program_configured_to_carry_large_files_is_never_run() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");

    made_in(&folder);
    appended(
        &folder.join(".git/config"),
        "[filter \"lfs\"]\n\tclean = no-such-program\n\tsmudge = no-such-program\n\tprocess = no-such-program\n\trequired = true\n",
    );

    let repository = opened(&folder);
    let rock = heap(1, 3000);

    begun_with(&repository, &folder, ROCK, &rock);

    let first = first_branch(&repository);

    repository.make_branch("other").expect("a branch");
    fs::remove_file(folder.join(ROCK)).expect("removed");
    committed(&repository, &[ROCK], "Clear");
    repository.switch_to(&first).expect("switched");

    assert_eq!(bytes_of(&folder, ROCK), rock);
    assert_eq!(repository.changes().expect("changes"), []);
}

#[test]
fn git_lfs_itself_agrees_with_what_was_written_where_it_is_installed() {
    let is_installed = Command::new("git")
        .args(["lfs", "version"])
        .output()
        .is_ok_and(|output| output.status.success());

    if !is_installed {
        return;
    }

    let Shared {
        scratch,
        served: _served,
        url,
    } = shared(None);
    let folder = scratch.path("one");

    let repository = reaching(&folder, &url);
    let rock = heap(1, 300_000);

    begun_with(&repository, &folder, ROCK, &rock);
    repository.push(&Progress::default()).expect("pushed");
    git_says(&folder, &["lfs", "install", "--local"]);

    assert!(git_says(&folder, &["lfs", "ls-files", "--name-only"]).contains(ROCK));
    assert_eq!(status_of(&folder), "");

    git_says(&folder, &["lfs", "fsck"]);
    git_says(
        &scratch.path(""),
        &[
            "-c",
            "filter.lfs.smudge=git-lfs smudge -- %f",
            "-c",
            "filter.lfs.required=true",
            "clone",
            &url,
            "two",
        ],
    );

    assert_eq!(bytes_of(&scratch.path("two"), ROCK), rock);
}

#[test]
#[ignore = "it measures and proves nothing"]
fn how_long_thousands_of_large_files_take_to_commit_to_switch_to_and_to_look_at() {
    const FILES: usize = 5000;

    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);
    let progress = Progress::default();

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");

    let first = first_branch(&repository);

    repository.make_branch("thousands").expect("a branch");
    tracking_models(&repository);

    let files: Vec<String> = std::iter::once(ATTRIBUTES.to_owned())
        .chain((0..FILES).map(|file| format!("models/{}/{file}.glb", file % 20)))
        .collect();

    for (seed, file) in files.iter().enumerate().skip(1) {
        weighty(&folder, file, &heap(seed as u64, 20_000));
    }

    let timed = |what: &str, does: &mut dyn FnMut()| {
        let begun = Instant::now();

        does();
        println!("{what}: {:.2} s", begun.elapsed().as_secs_f64());
    };

    timed("commit", &mut || {
        repository
            .commit_files(&files, "Thousands")
            .expect("a commit");
    });
    timed("look", &mut || drop(repository.looked().expect("a look")));
    timed("switch away", &mut || {
        repository.switch_to(&first).expect("switched");
    });
    timed("switch back", &mut || {
        repository.switch_to("thousands").expect("switched");
    });
    timed("nothing to fetch", &mut || {
        repository.fetch_large_files(&progress).expect("nothing");
    });
}
