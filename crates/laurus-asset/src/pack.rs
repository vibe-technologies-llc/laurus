mod laying;
#[cfg(test)]
pub mod sealing;
mod since;

use std::{
    borrow::Cow,
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    ops::Range,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use lz4_flex::block::{compress, decompress_into};
pub use since::Moved;

use crate::{
    error::{Error, Result},
    files,
    packed::{Reader, Writer},
    stored::{BYTES_OF_A_HEADER, Header, Kind, Step, header_of, payload_of, write_through},
};

const BYTES_OF_A_CHUNK: u64 = 1 << 20;
const BYTES_OF_A_DIGEST: usize = 32;
const MOST_ONE_BYTE_DECOMPRESSES_TO: u64 = 255;
const MOST_BYTES_OF_AN_INDEX: u64 = 256 << 20;
const STEPS: &[Step] = &[with_stored_lengths, with_places];
const INDEX_AT_THE_END_SINCE: u32 = 3;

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
    holes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Kept,
    Anew,
}

#[derive(Debug)]
pub enum Earlier {
    Missing,
    PassedOver(Error),
    Compared(Moved),
}

#[derive(Debug)]
pub struct Written {
    pub bytes: u64,
    pub earlier: Earlier,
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

fn as_stored(chunk: &[u8]) -> Cow<'_, [u8]> {
    let compressed = compress(chunk);

    if compressed.len() < chunk.len() {
        Cow::Owned(compressed)
    } else {
        Cow::Borrowed(chunk)
    }
}

impl Entry {
    fn of(from: &Origin<'_>) -> Result<Self> {
        let reading = from.reading();
        let mut chunks = Vec::new();

        let bytes = each_chunk(from.opened().map_err(&reading)?, |chunk| {
            let stored = as_stored(chunk);

            chunks.push(Chunk {
                begins: 0,
                stored: stored.len() as u32,
                digest: *blake3::hash(&stored).as_bytes(),
            });

            Ok(())
        })
        .map_err(reading)?;

        Ok(Self { bytes, chunks })
    }

    fn write(&self, from: &Origin<'_>, file: &mut File) -> io::Result<()> {
        let mut chunks = self.chunks.iter();

        let bytes = each_chunk(from.opened()?, |chunk| {
            let record = chunks.next().ok_or_else(damaged)?;
            let stored = as_stored(chunk);

            if blake3::hash(&stored) != record.digest {
                return Err(damaged());
            }

            file.seek(SeekFrom::Start(record.begins))?;
            file.write_all(&stored)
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
            index.long(chunk.begins - BYTES_OF_A_HEADER as u64);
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

    let mut index = Writer::default();

    index.each(&entries, |index, (name, entry)| {
        index.bytes(name.as_bytes());
        index.long(entry.bytes);
        index.each(&entry.chunks, |index, chunk| {
            index.number(chunk.stored);
            index.fixed(&chunk.digest);
        });
    });

    Ok(index.done())
}

fn with_places(index: Vec<u8>) -> Result<Vec<u8>> {
    let mut reader = Reader::new(Kind::Pack, &index);
    let mut begins = BYTES_OF_A_HEADER as u64;

    let entries = reader.each(|reader| {
        let name = std::str::from_utf8(reader.bytes()?).map_err(|_| reader.unreadable())?;
        let bytes = reader.long()?;

        let chunks = reader.each(|reader| {
            let chunk = Chunk {
                begins,
                stored: reader.number()?,
                digest: reader.array()?,
            };

            begins = begins
                .checked_add(u64::from(chunk.stored))
                .ok_or_else(|| reader.unreadable())?;

            Ok(chunk)
        })?;

        Ok((name, Entry { bytes, chunks }))
    })?;

    reader.end()?;

    Ok(index_of(&entries))
}

struct Listed {
    entries: BTreeMap<String, Arc<Entry>>,
    holes: Option<u64>,
}

fn holes_between(entries: &BTreeMap<String, Arc<Entry>>, data: Range<u64>) -> Option<u64> {
    let mut taken: Vec<(u64, u64)> = entries
        .values()
        .flat_map(|entry| &entry.chunks)
        .map(|chunk| (chunk.begins, u64::from(chunk.stored)))
        .collect();

    taken.sort_unstable();

    let mut end = data.start;
    let mut holes = 0;

    for (begins, bytes) in taken {
        holes += begins.checked_sub(end)?;
        end = begins.checked_add(bytes)?;
    }

    (end == data.end).then_some(holes)
}

fn entries_of(index: &[u8], data: Range<u64>) -> Result<Listed> {
    let mut reader = Reader::new(Kind::Pack, index);

    let listed = reader.each(|reader| {
        let name = String::from_utf8(reader.bytes()?.to_vec()).map_err(|_| reader.unreadable())?;
        let bytes = reader.long()?;
        let mut number = 0;

        let chunks = reader.each(|reader| {
            let begins = data
                .start
                .checked_add(reader.long()?)
                .ok_or_else(|| reader.unreadable())?;
            let stored = reader.number()?;
            let length = length_of(bytes, number);

            if stored == 0
                || stored > length
                || u64::from(stored) * MOST_ONE_BYTE_DECOMPRESSES_TO < u64::from(length)
            {
                return Err(reader.unreadable());
            }

            number += 1;

            Ok(Chunk {
                begins,
                stored,
                digest: reader.array()?,
            })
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
        let holes = holes_between(&entries, data);

        Ok(Listed { entries, holes })
    } else {
        Err(reader.unreadable())
    }
}

fn origins_of<'a>(
    packed: &'a [Packing],
    made: &[(&'a str, &'a [u8])],
) -> Vec<(&'a str, Origin<'a>)> {
    packed
        .iter()
        .map(|Packing { name, from }| (name.as_str(), Origin::File(from)))
        .chain(
            made.iter()
                .map(|&(name, bytes)| (name, Origin::Bytes(bytes))),
        )
        .collect()
}

fn measured<'a>(all: &[(&'a str, Origin<'_>)]) -> Result<Vec<(&'a str, Entry)>> {
    all.iter()
        .map(|(name, from)| Ok((*name, Entry::of(from)?)))
        .collect()
}

fn checked(path: &Path, entries: &mut [(&str, Entry)]) -> Result<()> {
    let end = laying::anew(entries);
    let index = index_of(entries);
    let bytes = index.len() as u64;

    if bytes > MOST_BYTES_OF_AN_INDEX {
        return Err(Error::TooLarge {
            path: path.to_owned(),
            bytes,
            most: MOST_BYTES_OF_AN_INDEX,
        });
    }

    entries_of(&index, BYTES_OF_A_HEADER as u64..end)?;

    Ok(())
}

fn written_at(
    path: &Path,
    all: &[(&str, Origin<'_>)],
    entries: &[(&str, Entry)],
    end: u64,
) -> Result<u64> {
    let index = index_of(entries);

    write_through(path, |file| {
        for ((_, from), (_, entry)) in all.iter().zip(entries) {
            entry.write(from, file)?;
        }

        file.seek(SeekFrom::Start(end))?;
        file.write_all(&index)?;
        file.rewind()?;
        file.write_all(&header_of(Kind::Pack, STEPS, &index))
    })?;

    Ok(end + index.len() as u64)
}

fn left_at(path: &Path) -> Option<Result<(Pack, File)>> {
    let reading = |source| Error::Reading {
        path: path.to_owned(),
        source,
    };

    match fs::metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => Some(Err(reading(error))),

        Ok(metadata) if !metadata.is_file() => Some(Err(Error::NotStored {
            path: path.to_owned(),
        })),

        Ok(_) => {
            Some(Pack::opened(path).and_then(|pack| Ok((pack, File::open(path).map_err(reading)?))))
        }
    }
}

impl Pack {
    pub fn written(path: &Path, packed: &[Packing]) -> Result<u64> {
        Self::written_with(path, packed, &[])
    }

    pub fn written_with(path: &Path, packed: &[Packing], made: &[(&str, &[u8])]) -> Result<u64> {
        let all = origins_of(packed, made);
        let mut entries = measured(&all)?;

        checked(path, &mut entries)?;

        let end = laying::anew(&mut entries);

        written_at(path, &all, &entries, end)
    }

    pub fn written_after(path: &Path, packed: &[Packing], layout: Layout) -> Result<Written> {
        let all = origins_of(packed, &[]);
        let mut entries = measured(&all)?;

        checked(path, &mut entries)?;

        let left = left_at(path);

        let end = match (&left, layout) {
            (Some(Ok((pack, _))), Layout::Kept) => laying::over(&mut entries, pack),

            _ => laying::anew(&mut entries),
        };

        let bytes = written_at(path, &all, &entries, end)?;

        let earlier = match left {
            None => Earlier::Missing,
            Some(Err(error)) => Earlier::PassedOver(error),

            Some(Ok((_, mut was))) => {
                let reading = |source| Error::Reading {
                    path: path.to_owned(),
                    source,
                };
                let mut is = File::open(path).map_err(reading)?;

                match Moved::between(&mut was, &mut is) {
                    Ok(moved) => Earlier::Compared(moved),
                    Err(source) => Earlier::PassedOver(reading(source)),
                }
            }
        };

        Ok(Written { bytes, earlier })
    }

    pub fn opened(path: &Path) -> Result<Self> {
        let reading = |source| Error::Reading {
            path: path.to_owned(),
            source,
        };
        let damaged = || Error::Damaged {
            path: path.to_owned(),
        };
        let mut file = File::open(path).map_err(reading)?;

        let whole = file.metadata().map_err(reading)?.len();

        let mut beginning = vec![0; BYTES_OF_A_HEADER];

        file.read_exact(&mut beginning).map_err(reading)?;

        let at_the_end =
            Header::read(&beginning).is_some_and(|header| header.version >= INDEX_AT_THE_END_SINCE);

        let (index, steps) = payload_of(path, &beginning, (Kind::Pack, STEPS), |bytes| {
            if bytes > MOST_BYTES_OF_AN_INDEX {
                return Err(Error::TooLarge {
                    path: path.to_owned(),
                    bytes,
                    most: MOST_BYTES_OF_AN_INDEX,
                });
            }

            if at_the_end {
                let begins = whole.checked_sub(bytes).ok_or_else(damaged)?;

                file.seek(SeekFrom::Start(begins)).map_err(reading)?;
            }

            let mut index = Vec::new();

            Read::by_ref(&mut file)
                .take(bytes)
                .read_to_end(&mut index)
                .map_err(reading)?;

            Ok(index)
        })?;

        let after_the_header = BYTES_OF_A_HEADER as u64;
        let data = if at_the_end {
            let ends = whole.checked_sub(index.len() as u64).ok_or_else(damaged)?;

            after_the_header..ends
        } else {
            after_the_header + index.len() as u64..whole
        };
        let index = steps.iter().try_fold(index, |index, step| step(index))?;

        if data.start > data.end {
            return Err(damaged());
        }

        let Listed { entries, holes } = entries_of(&index, data)?;
        let holes = holes.ok_or_else(damaged)?;

        Ok(Self {
            path: path.to_owned(),
            entries,
            holes,
        })
    }

    pub const fn bytes_in_holes(&self) -> u64 {
        self.holes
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

    pub fn digest_of_all(&self, counts: impl Fn(&str) -> bool) -> Option<[u8; 32]> {
        let mut counted = self
            .entries
            .iter()
            .filter(|(name, _)| counts(name))
            .peekable();

        counted.peek()?;

        let mut hasher = blake3::Hasher::new();

        for (name, entry) in counted {
            hasher.update(&(name.len() as u64).to_le_bytes());
            hasher.update(name.as_bytes());
            hasher.update(&entry.bytes.to_le_bytes());

            for chunk in &entry.chunks {
                hasher.update(&chunk.digest);
            }
        }

        Some(*hasher.finalize().as_bytes())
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
    use std::{env, fs, process};

    use lz4_flex::block::compress;

    use super::{
        BYTES_OF_A_CHUNK, BYTES_OF_A_DIGEST, Chunk, Entry, Layout, Pack, Packing, entries_of,
        index_of, laying::anew, measured, origins_of, written_at,
    };
    use crate::{error::Error, stored::BYTES_OF_A_HEADER};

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

            let mut entries = [("zeros", entry)];

            let end = anew(&mut entries);

            entries_of(&index_of(&entries), BYTES_OF_A_HEADER as u64..end).is_ok()
        };

        assert!(is_taken(smallest));
        assert!(!is_taken(smallest - 16));
        assert!(!is_taken(1));
    }

    #[test]
    fn chunks_that_lie_over_one_another_or_past_the_data_are_refused() {
        let at = |begins: u64| {
            let chunk = |begins| Chunk {
                begins,
                stored: 8,
                digest: [0; BYTES_OF_A_DIGEST],
            };
            let entry = |begins| Entry {
                bytes: 8,
                chunks: vec![chunk(begins)],
            };
            let header = BYTES_OF_A_HEADER as u64;

            let index = index_of(&[("one", entry(header)), ("two", entry(header + begins))]);

            entries_of(&index, header..header + 20)
                .expect("an index")
                .holes
        };

        assert_eq!(at(12), Some(4));
        assert_eq!(at(7), None);
        assert_eq!(at(13), None);
        assert_eq!(at(11), None);
    }

    #[test]
    fn an_export_that_stops_half_way_leaves_the_last_one_whole() {
        let folder = env::temp_dir().join(format!("laurus-pack-stopped-{}", process::id()));
        let path = folder.join("game.laurus");
        let source = folder.join("file.bin");
        let packed = [Packing {
            name: "file.bin".to_owned(),
            from: source.clone(),
        }];

        fs::create_dir_all(&folder).expect("a folder");
        fs::write(&source, b"the first").expect("a file");
        Pack::written_after(&path, &packed, Layout::Kept).expect("the first export");

        let whole = fs::read(&path).expect("a pack");
        let all = origins_of(&packed, &[]);
        let mut entries = measured(&all).expect("measured");

        let end = anew(&mut entries);

        fs::write(&source, b"changed beneath it").expect("a file");

        assert!(matches!(
            written_at(&path, &all, &entries, end),
            Err(Error::Writing { .. })
        ));
        assert_eq!(fs::read(&path).expect("a pack"), whole);
        assert_eq!(fs::read_dir(&folder).expect("a folder").count(), 2);

        fs::remove_dir_all(&folder).ok();
    }
}
