use std::{
    fs::{self, File},
    io::{self, Write as _},
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU64, Ordering},
};

use crate::error::{Error, Result};

const MAGIC: [u8; 8] = *b"LAURUS\r\n";
const BYTES_OF_A_DIGEST: usize = 32;
const BYTES_OF_A_HEADER: usize = MAGIC.len() + 4 + 4 + 8 + BYTES_OF_A_DIGEST;
const MOST_BYTES: u64 = 8 << 30;

pub type Step = fn(Vec<u8>) -> Result<Vec<u8>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Texture,
    Model,
}

impl Kind {
    const ALL: [Self; 2] = [Self::Texture, Self::Model];

    const fn tag(self) -> [u8; 4] {
        match self {
            Self::Texture => *b"TEXT",
            Self::Model => *b"MODL",
        }
    }
}

struct Header {
    kind: Kind,
    version: u32,
    bytes: u64,
    digest: [u8; BYTES_OF_A_DIGEST],
}

impl Header {
    fn written(&self) -> Vec<u8> {
        let mut header = Vec::with_capacity(BYTES_OF_A_HEADER);

        header.extend_from_slice(&MAGIC);
        header.extend_from_slice(&self.kind.tag());
        header.extend_from_slice(&self.version.to_le_bytes());
        header.extend_from_slice(&self.bytes.to_le_bytes());
        header.extend_from_slice(&self.digest);

        header
    }

    fn read(bytes: &[u8]) -> Option<Self> {
        let rest = bytes.strip_prefix(&MAGIC)?;
        let (tag, rest) = rest.split_first_chunk::<4>()?;
        let (version, rest) = rest.split_first_chunk::<4>()?;
        let (length, rest) = rest.split_first_chunk::<8>()?;
        let digest = rest.first_chunk::<BYTES_OF_A_DIGEST>()?;

        Some(Self {
            kind: Kind::ALL.into_iter().find(|kind| kind.tag() == *tag)?,
            version: u32::from_le_bytes(*version),
            bytes: u64::from_le_bytes(*length),
            digest: *digest,
        })
    }
}

pub fn read_whole(path: &Path, most: u64) -> Result<Vec<u8>> {
    let reading = |source| Error::Reading {
        path: path.to_owned(),
        source,
    };
    let bytes = fs::metadata(path).map_err(reading)?.len();

    if bytes > most {
        return Err(Error::TooLarge {
            path: path.to_owned(),
            bytes,
            most,
        });
    }

    fs::read(path).map_err(reading)
}

fn beside(path: &Path) -> PathBuf {
    static WRITTEN: AtomicU64 = AtomicU64::new(0);

    let mut name = path.file_name().unwrap_or_default().to_owned();

    name.push(format!(
        ".{}-{}.part",
        process::id(),
        WRITTEN.fetch_add(1, Ordering::Relaxed)
    ));

    path.with_file_name(name)
}

fn synced(path: &Path, parts: &[&[u8]]) -> io::Result<()> {
    let mut file = File::create_new(path)?;

    for part in parts {
        file.write_all(part)?;
    }

    file.sync_all()
}

pub fn write_whole(path: &Path, parts: &[&[u8]]) -> Result<()> {
    let writing = |source| Error::Writing {
        path: path.to_owned(),
        source,
    };
    let unfinished = beside(path);
    let folder = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or(Path::new("."));

    fs::create_dir_all(folder).map_err(writing)?;

    let written = synced(&unfinished, parts).and_then(|()| fs::rename(&unfinished, path));

    if written.is_err() {
        fs::remove_file(&unfinished).ok();
    }

    written.map_err(writing)?;

    File::open(folder)
        .and_then(|folder| folder.sync_all())
        .map_err(writing)
}

pub fn write_stored(path: &Path, kind: Kind, steps: &[Step], payload: &[u8]) -> Result<()> {
    let header = Header {
        kind,
        version: version_after(steps),
        bytes: payload.len() as u64,
        digest: *blake3::hash(payload).as_bytes(),
    };

    write_whole(path, &[&header.written(), payload])
}

fn version_after(steps: &[Step]) -> u32 {
    u32::try_from(steps.len())
        .unwrap_or(u32::MAX)
        .saturating_add(1)
}

pub fn read_stored(path: &Path, kind: Kind, steps: &[Step]) -> Result<Vec<u8>> {
    let mut bytes = read_whole(path, MOST_BYTES)?;

    let header = Header::read(&bytes).ok_or_else(|| Error::NotStored {
        path: path.to_owned(),
    })?;
    let known = version_after(steps);

    if header.kind != kind {
        return Err(Error::OfAnotherKind {
            path: path.to_owned(),
            held: header.kind,
            wanted: kind,
        });
    }

    if header.version > known {
        return Err(Error::FromTheFuture {
            path: path.to_owned(),
            held: header.version,
            known,
        });
    }

    let payload = bytes.split_off(BYTES_OF_A_HEADER);

    if header.version == 0
        || header.bytes != payload.len() as u64
        || blake3::hash(&payload) != header.digest
    {
        return Err(Error::Damaged {
            path: path.to_owned(),
        });
    }

    steps
        .iter()
        .skip(header.version as usize - 1)
        .try_fold(payload, |payload, step| step(payload))
}
