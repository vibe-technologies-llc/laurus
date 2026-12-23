use std::sync::Arc;

use laurus_runtime::{Samples, Shipped};

const STORED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/scenes.lz4"));
const LISTED: &[(&str, usize, usize)] = include!(concat!(env!("OUT_DIR"), "/scenes.rs"));

pub fn shipped_with_the_editor() -> Arc<Samples> {
    let mut rest = STORED;

    let files = LISTED.iter().map(|&(name, bytes, takes)| {
        let (stored, after) = rest.split_at(takes);

        rest = after;

        Shipped {
            name,
            bytes,
            stored,
        }
    });

    Arc::new(Samples::shipped(files))
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeSet,
        fs,
        path::{Path, PathBuf},
    };

    use super::LISTED;

    fn named_in(folder: &Path, within: &Path, names: &mut BTreeSet<String>) {
        for entry in fs::read_dir(within).expect("a folder") {
            let path: PathBuf = entry.expect("an entry").path();

            if path.is_dir() {
                named_in(folder, &path, names);
            } else if let Ok(name) = path.strip_prefix(folder) {
                names.insert(name.display().to_string());
            }
        }
    }

    #[test]
    fn the_editor_holds_every_file_of_the_scenes() {
        let scenes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes");
        let mut there = BTreeSet::new();

        named_in(&scenes, &scenes, &mut there);

        let held: BTreeSet<String> = LISTED.iter().map(|(name, ..)| (*name).to_owned()).collect();

        assert_eq!(held, there);
    }
}
