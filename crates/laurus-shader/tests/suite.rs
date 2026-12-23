mod building;
mod desk;

use std::{
    fs,
    path::PathBuf,
    process,
    sync::atomic::{AtomicUsize, Ordering},
};

static SCRATCHES: AtomicUsize = AtomicUsize::new(0);

pub fn fixture(folder: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(folder)
}

pub fn scratch() -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "shader-{}-{}",
        process::id(),
        SCRATCHES.fetch_add(1, Ordering::Relaxed)
    ));

    fs::remove_dir_all(&folder).ok();
    fs::create_dir_all(&folder).expect("a scratch folder");

    folder
}
