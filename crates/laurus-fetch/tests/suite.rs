mod fetched;
mod offered;
mod served;

use std::{
    fs,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicUsize, Ordering},
};

pub struct Scratch(PathBuf);

impl Scratch {
    pub fn made() -> Self {
        static MADE: AtomicUsize = AtomicUsize::new(0);

        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "fetch-{}-{}",
            process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));

        fs::remove_dir_all(&folder).ok();
        fs::create_dir_all(&folder).expect("a scratch folder");

        Self(folder)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn holds(&self) -> Vec<String> {
        let mut found = Vec::new();

        listed(&self.0, &self.0, &mut found);
        found.sort();

        found
    }
}

fn listed(root: &Path, folder: &Path, found: &mut Vec<String>) {
    for entry in fs::read_dir(folder).expect("a folder").flatten() {
        let path = entry.path();

        if path.is_dir() {
            listed(root, &path, found);
        } else {
            let within = path.strip_prefix(root).expect("a path within");

            found.push(within.to_string_lossy().into_owned());
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}
