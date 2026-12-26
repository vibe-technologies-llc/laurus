use std::{
    collections::BTreeMap,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicUsize, Ordering},
};

use xtask::{
    scratch::{ByProcess, calls_process_id, findings},
    source::{files_under, read},
};

static FOLDERS_MADE: AtomicUsize = AtomicUsize::new(0);

const NOT_SOURCE: [&str; 2] = ["target", ".git"];
const SKIPPED_CRATES: [&str; 2] = ["laurus-fuzz", "xtask"];
const SHIPPED_CALLING_PROCESS_ID: [&str; 10] = [
    "crates/laurus-asset/src/stored.rs",
    "crates/laurus-fetch/src/staging.rs",
    "crates/laurus-git/src/large/store.rs",
    "crates/laurus-pe/src/shim/kernel32.rs",
    "crates/laurus-pe/src/teb.rs",
    "crates/laurus-runtime/src/crashes.rs",
    "crates/laurus-runtime/src/rehearsal/scratch.rs",
    "crates/laurus-shader/src/desk.rs",
    "crates/laurus-shader/src/kept.rs",
    "crates/laurus-vk/src/compiled.rs",
];

fn made_empty(folder: &Path) {
    match fs::remove_dir_all(folder) {
        Err(refused) if refused.kind() != ErrorKind::NotFound => {
            panic!("what an earlier process of this id left stays: {refused}")
        }

        _ => fs::create_dir_all(folder).expect("a scratch folder"),
    }
}

pub fn scratch_folder() -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "xtask-{}-{}",
        process::id(),
        FOLDERS_MADE.fetch_add(1, Ordering::Relaxed)
    ));

    made_empty(&folder);
    folder
}

#[test]
fn a_scratch_folder_holds_nothing_an_earlier_process_of_the_same_id_left() {
    let folder = scratch_folder();

    fs::create_dir_all(folder.join("target")).expect("a folder");
    fs::write(folder.join("target/left"), "behind").expect("a file");
    made_empty(&folder);

    assert_eq!(fs::read_dir(&folder).expect("a folder").count(), 0);
}

#[test]
fn no_test_calls_process_id_outside_fuzz_and_xtask() {
    let root = crate::root();
    let files: BTreeMap<String, String> = files_under(&[root.join("crates")], &NOT_SOURCE)
        .expect("the workspace is readable")
        .into_iter()
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .map(|path| {
            let relative = path
                .strip_prefix(&root)
                .expect("within root")
                .to_string_lossy()
                .replace('\\', "/");

            (relative, read(&path).expect("a readable source"))
        })
        .collect();

    let found: Vec<String> = findings(&files, &SKIPPED_CRATES, &SHIPPED_CALLING_PROCESS_ID)
        .iter()
        .map(ToString::to_string)
        .collect();

    assert!(
        found.is_empty(),
        "process::id() outside the allowed shipped files:\n{}",
        found.join("\n")
    );
}

#[test]
fn process_id_in_tests_or_unlisted_shipped_files_is_refused_and_strings_are_not() {
    let files = BTreeMap::from([
        (
            "crates/laurus-core/src/shipped.rs".to_owned(),
            "fn ok() -> u32 { std::process::id() }\n".to_owned(),
        ),
        (
            "crates/laurus-core/src/with_inline_test.rs".to_owned(),
            "fn ok() -> u32 { process::id() }\n\n#[cfg(test)]\nmod tests {\n    fn bad() { let _ = process::id(); }\n}\n".to_owned(),
        ),
        (
            "crates/laurus-core/src/unlisted.rs".to_owned(),
            "fn surprise() -> u32 { process::id() }\n".to_owned(),
        ),
        (
            "crates/laurus-core/tests/suite.rs".to_owned(),
            "fn scratch() { let _ = std::process::id(); }\n".to_owned(),
        ),
        (
            "crates/laurus-core/src/in_a_string.rs".to_owned(),
            "const SAID: &str = \"process::id()\";\n".to_owned(),
        ),
        (
            "crates/laurus-fuzz/src/scratch.rs".to_owned(),
            "fn allowed() -> u32 { process::id() }\n".to_owned(),
        ),
        (
            "crates/xtask/tests/scratch.rs".to_owned(),
            "fn allowed() -> u32 { process::id() }\n".to_owned(),
        ),
    ]);
    let allowed = [
        "crates/laurus-core/src/shipped.rs",
        "crates/laurus-core/src/with_inline_test.rs",
        "crates/laurus-core/src/gone.rs",
    ];

    let found = findings(&files, &SKIPPED_CRATES, &allowed);

    assert!(!calls_process_id("const S: &str = \"process::id()\";"));
    assert!(calls_process_id("let p = std::process::id();"));
    assert_eq!(
        found,
        [
            ByProcess::Unlisted {
                file: "crates/laurus-core/src/unlisted.rs".to_owned(),
            },
            ByProcess::InTests {
                file: "crates/laurus-core/src/with_inline_test.rs".to_owned(),
            },
            ByProcess::InTests {
                file: "crates/laurus-core/tests/suite.rs".to_owned(),
            },
            ByProcess::Unused {
                file: "crates/laurus-core/src/gone.rs".to_owned(),
            },
        ]
    );
}
