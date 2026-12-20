mod dressing;
mod folding;
mod importing;
mod packing;
mod storing;
#[cfg(unix)]
mod sweeping;

use std::{
    fs,
    path::PathBuf,
    process,
    sync::atomic::{AtomicUsize, Ordering},
};

use laurus_asset::{Hierarchy, Model};

pub struct Scratch(PathBuf);

impl Scratch {
    pub fn made() -> Self {
        static MADE: AtomicUsize = AtomicUsize::new(0);

        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "asset-{}-{}",
            process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));

        fs::create_dir_all(&folder).expect("a scratch folder");

        Self(folder)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.path(name);

        fs::write(&path, bytes).expect("a scratch file");

        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

pub fn in_no_hierarchies(model: &Model) -> Model {
    let mut model = model.clone();

    for mesh in &mut model.meshes {
        mesh.hierarchy = Hierarchy::default();
    }

    model
}
