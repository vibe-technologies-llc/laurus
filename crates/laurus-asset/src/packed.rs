use std::ops::Range;

use crate::{
    error::{Error, Result},
    stored::Kind,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Told {
    Attributes { stride: u8 },
    Triangles,
    Sequence,
    Clusters { each: Vec<[u8; 2]> },
}

pub struct Stream {
    pub within: Range<usize>,
    pub told: Told,
}

#[derive(Default)]
pub struct Writer {
    bytes: Vec<u8>,
    streams: Vec<Stream>,
}

pub struct Reader<'a> {
    kind: Kind,
    left: &'a [u8],
}

impl Writer {
    pub fn byte(&mut self, value: u8) {
        self.bytes.push(value);
    }

    pub fn number(&mut self, value: u32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    pub fn long(&mut self, value: u64) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    pub fn floats(&mut self, values: &[f32]) {
        for value in values {
            self.bytes.extend_from_slice(&value.to_le_bytes());
        }
    }

    pub fn fixed<const N: usize>(&mut self, bytes: &[u8; N]) {
        self.bytes.extend_from_slice(bytes);
    }

    pub fn bytes(&mut self, bytes: &[u8]) {
        self.long(bytes.len() as u64);
        self.bytes.extend_from_slice(bytes);
    }

    pub fn numbers(&mut self, values: &[u32]) {
        self.long(values.len() as u64 * 4);
        self.bytes
            .extend(values.iter().flat_map(|value| value.to_le_bytes()));
    }

    pub fn stream(&mut self, bytes: &[u8], told: Told) {
        self.bytes(bytes);
        self.the_last_is(bytes.len(), told);
    }

    pub fn indices(&mut self, indices: &[u32], told: Told) {
        self.numbers(indices);
        self.the_last_is(size_of_val(indices), told);
    }

    fn the_last_is(&mut self, bytes: usize, told: Told) {
        let end = self.bytes.len();

        self.streams.push(Stream {
            within: end - bytes..end,
            told,
        });
    }

    pub fn with_its_streams(self) -> (Vec<u8>, Vec<Stream>) {
        (self.bytes, self.streams)
    }

    pub fn each<T>(&mut self, of: &[T], mut write: impl FnMut(&mut Self, &T)) {
        self.number(u32::try_from(of.len()).unwrap_or(u32::MAX));

        for one in of {
            write(self, one);
        }
    }

    pub fn maybe<T>(&mut self, of: Option<&T>, write: impl FnOnce(&mut Self, &T)) {
        self.byte(u8::from(of.is_some()));

        if let Some(of) = of {
            write(self, of);
        }
    }

    pub fn done(self) -> Vec<u8> {
        self.bytes
    }
}

impl<'a> Reader<'a> {
    pub const fn new(kind: Kind, bytes: &'a [u8]) -> Self {
        Self { kind, left: bytes }
    }

    pub const fn unreadable(&self) -> Error {
        Error::Unreadable { kind: self.kind }
    }

    fn taken(&mut self, count: usize) -> Result<&'a [u8]> {
        let (taken, left) = self
            .left
            .split_at_checked(count)
            .ok_or_else(|| self.unreadable())?;

        self.left = left;

        Ok(taken)
    }

    pub fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let unreadable = self.unreadable();

        self.taken(N)?.try_into().map_err(|_| unreadable)
    }

    pub fn byte(&mut self) -> Result<u8> {
        Ok(self.array::<1>()?[0])
    }

    pub fn number(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    pub fn long(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    pub fn float(&mut self) -> Result<f32> {
        let value = f32::from_le_bytes(self.array()?);

        if value.is_finite() {
            Ok(value)
        } else {
            Err(self.unreadable())
        }
    }

    pub fn floats<const N: usize>(&mut self) -> Result<[f32; N]> {
        let mut floats = [0.0; N];

        for float in &mut floats {
            *float = self.float()?;
        }

        Ok(floats)
    }

    pub fn bytes(&mut self) -> Result<&'a [u8]> {
        let count = self.long()?;

        self.taken_as_long_as(count)
    }

    pub fn taken_as_long_as(&mut self, count: u64) -> Result<&'a [u8]> {
        let count = usize::try_from(count).map_err(|_| self.unreadable())?;

        self.taken(count)
    }

    pub fn numbers(&mut self) -> Result<Vec<u32>> {
        let (numbers, rest) = self.bytes()?.as_chunks::<4>();

        if rest.is_empty() {
            Ok(numbers
                .iter()
                .map(|bytes| u32::from_le_bytes(*bytes))
                .collect())
        } else {
            Err(self.unreadable())
        }
    }

    pub fn triplets(&mut self) -> Result<Vec<[u8; 3]>> {
        let (triplets, rest) = self.bytes()?.as_chunks::<3>();

        if rest.is_empty() {
            Ok(triplets.to_vec())
        } else {
            Err(self.unreadable())
        }
    }

    pub fn each<T>(&mut self, mut read: impl FnMut(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        let count = self.number()? as usize;

        if count > self.left.len() {
            return Err(self.unreadable());
        }

        let mut all = Vec::new();

        for _ in 0..count {
            all.push(read(self)?);
        }

        Ok(all)
    }

    pub fn maybe<T>(&mut self, read: impl FnOnce(&mut Self) -> Result<T>) -> Result<Option<T>> {
        match self.byte()? {
            0 => Ok(None),
            1 => read(self).map(Some),
            _ => Err(self.unreadable()),
        }
    }

    #[cfg(test)]
    pub const fn bytes_left(&self) -> usize {
        self.left.len()
    }

    pub const fn is_at_its_end(&self) -> bool {
        self.left.is_empty()
    }

    pub fn end(&self) -> Result<()> {
        if self.is_at_its_end() {
            Ok(())
        } else {
            Err(self.unreadable())
        }
    }
}
