use std::{
    fs,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicUsize, Ordering},
};

use xtask::source::{files_under, read};

const EDITOR_SOURCE: &str = "crates/laurus-editor/src";
const OPENS_A_DEVICE: &str = "without_a_window";
const MAY_OPEN_ONE: [&str; 2] = ["device.rs", "picture.rs"];
const NOT_SOURCE: [&str; 2] = ["target", ".git"];

static FOLDERS_MADE: AtomicUsize = AtomicUsize::new(0);

fn scratch_folder() -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "devices-{}-{}",
        process::id(),
        FOLDERS_MADE.fetch_add(1, Ordering::Relaxed)
    ));

    fs::create_dir_all(&folder).expect("a scratch folder");
    folder
}

fn opening_a_device_on_their_own(folder: &Path) -> Vec<PathBuf> {
    files_under(&[folder.to_path_buf()], &NOT_SOURCE)
        .expect("a readable folder")
        .into_iter()
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .filter(|path| {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");

            !MAY_OPEN_ONE.contains(&name)
        })
        .filter(|path| {
            read(path)
                .expect("a readable source")
                .contains(OPENS_A_DEVICE)
        })
        .collect()
}

#[test]
fn no_test_of_the_editor_opens_a_device_but_through_the_one_that_asks_for_skip() {
    let found = opening_a_device_on_their_own(&crate::root().join(EDITOR_SOURCE));

    assert!(
        found.is_empty(),
        "these open a device without `a_device`: {found:?}"
    );
}

#[test]
fn a_source_opening_a_device_on_its_own_is_found_and_the_two_that_may_are_not() {
    let folder = scratch_folder();

    fs::write(
        folder.join("alone.rs"),
        format!("fn t() {{ {OPENS_A_DEVICE}(); }}"),
    )
    .expect("a source");
    fs::write(folder.join("picture.rs"), OPENS_A_DEVICE).expect("a source");
    fs::write(folder.join("device.rs"), OPENS_A_DEVICE).expect("a source");
    fs::write(folder.join("plain.rs"), "fn t() {}").expect("a source");

    assert_eq!(
        opening_a_device_on_their_own(&folder),
        [folder.join("alone.rs")]
    );
}
