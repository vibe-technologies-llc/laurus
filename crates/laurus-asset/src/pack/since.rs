use std::{
    fs::File,
    io::{self, Read},
};

use super::BYTES_OF_A_CHUNK;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    pub bytes: u64,
    pub blocks: u64,
    pub of_blocks: u64,
}

fn block_of(file: &mut File, into: &mut Vec<u8>) -> io::Result<()> {
    into.clear();
    file.take(BYTES_OF_A_CHUNK).read_to_end(into)?;

    Ok(())
}

impl Moved {
    pub fn between(earlier: &mut File, now: &mut File) -> io::Result<Self> {
        let mut moved = Self::default();
        let mut was = Vec::new();
        let mut is = Vec::new();

        loop {
            block_of(earlier, &mut was)?;
            block_of(now, &mut is)?;

            if is.is_empty() {
                return Ok(moved);
            }

            moved.of_blocks += 1;

            if was != is {
                let same = was.iter().zip(&is).filter(|(was, is)| was == is).count();

                moved.blocks += 1;
                moved.bytes += (is.len() - same) as u64;
            }
        }
    }
}
