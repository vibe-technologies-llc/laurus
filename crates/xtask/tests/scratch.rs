use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicUsize, Ordering},
};

static FOLDERS_MADE: AtomicUsize = AtomicUsize::new(0);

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
