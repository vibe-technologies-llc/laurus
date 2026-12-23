use std::{collections::BTreeMap, io};

use lz4_flex::block::decompress;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shipped {
    pub name: &'static str,
    pub bytes: usize,
    pub stored: &'static [u8],
}

pub struct Shipment(BTreeMap<&'static str, Shipped>);

impl Shipment {
    pub fn of(files: impl IntoIterator<Item = Shipped>) -> Self {
        Self(files.into_iter().map(|file| (file.name, file)).collect())
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().copied()
    }

    pub fn bytes_of(&self, name: &str) -> Option<u64> {
        self.0.get(name).map(|file| file.bytes as u64)
    }

    pub fn read(&self, name: &str) -> io::Result<Vec<u8>> {
        let Shipped { bytes, stored, .. } = self.0.get(name).ok_or(io::ErrorKind::NotFound)?;

        if stored.len() == *bytes {
            return Ok(stored.to_vec());
        }

        decompress(stored, *bytes)
            .ok()
            .filter(|read| read.len() == *bytes)
            .ok_or_else(|| io::ErrorKind::InvalidData.into())
    }
}
