use std::{
    fs::{self, File},
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use xtask::{
    Error,
    sweep::{
        Bytes, Kind, Kinship, Stale, Survey, Target, Unit, days, remove, superseded, survey,
        worktree_paths,
    },
};

use crate::scratch::scratch_folder;

const UNTOUCHED_FOR: u64 = 3;
const FINGERPRINT: &str = r#"{"rustc":1,"features":"[]","profile":7,"rustflags":["-C","target-cpu=native"],"compile_kind":0,"target":3}"#;

fn aged(path: &Path, by_days: u64) {
    let then = SystemTime::now() - days(by_days);

    if fs::symlink_metadata(path).expect("metadata").is_dir() {
        for entry in fs::read_dir(path).expect("a folder") {
            aged(&entry.expect("an entry").path(), by_days);
        }
    }

    File::open(path)
        .expect("a file")
        .set_modified(then)
        .expect("a time");
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
    fs::write(path, text).expect("a file");
}

struct Made<'a> {
    profile: &'a str,
    package: &'a str,
    hash: &'a str,
    unit: &'a str,
    source: &'a str,
    artifact: &'a str,
}

impl<'a> Made<'a> {
    fn lib(hash: &'a str) -> Self {
        Self {
            profile: "debug",
            package: "laurus-vk",
            hash,
            unit: "lib-laurus-vk",
            source: "crates/laurus-vk/src/lib.rs",
            artifact: "liblaurus_vk.rlib",
        }
    }

    fn at(self, target: &Path, age_in_days: u64) -> PathBuf {
        let folder = target
            .join(self.profile)
            .join("build")
            .join(self.package)
            .join(self.hash);

        write(
            &folder
                .join("fingerprint")
                .join(format!("{}.json", self.unit)),
            FINGERPRINT,
        );
        write(
            &folder
                .join("out")
                .join(format!("{}-{}.d", self.package, self.hash)),
            &format!("out/x.d: {} crates/other.rs\n", self.source),
        );
        write(&folder.join("out").join(self.artifact), "a built thing\n");
        aged(&folder, age_in_days);
        folder
    }
}

fn target_of(worktree: &Path) -> PathBuf {
    worktree.join("target")
}

fn surveyed(worktree: &Path) -> Survey {
    match survey(worktree, SystemTime::now(), days(UNTOUCHED_FOR)).expect("a survey") {
        Target::Folder(found) => found,
        other => panic!("{other:?}"),
    }
}

fn kinship(unit: &str, source: &str, built: bool) -> Kinship {
    Kinship {
        profile_folder: PathBuf::from("target/debug"),
        package: "laurus-vk".to_owned(),
        unit: unit.to_owned(),
        first_source: source.to_owned(),
        built,
        told_apart_by: "features=[]".to_owned(),
    }
}

fn made_unit(name: &str, kinship: &Kinship, age_in_days: u64) -> Unit {
    Unit {
        path: PathBuf::from(name),
        kinship: kinship.clone(),
        touched: SystemTime::now() - days(age_in_days),
        bytes: Bytes(10),
        linked: false,
    }
}

#[test]
fn a_unit_replaced_by_a_newer_one_and_untouched_for_days_is_stale() {
    let family = kinship("lib-laurus-vk", "src/lib.rs", true);
    let units = vec![
        made_unit("old", &family, 10),
        made_unit("new", &family, 0),
        made_unit("older", &family, 20),
    ];

    let stale = superseded(units, SystemTime::now(), days(UNTOUCHED_FOR));

    let paths: Vec<&Path> = stale.iter().map(|stale| stale.path.as_path()).collect();

    assert_eq!(paths, [Path::new("old"), Path::new("older")]);
    assert!(stale.iter().all(|stale| stale.kind == Kind::SupersededUnit));
}

#[test]
fn a_superseded_unit_touched_within_the_days_is_kept() {
    let family = kinship("lib-laurus-vk", "src/lib.rs", true);
    let units = vec![
        made_unit("recent", &family, 1),
        made_unit("new", &family, 0),
    ];

    assert_eq!(
        superseded(units, SystemTime::now(), days(UNTOUCHED_FOR)),
        []
    );
}

#[test]
fn the_only_unit_of_its_kind_is_kept_however_old() {
    let family = kinship("lib-laurus-vk", "src/lib.rs", true);

    assert_eq!(
        superseded(
            vec![made_unit("alone", &family, 400)],
            SystemTime::now(),
            days(UNTOUCHED_FOR)
        ),
        []
    );
}

#[test]
fn units_that_differ_in_what_they_build_are_not_one_family() {
    let units = vec![
        made_unit("lib", &kinship("lib-laurus-vk", "src/lib.rs", true), 30),
        made_unit(
            "checked",
            &kinship("lib-laurus-vk", "src/lib.rs", false),
            30,
        ),
        made_unit(
            "test",
            &kinship("test-lib-laurus-vk", "src/lib.rs", true),
            30,
        ),
        made_unit(
            "other",
            &kinship("lib-laurus-vk", "registry/other/src/lib.rs", true),
            30,
        ),
    ];

    let stale = superseded(units, SystemTime::now(), days(UNTOUCHED_FOR));

    assert_eq!(stale, []);
}

#[test]
fn a_unit_whose_file_is_linked_from_elsewhere_is_never_stale() {
    let family = kinship("lib-laurus-vk", "src/lib.rs", true);
    let linked = Unit {
        linked: true,
        ..made_unit("linked", &family, 30)
    };

    assert_eq!(
        superseded(
            vec![linked, made_unit("new", &family, 0)],
            SystemTime::now(),
            days(UNTOUCHED_FOR)
        ),
        []
    );
}

#[test]
fn a_survey_finds_the_superseded_units_of_a_target_by_what_cargo_left_in_them() {
    let worktree = scratch_folder();
    let target = target_of(&worktree);

    let old = Made::lib("aaaa").at(&target, 10);
    let new = Made::lib("bbbb").at(&target, 0);

    Made {
        package: "laurus-core",
        unit: "lib-laurus-core",
        source: "crates/laurus-core/src/lib.rs",
        ..Made::lib("cccc")
    }
    .at(&target, 10);

    let found = surveyed(&worktree);

    assert_eq!(
        found
            .stale
            .iter()
            .map(|stale| &stale.path)
            .collect::<Vec<_>>(),
        [&old]
    );
    assert!(new.exists());
    assert!(found.bytes.0 > 0);
    assert!(found.stale_bytes().0 > 0);
    assert_eq!(found.count_of(Kind::SupersededUnit), 1);
}

#[test]
fn units_of_a_release_profile_and_of_a_target_triple_are_swept_each_among_its_own() {
    let worktree = scratch_folder();
    let target = target_of(&worktree);

    Made::lib("aaaa").at(&target, 10);
    Made {
        profile: "release",
        ..Made::lib("aaaa")
    }
    .at(&target, 10);

    let triple_old = Made {
        profile: "x86_64-unknown-linux-gnu/debug",
        ..Made::lib("aaaa")
    }
    .at(&target, 10);

    Made {
        profile: "x86_64-unknown-linux-gnu/debug",
        ..Made::lib("bbbb")
    }
    .at(&target, 0);

    let found = surveyed(&worktree);

    assert_eq!(
        found
            .stale
            .iter()
            .map(|stale| &stale.path)
            .collect::<Vec<_>>(),
        [&triple_old]
    );
}

#[test]
fn a_unit_cargo_left_without_a_fingerprint_or_a_dependency_list_is_left_alone() {
    let worktree = scratch_folder();
    let target = target_of(&worktree);

    let unreadable = target.join("debug/build/laurus-vk/dddd");

    write(
        &unreadable.join("fingerprint/lib-laurus-vk.json"),
        "not json",
    );
    write(&unreadable.join("out/liblaurus_vk.rlib"), "x");
    aged(&unreadable, 30);

    let no_dep_info = target.join("debug/build/laurus-vk/eeee");

    write(
        &no_dep_info.join("fingerprint/lib-laurus-vk.json"),
        FINGERPRINT,
    );
    write(&no_dep_info.join("out/liblaurus_vk.rlib"), "x");
    aged(&no_dep_info, 30);

    Made::lib("ffff").at(&target, 0);

    assert_eq!(surveyed(&worktree).stale, []);
}

#[test]
fn an_incremental_folder_untouched_for_days_is_stale_and_a_recent_one_is_kept() {
    let worktree = scratch_folder();
    let target = target_of(&worktree);

    let old = target.join("debug/incremental/laurus_vk-1abc");
    let recent = target.join("debug/incremental/laurus_core-2def");

    write(&old.join("s-1-2/dep-graph.bin"), "graph");
    write(&recent.join("s-3-4/dep-graph.bin"), "graph");
    aged(&old, 9);
    aged(&recent, 1);

    let found = surveyed(&worktree);

    assert_eq!(
        found.stale,
        [Stale {
            path: old,
            bytes: Bytes(5),
            kind: Kind::UntouchedIncremental,
        }]
    );
}

#[test]
fn a_scratch_folder_under_tmp_untouched_for_days_is_stale_and_a_recent_one_is_kept() {
    let worktree = scratch_folder();
    let target = target_of(&worktree);

    let old = target.join("tmp/runtime-123-0");
    let recent = target.join("tmp/runtime-456-0");

    write(&old.join("scene.toml"), "leftover");
    write(&recent.join("scene.toml"), "fresh");
    write(&target.join("tmp/lock-file"), "held");
    aged(&old, 9);
    aged(&recent, 1);
    aged(&target.join("tmp/lock-file"), 9);

    let found = surveyed(&worktree);

    assert_eq!(
        found.stale,
        [Stale {
            path: old.clone(),
            bytes: Bytes(8),
            kind: Kind::UntouchedScratch,
        }]
    );

    let removed = remove(&found).expect("removed");

    assert_eq!(removed.items, 1);
    assert_eq!(removed.bytes, Bytes(8));
    assert!(!old.exists());
    assert!(recent.exists());
    assert!(target.join("tmp/lock-file").exists());
}

#[test]
fn one_walk_counts_shared_files_once_and_protects_both_folders_that_hold_them() {
    let worktree = scratch_folder();
    let target = target_of(&worktree);
    let first = target.join("debug/incremental/one");
    let second = target.join("debug/incremental/two");
    let third = target.join("debug/incremental/three");

    write(&first.join("graph"), "shared");
    fs::create_dir_all(&second).expect("a second folder");
    fs::hard_link(first.join("graph"), second.join("graph")).expect("a link");
    write(&third.join("nested/graph"), "alone");
    aged(&target, 10);

    let found = surveyed(&worktree);

    assert_eq!(found.bytes, Bytes(11));
    assert_eq!(
        found.stale,
        [Stale {
            path: third,
            bytes: Bytes(5),
            kind: Kind::UntouchedIncremental,
        }]
    );
}

#[test]
fn a_second_fingerprint_or_a_symlink_in_place_of_one_keeps_a_unit() {
    let worktree = scratch_folder();
    let target = target_of(&worktree);
    let ambiguous = Made::lib("aaaa").at(&target, 10);
    let linked = Made::lib("bbbb").at(&target, 10);

    write(&ambiguous.join("fingerprint/second.json"), FINGERPRINT);

    let record = linked.join("fingerprint/lib-laurus-vk.json");

    fs::remove_file(&record).expect("a record");
    symlink(ambiguous.join("fingerprint/second.json"), record).expect("a link");
    aged(&target, 10);
    Made::lib("cccc").at(&target, 0);

    assert_eq!(surveyed(&worktree).stale, []);
}

#[test]
fn a_file_linked_twice_is_counted_once_in_the_size_of_a_target() {
    let worktree = scratch_folder();
    let target = target_of(&worktree);

    write(&target.join("debug/liblaurus_vk.rlib"), "0123456789");
    fs::hard_link(
        target.join("debug/liblaurus_vk.rlib"),
        target.join("debug/liblaurus_vk-copy.rlib"),
    )
    .expect("a link");

    assert_eq!(surveyed(&worktree).bytes, Bytes(10));
}

#[test]
fn a_unit_with_a_file_linked_into_the_target_is_never_removed() {
    let worktree = scratch_folder();
    let target = target_of(&worktree);

    let old = Made::lib("aaaa").at(&target, 10);

    Made::lib("bbbb").at(&target, 0);
    fs::hard_link(
        old.join("out/liblaurus_vk.rlib"),
        target.join("debug/liblaurus_vk.rlib"),
    )
    .expect("a link");

    assert_eq!(surveyed(&worktree).stale, []);
}

#[test]
fn a_worktree_without_a_target_or_with_one_that_is_a_link_is_not_followed() {
    let worktree = scratch_folder();
    let elsewhere = scratch_folder();

    assert_eq!(
        survey(&worktree, SystemTime::now(), days(UNTOUCHED_FOR)).expect("a survey"),
        Target::Absent
    );

    Made::lib("aaaa").at(&elsewhere, 10);
    Made::lib("bbbb").at(&elsewhere, 0);
    symlink(&elsewhere, target_of(&worktree)).expect("a link");

    assert_eq!(
        survey(&worktree, SystemTime::now(), days(UNTOUCHED_FOR)).expect("a survey"),
        Target::Linked
    );
}

#[test]
fn a_folder_inside_a_target_that_is_a_link_is_never_entered() {
    let worktree = scratch_folder();
    let outside = scratch_folder();
    let target = target_of(&worktree);

    Made::lib("aaaa").at(&outside, 10);
    Made::lib("bbbb").at(&outside, 0);
    write(&outside.join("debug/incremental/old/s-1/graph"), "x");
    aged(&outside.join("debug"), 10);
    fs::create_dir_all(&target).expect("a target");
    symlink(outside.join("debug"), target.join("debug")).expect("a link");

    assert_eq!(surveyed(&worktree).stale, []);
}

#[test]
fn removing_takes_the_stale_and_leaves_everything_else() {
    let worktree = scratch_folder();
    let target = target_of(&worktree);

    let old = Made::lib("aaaa").at(&target, 10);
    let new = Made::lib("bbbb").at(&target, 0);
    let abandoned = target.join("debug/incremental/laurus_vk-1abc");

    write(&abandoned.join("s-1-2/dep-graph.bin"), "graph");
    aged(&abandoned, 9);
    write(&target.join("debug/liblaurus_vk.d"), "kept");

    let found = surveyed(&worktree);
    let removed = remove(&found).expect("removed");

    assert_eq!(removed.items, 2);
    assert_eq!(removed.bytes, found.stale_bytes());
    assert!(!old.exists());
    assert!(!abandoned.exists());
    assert!(new.exists());
    assert!(target.join("debug/liblaurus_vk.d").exists());
    assert_eq!(surveyed(&worktree).stale, []);
}

#[test]
fn removing_never_follows_a_link_inside_what_it_removes() {
    let worktree = scratch_folder();
    let outside = scratch_folder();
    let target = target_of(&worktree);

    write(&outside.join("precious.txt"), "keep");

    let old = Made::lib("aaaa").at(&target, 10);

    Made::lib("bbbb").at(&target, 0);
    symlink(&outside, old.join("out/link")).expect("a link");
    aged(&old, 10);

    let found = surveyed(&worktree);

    assert_eq!(found.stale.len(), 1);

    remove(&found).expect("removed");

    assert!(!old.exists());
    assert!(outside.join("precious.txt").exists());
}

#[test]
fn removing_refuses_a_path_outside_a_target_and_one_that_is_the_target() {
    let worktree = scratch_folder();
    let outside = scratch_folder();
    let target = target_of(&worktree);

    write(&outside.join("precious.txt"), "keep");
    fs::create_dir_all(&target).expect("a target");

    for path in [outside.clone(), target.clone(), target.join("../elsewhere")] {
        let survey = Survey {
            target: target.clone(),
            bytes: Bytes(0),
            stale: vec![Stale {
                path,
                bytes: Bytes(1),
                kind: Kind::SupersededUnit,
            }],
        };

        assert!(matches!(remove(&survey), Err(Error::OutsideATarget { .. })));
    }

    let not_a_target = Survey {
        target: outside.clone(),
        bytes: Bytes(0),
        stale: vec![Stale {
            path: outside.join("precious.txt"),
            bytes: Bytes(1),
            kind: Kind::SupersededUnit,
        }],
    };

    assert!(matches!(
        remove(&not_a_target),
        Err(Error::OutsideATarget { .. })
    ));
    assert!(outside.join("precious.txt").exists());
}

#[test]
fn what_git_lists_of_worktrees_is_read_into_their_folders() {
    let listing = b"worktree /work/laurus\0HEAD abc\0branch refs/heads/master\0\0worktree /work/laurus.worktrees/a b\0HEAD def\0detached\0\0";

    assert_eq!(
        worktree_paths(listing),
        [
            PathBuf::from("/work/laurus"),
            PathBuf::from("/work/laurus.worktrees/a b")
        ]
    );
    assert_eq!(worktree_paths(b""), Vec::<PathBuf>::new());
}

#[test]
fn a_size_is_told_in_the_largest_unit_that_keeps_it_above_one() {
    let told = [
        (0, "0 B"),
        (1023, "1023 B"),
        (1024, "1.0 KiB"),
        (1536, "1.5 KiB"),
        (5 * 1024 * 1024, "5.0 MiB"),
        (3 * 1024 * 1024 * 1024, "3.0 GiB"),
        (2 * 1024 * 1024 * 1024 * 1024, "2.0 TiB"),
        (2048 * 1024 * 1024 * 1024 * 1024, "2048.0 TiB"),
    ];

    for (bytes, said) in told {
        assert_eq!(Bytes(bytes).to_string(), said);
    }
}

#[test]
fn the_days_a_unit_waits_are_whole_days_in_seconds() {
    assert_eq!(days(2), Duration::from_secs(172_800));
}

#[test]
fn this_repository_s_own_worktrees_are_listed_with_the_one_it_is_run_in() {
    let listed = xtask::sweep::worktrees(&crate::root()).expect("worktrees");

    assert!(listed.iter().any(|path| path.join("crates/xtask").is_dir()));
}

#[test]
fn a_survey_says_its_size_and_what_of_it_is_stale() {
    let survey = Survey {
        target: PathBuf::from("/work/target"),
        bytes: Bytes(3 * 1024 * 1024 * 1024),
        stale: vec![
            Stale {
                path: PathBuf::from("/work/target/debug/build/a/1"),
                bytes: Bytes(1024 * 1024),
                kind: Kind::SupersededUnit,
            },
            Stale {
                path: PathBuf::from("/work/target/debug/build/a/2"),
                bytes: Bytes(1024 * 1024),
                kind: Kind::SupersededUnit,
            },
            Stale {
                path: PathBuf::from("/work/target/debug/incremental/a-1"),
                bytes: Bytes(512 * 1024),
                kind: Kind::UntouchedIncremental,
            },
            Stale {
                path: PathBuf::from("/work/target/tmp/runtime-1-0"),
                bytes: Bytes(512 * 1024),
                kind: Kind::UntouchedScratch,
            },
        ],
    };

    assert_eq!(survey.stale_bytes(), Bytes(3 * 1024 * 1024));
    assert_eq!(
        survey.describe(),
        "3.0 GiB, stale 3.0 MiB (2 superseded units, 1 untouched incremental folders, 1 untouched scratch folders)"
    );
}
