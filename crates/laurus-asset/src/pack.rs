#[cfg(test)]
pub mod sealing;

use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use lz4_flex::block::{compress, decompress_into};

use crate::{
    error::{Error, Result},
    files,
    packed::{Reader, Writer},
    stored::{BYTES_OF_A_HEADER, Kind, Step, header_of, payload_of, write_through},
};

const BYTES_OF_A_CHUNK: u64 = 1 << 20;
const BYTES_OF_A_DIGEST: usize = 32;
const MOST_ONE_BYTE_DECOMPRESSES_TO: u64 = 255;
const MOST_BYTES_OF_AN_INDEX: u64 = 256 << 20;
const STEPS: &[Step] = &[with_stored_lengths];

type Digest = [u8; BYTES_OF_A_DIGEST];

#[derive(Debug, PartialEq, Eq)]
struct Chunk {
    begins: u64,
    stored: u32,
    digest: Digest,
}

#[derive(Debug, PartialEq, Eq)]
struct Entry {
    bytes: u64,
    chunks: Vec<Chunk>,
}

#[derive(Debug)]
pub struct Pack {
    path: PathBuf,
    entries: BTreeMap<String, Arc<Entry>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packing {
    pub name: String,
    pub from: PathBuf,
}

enum Origin<'a> {
    File(&'a Path),
    Bytes(&'a [u8]),
}

pub struct PackedFile {
    file: File,
    entry: Arc<Entry>,
    at: u64,
    held: Option<(u64, Vec<u8>)>,
    compressed: Vec<u8>,
}

pub fn name_within(inside: &Path) -> Option<String> {
    let mut name = String::new();

    for part in inside.components() {
        match part {
            Component::CurDir => {}

            Component::Normal(part) => {
                if !name.is_empty() {
                    name.push('/');
                }

                name.push_str(part.to_str()?);
            }

            _ => return None,
        }
    }

    (!name.is_empty()).then_some(name)
}

fn chunks_in(bytes: u64) -> u64 {
    bytes.div_ceil(BYTES_OF_A_CHUNK)
}

fn each_chunk(mut of: impl Read, mut take: impl FnMut(&[u8]) -> io::Result<()>) -> io::Result<u64> {
    let mut chunk = Vec::new();
    let mut bytes = 0;

    loop {
        chunk.clear();
        of.by_ref().take(BYTES_OF_A_CHUNK).read_to_end(&mut chunk)?;

        if chunk.is_empty() {
            return Ok(bytes);
        }

        bytes += chunk.len() as u64;
        take(&chunk)?;
    }
}

fn damaged() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn length_of(bytes: u64, number: usize) -> u32 {
    bytes
        .saturating_sub(number as u64 * BYTES_OF_A_CHUNK)
        .min(BYTES_OF_A_CHUNK) as u32
}

impl Origin<'_> {
    fn opened(&self) -> io::Result<Box<dyn Read + '_>> {
        match self {
            Self::File(path) => Ok(Box::new(files::opened(path)?)),
            Self::Bytes(bytes) => Ok(Box::new(*bytes)),
        }
    }

    fn reading(&self) -> impl Fn(io::Error) -> Error {
        let path = match self {
            Self::File(path) => path.to_path_buf(),
            Self::Bytes(_) => PathBuf::new(),
        };

        move |source| Error::Reading {
            path: path.clone(),
            source,
        }
    }
}

impl Entry {
    fn of(from: &Origin<'_>) -> Result<Self> {
        let reading = from.reading();
        let mut chunks = Vec::new();

        let bytes = each_chunk(from.opened().map_err(&reading)?, |chunk| {
            chunks.push(Chunk {
                begins: 0,
                stored: chunk.len() as u32,
                digest: *blake3::hash(chunk).as_bytes(),
            });

            Ok(())
        })
        .map_err(reading)?;

        Ok(Self { bytes, chunks })
    }

    fn write(&mut self, from: &Origin<'_>, file: &mut File) -> io::Result<()> {
        let mut chunks = self.chunks.iter_mut();

        let bytes = each_chunk(from.opened()?, |chunk| {
            let record = chunks.next().ok_or_else(damaged)?;

            if blake3::hash(chunk) != record.digest {
                return Err(damaged());
            }

            let compressed = compress(chunk);
            let stored = if compressed.len() < chunk.len() {
                record.digest = *blake3::hash(&compressed).as_bytes();
                record.stored = compressed.len() as u32;

                &compressed[..]
            } else {
                chunk
            };

            file.write_all(stored)
        })?;

        if bytes != self.bytes {
            return Err(damaged());
        }

        Ok(())
    }
}

fn index_of(entries: &[(&str, Entry)]) -> Vec<u8> {
    let mut index = Writer::default();

    index.each(entries, |index, (name, entry)| {
        index.bytes(name.as_bytes());
        index.long(entry.bytes);
        index.each(&entry.chunks, |index, chunk| {
            index.number(chunk.stored);
            index.fixed(&chunk.digest);
        });
    });

    index.done()
}

fn with_stored_lengths(index: Vec<u8>) -> Result<Vec<u8>> {
    let mut reader = Reader::new(Kind::Pack, &index);
    let entries = reader.each(|reader| {
        let name = std::str::from_utf8(reader.bytes()?).map_err(|_| reader.unreadable())?;
        let bytes = reader.long()?;
        let (digests, rest) = reader.bytes()?.as_chunks::<BYTES_OF_A_DIGEST>();

        if !rest.is_empty() || digests.len() as u64 != chunks_in(bytes) {
            return Err(reader.unreadable());
        }

        let chunks = digests
            .iter()
            .enumerate()
            .map(|(number, &digest)| Chunk {
                begins: 0,
                stored: length_of(bytes, number),
                digest,
            })
            .collect();

        Ok((name, Entry { bytes, chunks }))
    })?;

    reader.end()?;

    Ok(index_of(&entries))
}

fn entries_of(index: &[u8], mut begins: u64) -> Result<(BTreeMap<String, Arc<Entry>>, u64)> {
    let mut reader = Reader::new(Kind::Pack, index);

    let listed = reader.each(|reader| {
        let name = String::from_utf8(reader.bytes()?.to_vec()).map_err(|_| reader.unreadable())?;
        let bytes = reader.long()?;
        let mut number = 0;

        let chunks = reader.each(|reader| {
            let stored = reader.number()?;
            let length = length_of(bytes, number);

            if stored == 0
                || stored > length
                || u64::from(stored) * MOST_ONE_BYTE_DECOMPRESSES_TO < u64::from(length)
            {
                return Err(reader.unreadable());
            }

            let chunk = Chunk {
                begins,
                stored,
                digest: reader.array()?,
            };

            begins = begins
                .checked_add(u64::from(stored))
                .ok_or_else(|| reader.unreadable())?;
            number += 1;

            Ok(chunk)
        })?;

        if chunks.len() as u64 != chunks_in(bytes)
            || name_within(Path::new(&name)).as_ref() != Some(&name)
        {
            return Err(reader.unreadable());
        }

        Ok((name, Arc::new(Entry { bytes, chunks })))
    })?;

    reader.end()?;

    let many = listed.len();
    let entries: BTreeMap<_, _> = listed.into_iter().collect();

    if entries.len() == many {
        Ok((entries, begins))
    } else {
        Err(reader.unreadable())
    }
}

impl Pack {
    pub fn written(path: &Path, packed: &[Packing]) -> Result<u64> {
        Self::written_with(path, packed, &[])
    }

    pub fn written_with(path: &Path, packed: &[Packing], made: &[(&str, &[u8])]) -> Result<u64> {
        let all: Vec<(&str, Origin<'_>)> = packed
            .iter()
            .map(|Packing { name, from }| (name.as_str(), Origin::File(from)))
            .chain(
                made.iter()
                    .map(|(name, bytes)| (*name, Origin::Bytes(bytes))),
            )
            .collect();
        let mut entries = Vec::with_capacity(all.len());

        for (name, from) in &all {
            entries.push((*name, Entry::of(from)?));
        }

        let index = index_of(&entries);
        let bytes = index.len() as u64;

        if bytes > MOST_BYTES_OF_AN_INDEX {
            return Err(Error::TooLarge {
                path: path.to_owned(),
                bytes,
                most: MOST_BYTES_OF_AN_INDEX,
            });
        }

        entries_of(&index, 0)?;
        drop(index);

        let mut whole = 0;

        write_through(path, |file| {
            file.seek(SeekFrom::Start(BYTES_OF_A_HEADER as u64 + bytes))?;

            for ((_, from), (_, entry)) in all.iter().zip(&mut entries) {
                entry.write(from, file)?;
            }

            whole = file.stream_position()?;

            let index = index_of(&entries);

            file.rewind()?;
            file.write_all(&header_of(Kind::Pack, STEPS, &index))?;
            file.write_all(&index)
        })?;

        Ok(whole)
    }

    pub fn opened(path: &Path) -> Result<Self> {
        let reading = |source| Error::Reading {
            path: path.to_owned(),
            source,
        };
        let mut file = File::open(path).map_err(reading)?;

        let whole = file.metadata().map_err(reading)?.len();

        let mut beginning = vec![0; BYTES_OF_A_HEADER];

        file.read_exact(&mut beginning).map_err(reading)?;

        let (index, steps) = payload_of(path, &beginning, (Kind::Pack, STEPS), |bytes| {
            if bytes > MOST_BYTES_OF_AN_INDEX {
                return Err(Error::TooLarge {
                    path: path.to_owned(),
                    bytes,
                    most: MOST_BYTES_OF_AN_INDEX,
                });
            }

            let mut index = Vec::new();

            Read::by_ref(&mut file)
                .take(bytes)
                .read_to_end(&mut index)
                .map_err(reading)?;

            Ok(index)
        })?;
        let begins = BYTES_OF_A_HEADER as u64 + index.len() as u64;
        let index = steps.iter().try_fold(index, |index, step| step(index))?;

        let (entries, ends) = entries_of(&index, begins)?;

        if ends != whole {
            return Err(Error::Damaged {
                path: path.to_owned(),
            });
        }

        Ok(Self {
            path: path.to_owned(),
            entries,
        })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    pub fn bytes_of(&self, name: &str) -> Option<u64> {
        self.entries.get(name).map(|entry| entry.bytes)
    }

    pub fn stored_bytes_of(&self, name: &str) -> Option<u64> {
        self.entries.get(name).map(|entry| {
            entry
                .chunks
                .iter()
                .map(|chunk| u64::from(chunk.stored))
                .sum()
        })
    }

    pub fn digests_of(&self, name: &str) -> Option<Vec<[u8; 32]>> {
        self.entries
            .get(name)
            .map(|entry| entry.chunks.iter().map(|chunk| chunk.digest).collect())
    }

    pub fn file(&self, name: &str) -> io::Result<PackedFile> {
        let entry = self.entries.get(name).ok_or(io::ErrorKind::NotFound)?;

        Ok(PackedFile {
            file: File::open(&self.path)?,
            entry: Arc::clone(entry),
            at: 0,
            held: None,
            compressed: Vec::new(),
        })
    }
}

impl PackedFile {
    pub fn length(&self) -> u64 {
        self.entry.bytes
    }

    fn holds(&mut self, number: u64) -> io::Result<()> {
        if self.held.as_ref().is_some_and(|(held, _)| *held == number) {
            return Ok(());
        }

        let record = self.entry.chunks.get(number as usize).ok_or_else(damaged)?;
        let bytes = length_of(self.entry.bytes, number as usize);
        let mut chunk = self.held.take().map(|(_, chunk)| chunk).unwrap_or_default();

        chunk.resize(bytes as usize, 0);

        let stored = if record.stored == bytes {
            &mut chunk
        } else {
            self.compressed.resize(record.stored as usize, 0);

            &mut self.compressed
        };

        self.file.seek(SeekFrom::Start(record.begins))?;
        self.file.read_exact(stored)?;

        if blake3::hash(stored) != record.digest {
            return Err(damaged());
        }

        if record.stored < bytes
            && decompress_into(&self.compressed, &mut chunk).ok() != Some(bytes as usize)
        {
            return Err(damaged());
        }

        self.held = Some((number, chunk));

        Ok(())
    }
}

impl Read for PackedFile {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if self.at >= self.entry.bytes || into.is_empty() {
            return Ok(0);
        }

        self.holds(self.at / BYTES_OF_A_CHUNK)?;

        let from = (self.at % BYTES_OF_A_CHUNK) as usize;
        let Some((_, chunk)) = &self.held else {
            return Ok(0);
        };

        let count = into.len().min(chunk.len() - from);

        into[..count].copy_from_slice(&chunk[from..from + count]);
        self.at += count as u64;

        Ok(count)
    }
}

impl Seek for PackedFile {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(by) => self.entry.bytes.checked_add_signed(by),
            SeekFrom::Current(by) => self.at.checked_add_signed(by),
        };

        self.at = at.ok_or(io::ErrorKind::InvalidInput)?;

        Ok(self.at)
    }
}

#[cfg(test)]
mod tests {
    use lz4_flex::block::compress;

    use super::{BYTES_OF_A_CHUNK, BYTES_OF_A_DIGEST, Chunk, Entry, entries_of, index_of};

    #[test]
    fn a_chunk_that_says_it_holds_more_than_its_bytes_could_is_refused() {
        let whole = vec![0; BYTES_OF_A_CHUNK as usize];
        let smallest = compress(&whole).len() as u32;

        let is_taken = |stored: u32| {
            let entry = Entry {
                bytes: BYTES_OF_A_CHUNK,
                chunks: vec![Chunk {
                    begins: 0,
                    stored,
                    digest: [0; BYTES_OF_A_DIGEST],
                }],
            };

            entries_of(&index_of(&[("zeros", entry)]), 0).is_ok()
        };

        assert!(is_taken(smallest));
        assert!(!is_taken(smallest - 16));
        assert!(!is_taken(1));
    }
}
