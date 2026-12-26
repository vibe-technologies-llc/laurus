mod building;
mod desk;

use std::path::{Path, PathBuf};

use laurus_fuzz::Scratch;

pub fn fixture(folder: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(folder)
}

pub fn scratch() -> Scratch {
    Scratch::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "shader")
}
