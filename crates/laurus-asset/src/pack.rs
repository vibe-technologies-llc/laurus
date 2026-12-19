use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use crate::{
    error::{Error, Result},
    files,
    packed::{Reader, Writer},
    stored::{BYTES_OF_A_HEADER, Kind, Step, header_of, payload_of, write_through},
};

const BYTES_OF_A_CHUNK: u64 = 1 << 20;
const BYTES_OF_A_DIGEST: usize = 32;
const MOST_BYTES_OF_AN_INDEX: u64 = 256 << 20;
const STEPS: &[Step] = &[];

type Digest = [u8; BYTES_OF_A_DIGEST];

#[derive(Debug, PartialEq, Eq)]
struct Entry {
    begins: u64,
    bytes: u64,
    digests: Vec<Digest>,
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

pub struct PackedFile {
    file: File,
    entry: Arc<Entry>,
    at: u64,
    held: Option<(u64, Vec<u8>)>,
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

impl Entry {
    fn of(begins: u64, from: &Path) -> Result<Self> {
        let reading = |source| Error::Reading {
            path: from.to_owned(),
            source,
        };

        let mut digests = Vec::new();

        let bytes = files::opened(from)
            .and_then(|file| {
                each_chunk(file, |chunk| {
                    digests.push(*blake3::hash(chunk).as_bytes());

                    Ok(())
                })
            })
            .map_err(reading)?;

        Ok(Self {
            begins,
            bytes,
            digests,
        })
    }
}

fn index_of(entries: &[(&str, Entry)]) -> Vec<u8> {
    let mut index = Writer::default();

    index.each(entries, |index, (name, entry)| {
        index.bytes(name.as_bytes());
        index.long(entry.bytes);
        index.bytes(entry.digests.as_flattened());
    });

    index.done()
}

fn entries_of(index: &[u8]) -> Result<BTreeMap<String, Arc<Entry>>> {
    let mut reader = Reader::new(Kind::Pack, index);
    let mut begins = BYTES_OF_A_HEADER as u64 + index.len() as u64;

    let listed = reader.each(|reader| {
        let name = String::from_utf8(reader.bytes()?.to_vec()).map_err(|_| reader.unreadable())?;
        let bytes = reader.long()?;
        let (digests, rest) = reader.bytes()?.as_chunks::<BYTES_OF_A_DIGEST>();

        let is_whole = rest.is_empty()
            && digests.len() as u64 == chunks_in(bytes)
            && name_within(Path::new(&name)).as_ref() == Some(&name);

        if !is_whole {
            return Err(reader.unreadable());
        }

        let entry = Entry {
            begins,
            bytes,
            digests: digests.to_vec(),
        };

        begins = begins
            .checked_add(bytes)
            .ok_or_else(|| reader.unreadable())?;

        Ok((name, Arc::new(entry)))
    })?;

    reader.end()?;

    let many = listed.len();
    let entries: BTreeMap<_, _> = listed.into_iter().collect();

    if entries.len() == many {
        Ok(entries)
    } else {
        Err(reader.unreadable())
    }
}

impl Pack {
    pub fn written(path: &Path, packed: &[Packing]) -> Result<u64> {
        let mut begins = 0;
        let mut entries = Vec::with_capacity(packed.len());

        for Packing { name, from } in packed {
            let entry = Entry::of(begins, from)?;

            begins += entry.bytes;
            entries.push((name.as_str(), entry));
        }

        let index = index_of(&entries);

        entries_of(&index)?;

        write_through(path, |file| {
            file.write_all(&header_of(Kind::Pack, STEPS, &index))?;
            file.write_all(&index)?;

            for (Packing { from, .. }, (_, entry)) in packed.iter().zip(&entries) {
                let mut digests = entry.digests.iter();

                let bytes = each_chunk(files::opened(from)?, |chunk| {
                    if digests.next() != Some(blake3::hash(chunk).as_bytes()) {
                        return Err(damaged());
                    }

                    file.write_all(chunk)
                })?;

                if bytes != entry.bytes {
                    return Err(damaged());
                }
            }

            Ok(())
        })?;

        Ok(BYTES_OF_A_HEADER as u64 + index.len() as u64 + begins)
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
        let index = steps.iter().try_fold(index, |index, step| step(index))?;

        let entries = entries_of(&index)?;
        let ends = entries
            .values()
            .map(|entry| entry.begins + entry.bytes)
            .max()
            .unwrap_or(BYTES_OF_A_HEADER as u64 + index.len() as u64);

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

    pub fn file(&self, name: &str) -> io::Result<PackedFile> {
        let entry = self.entries.get(name).ok_or(io::ErrorKind::NotFound)?;

        Ok(PackedFile {
            file: File::open(&self.path)?,
            entry: Arc::clone(entry),
            at: 0,
            held: None,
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

        let within = number * BYTES_OF_A_CHUNK;
        let bytes = (self.entry.bytes - within).min(BYTES_OF_A_CHUNK);

        let mut chunk = self.held.take().map(|(_, chunk)| chunk).unwrap_or_default();

        chunk.resize(bytes as usize, 0);
        self.file
            .seek(SeekFrom::Start(self.entry.begins + within))?;
        self.file.read_exact(&mut chunk)?;

        if self.entry.digests.get(number as usize) != Some(blake3::hash(&chunk).as_bytes()) {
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
