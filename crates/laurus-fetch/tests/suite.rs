mod fetched;
mod offered;
mod served;

use std::{
    fs,
    path::{Path, PathBuf},
};

pub struct Scratch(laurus_fuzz::Scratch);

impl Scratch {
    pub fn made() -> Self {
        Self(laurus_fuzz::Scratch::under(
            Path::new(env!("CARGO_TARGET_TMPDIR")),
            "fetch",
        ))
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.path(name)
    }

    pub fn holds(&self) -> Vec<String> {
        let mut found = Vec::new();

        listed(self.0.folder(), self.0.folder(), &mut found);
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
