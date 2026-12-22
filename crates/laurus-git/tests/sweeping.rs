use std::{
    fs::File,
    path::Path,
    process::Command,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use laurus_git::{Progress, Repository, Spare};

use crate::{
    committed,
    large::{
        CLEANS_AS_GIT_LFS_DOES, ROCK, Shared, TREE, begun_with, bytes_of, first_branch, git_says,
        heap, object_in, shared,
    },
    served::{named, reaching},
    weighty,
};

const NOTHING: Spare = Spare {
    files: 0,
    bytes: 0,
    kept_for_the_remote: 0,
};

fn days_ago(days: u64) -> SystemTime {
    SystemTime::now() - Duration::from_hours(24 * days)
}

fn lies_since(folder: &Path, bytes: &[u8], days: u64) {
    File::options()
        .write(true)
        .open(object_in(&folder.join(".git"), bytes))
        .expect("an object")
        .set_modified(days_ago(days))
        .expect("aged");
}

fn is_kept(folder: &Path, bytes: &[u8]) -> bool {
    object_in(&folder.join(".git"), bytes).is_file()
}

fn git_did(folder: &Path, days: u64, arguments: &[&str]) {
    let seconds = days_ago(days)
        .duration_since(UNIX_EPOCH)
        .expect("a time")
        .as_secs();

    let done = Command::new("git")
        .args(arguments)
        .env("GIT_COMMITTER_DATE", format!("{seconds} +0000"))
        .current_dir(folder)
        .output()
        .expect("git runs");

    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
}

fn was_committed(folder: &Path, days: u64) {
    git_did(
        folder,
        days,
        &[
            "-c",
            "commit.gpgSign=false",
            "commit",
            "--amend",
            "--no-edit",
        ],
    );
}

fn forgets_where_it_stood(folder: &Path) {
    git_says(folder, &["reflog", "expire", "--expire=now", "HEAD"]);
}

fn changed_to(repository: &Repository, folder: &Path, bytes: &[u8], days: u64) {
    weighty(folder, ROCK, bytes);
    committed(repository, &[ROCK], "Change");
    was_committed(folder, days);
    lies_since(folder, bytes, days);
}

#[test]
fn large_files_only_old_commits_name_are_freed_once_the_remote_has_them_and_come_back() {
    let Shared {
        scratch,
        served,
        url,
    } = shared(None);
    let folder = scratch.path("one");

    let one = reaching(&folder, &url);
    let progress = Progress::default();
    let [oldest, old, lost, now] = [1, 2, 3, 4].map(|seed| heap(seed, 1000 * seed as usize));

    begun_with(&one, &folder, ROCK, &oldest);
    was_committed(&folder, 60);
    lies_since(&folder, &oldest, 60);
    changed_to(&one, &folder, &old, 50);
    changed_to(&one, &folder, &lost, 40);
    changed_to(&one, &folder, &now, 30);
    forgets_where_it_stood(&folder);

    assert_eq!(one.spare_large_files(&progress).expect("a look"), NOTHING);

    one.push(&progress).expect("pushed");
    std::fs::remove_file(served.shelf.folder.join(named(&lost))).expect("lost there");

    let spare = Spare {
        files: 2,
        bytes: 3000,
        kept_for_the_remote: 1,
    };

    assert_eq!(one.spare_large_files(&progress).expect("a look"), spare);
    assert!(is_kept(&folder, &oldest) && is_kept(&folder, &old));

    assert_eq!(one.frees_large_files(&progress).expect("freed"), spare);

    assert!(!is_kept(&folder, &oldest) && !is_kept(&folder, &old));
    assert!(is_kept(&folder, &lost) && is_kept(&folder, &now));

    git_says(&folder, &["branch", "back", "HEAD~3"]);
    one.readies_a_switch_to("back", &progress).expect("fetched");
    one.switch_to("back").expect("switched");

    assert_eq!(bytes_of(&folder, ROCK), oldest);
}

#[test]
fn what_anything_here_still_leads_to_is_kept_however_old_it_is() {
    let Shared {
        scratch,
        served: _served,
        url,
    } = shared(None);
    let folder = scratch.path("one");

    let one = reaching(&folder, &url);
    let progress = Progress::default();
    let [first, branched, stashed, undone, recent, now] =
        [1, 2, 3, 4, 5, 6].map(|seed| heap(seed, 1000));
    let cleans = format!("filter.lfs.clean={CLEANS_AS_GIT_LFS_DOES}");

    begun_with(&one, &folder, ROCK, &first);
    was_committed(&folder, 90);
    lies_since(&folder, &first, 90);

    let begun = first_branch(&one);

    one.make_branch("other").expect("a branch");
    changed_to(&one, &folder, &branched, 80);
    one.push(&progress).expect("pushed");
    one.switch_to(&begun).expect("switched");

    weighty(&folder, ROCK, &stashed);
    git_did(&folder, 70, &["-c", &cleans, "stash"]);
    weighty(&folder, ROCK, b"another");
    git_did(&folder, 65, &["-c", &cleans, "stash"]);
    weighty(
        &folder,
        &format!(".git/lfs/objects/{}", inside(&stashed)),
        &stashed,
    );
    lies_since(&folder, &stashed, 70);

    changed_to(&one, &folder, &undone, 60);
    git_says(&folder, &["reset", "--soft", "HEAD~"]);
    changed_to(&one, &folder, &recent, 2);
    lies_since(&folder, &recent, 60);
    changed_to(&one, &folder, &now, 1);
    lies_since(&folder, &now, 60);
    one.push(&progress).expect("pushed");

    let kept = [&first, &branched, &stashed, &undone, &recent, &now];

    assert_eq!(one.frees_large_files(&progress).expect("a look").files, 0);

    for (at, bytes) in kept.into_iter().enumerate() {
        assert!(is_kept(&folder, bytes), "{at}");
    }

    forgets_where_it_stood(&folder);

    assert_eq!(
        one.frees_large_files(&progress).expect("freed"),
        Spare {
            files: 1,
            bytes: 1000,
            kept_for_the_remote: 0
        }
    );
    assert!(!is_kept(&folder, &undone));
}

fn inside(bytes: &[u8]) -> String {
    let name = named(bytes);

    format!("{}/{}/{name}", &name[..2], &name[2..4])
}

#[test]
fn what_no_commit_names_and_what_was_left_half_done_goes_once_it_is_old() {
    let Shared {
        scratch,
        served: _served,
        url,
    } = shared(None);
    let folder = scratch.path("one");

    let one = reaching(&folder, &url);
    let progress = Progress::default();
    let (rock, orphan) = (heap(1, 1000), heap(2, 500));
    let half = format!(".git/lfs/incomplete/{}.part", named(&heap(3, 900)));

    begun_with(&one, &folder, TREE, &rock);
    lies_since(&folder, &rock, 400);
    weighty(
        &folder,
        &format!(".git/lfs/objects/{}", inside(&orphan)),
        &orphan,
    );
    weighty(&folder, &half, &[1; 40]);

    assert_eq!(one.spare_large_files(&progress).expect("a look"), NOTHING);

    lies_since(&folder, &orphan, 20);
    File::options()
        .write(true)
        .open(folder.join(&half))
        .expect("a half")
        .set_modified(days_ago(20))
        .expect("aged");

    assert_eq!(
        one.frees_large_files(&progress).expect("freed"),
        Spare {
            files: 2,
            bytes: 540,
            kept_for_the_remote: 0
        }
    );
    assert!(is_kept(&folder, &rock));
    assert!(!is_kept(&folder, &orphan) && !folder.join(&half).exists());
}
