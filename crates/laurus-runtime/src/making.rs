use std::path::Path;

use laurus_asset::{Block, Heights, Plain, Plant, write_whole};

use crate::error::{Error, Result};

fn written(path: &Path, bytes: impl FnOnce() -> Vec<u8>) -> Result<()> {
    if path.exists() {
        return Err(Error::AlreadyThere {
            path: path.to_owned(),
        });
    }

    write_whole(path, &[&bytes()]).map_err(|source| Error::Asset { source })
}

pub fn hills_into(path: &Path, samples: u32, number: u32) -> Result<()> {
    written(path, || Heights::of_hills(samples, number).as_png())
}

pub fn plant_into(path: &Path, plant: Plant, number: u32) -> Result<()> {
    written(path, || plant.as_glb(number))
}

pub fn plain_into(path: &Path, plain: Plain) -> Result<()> {
    written(path, || plain.as_glb())
}

pub fn block_into(path: &Path, block: &Block) -> Result<()> {
    written(path, || block.as_glb())
}
