mod breaking;
mod bringing;
mod dialling;
mod dressing;
mod fbx;
mod folding;
mod holding;
mod importing;
mod instancing;
mod leveling;
mod matching;
mod morphing;
mod packing;
mod skies;
mod storing;
mod swatching;
#[cfg(unix)]
mod sweeping;
mod tailoring;
mod textures;
mod updating;
mod varying;

use std::{
    fs,
    path::PathBuf,
    process,
    sync::atomic::{AtomicUsize, Ordering},
};

use laurus_asset::{Model, Texture};
use laurus_core::{Coding, Hierarchy};

pub const BYTES_SINCE_EDGES: usize = 4 + BYTES_SINCE_MORPHS;
pub const BYTES_SINCE_MORPHS: usize = 4 * 4 + BYTES_OF_NO_CHIPS;
pub const BYTES_OF_NO_CHIPS: usize = 4 + BYTES_OF_NO_VARIANTS;
pub const BYTES_OF_NO_VARIANTS: usize = 4 + 4 + BYTES_OF_NO_DIALS;
pub const BYTES_OF_NO_DIALS: usize = 4 + 4 + BYTES_OF_NO_PAGES;
pub const BYTES_OF_NO_PAGES: usize = 4 + 4 + BYTES_OF_NOTHING_SAID_OF_THEIR_STUFF;
pub const BYTES_OF_NOTHING_SAID_OF_THEIR_STUFF: usize = 4 + BYTES_OF_NO_SLOTS;
pub const BYTES_OF_NO_SLOTS: usize = 4 + BYTES_OF_NO_LEVELS;
pub const BYTES_OF_NO_LEVELS: usize = 4 + BYTES_OF_NO_SHEEN;
pub const BYTES_OF_NO_SHEEN: usize = 4 + BYTES_OF_NOTHING_THAT_SEEPS;
pub const BYTES_OF_NOTHING_THAT_SEEPS: usize = 4 + BYTES_OF_NOTHING_POLISHED;
pub const BYTES_OF_NOTHING_POLISHED: usize = 4 + BYTES_OF_NO_SKULLS;
pub const BYTES_OF_NO_SKULLS: usize = 4 + BYTES_OF_NO_PIECES;
pub const BYTES_OF_NO_PIECES: usize = 4;
pub const BYTES_SINCE_HIERARCHIES: usize = 4 + BYTES_SINCE_EDGES;
pub const BYTES_SINCE_ANYTHING_STOOD_BESIDE: usize = 4 + 4 + BYTES_SINCE_HIERARCHIES;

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

    model.slots.clear();

    for mesh in &mut model.meshes {
        mesh.hierarchy = Hierarchy::default();
        mesh.pages.clear();
    }

    model
}

pub fn in_one_piece(texture: &Texture) -> Vec<u8> {
    let tag = Coding::ALL
        .iter()
        .position(|coding| *coding == texture.coding)
        .expect("a coding") as u8;
    let numbers = [texture.width, texture.height, texture.levels.len() as u32];

    [tag]
        .into_iter()
        .chain(numbers.into_iter().flat_map(u32::to_le_bytes))
        .chain(texture.levels.iter().flat_map(|level| {
            (level.len() as u64)
                .to_le_bytes()
                .into_iter()
                .chain(level.iter().copied())
        }))
        .collect()
}
