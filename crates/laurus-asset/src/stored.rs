use std::{
    fs::{self, File},
    io::{self, Read as _, Seek as _, SeekFrom, Write as _},
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU64, Ordering},
};

use crate::{
    error::{Error, Result},
    files,
};

const MAGIC: [u8; 8] = *b"LAURUS\r\n";
const BYTES_OF_A_DIGEST: usize = 32;
pub const UNFINISHED: &str = ".part";
pub const BYTES_OF_A_HEADER: usize = MAGIC.len() + 4 + 4 + 8 + BYTES_OF_A_DIGEST;
const MOST_BYTES: u64 = 8 << 30;
const BYTES_HASHED_AT_ONCE: usize = 128 << 10;

pub type Step = fn(Vec<u8>) -> Result<Vec<u8>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Texture,
    Model,
    Pack,
    Portrait,
    Panorama,
    Worked,
    Sound,
    Note,
}

impl Kind {
    const ALL: [Self; 8] = [
        Self::Texture,
        Self::Model,
        Self::Pack,
        Self::Portrait,
        Self::Panorama,
        Self::Worked,
        Self::Sound,
        Self::Note,
    ];

    const fn tag(self) -> [u8; 4] {
        match self {
            Self::Texture => *b"TEXT",
            Self::Model => *b"MODL",
            Self::Pack => *b"PACK",
            Self::Portrait => *b"PORT",
            Self::Panorama => *b"PANO",
            Self::Worked => *b"WORK",
            Self::Sound => *b"SOND",
            Self::Note => *b"NOTE",
        }
    }
}

pub struct Header {
    pub kind: Kind,
    pub version: u32,
    pub bytes: u64,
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

    pub fn read(bytes: &[u8]) -> Option<Self> {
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
    let bytes = files::bytes_of(path).map_err(reading)?;

    if bytes > most {
        return Err(Error::TooLarge {
            path: path.to_owned(),
            bytes,
            most,
        });
    }

    files::read(path).map_err(reading)
}

fn beside(path: &Path) -> PathBuf {
    static WRITTEN: AtomicU64 = AtomicU64::new(0);

    let mut name = path.file_name().unwrap_or_default().to_owned();

    name.push(format!(
        ".{}-{}{UNFINISHED}",
        process::id(),
        WRITTEN.fetch_add(1, Ordering::Relaxed)
    ));

    path.with_file_name(name)
}

fn folder_of(path: &Path) -> &Path {
    path.parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

fn synced(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let mut file = File::create_new(path)?;

    write(&mut file)?;
    file.sync_all()
}

pub fn write_whole(path: &Path, parts: &[&[u8]]) -> Result<()> {
    write_through(path, |file| {
        for part in parts {
            file.write_all(part)?;
        }

        Ok(())
    })
}

pub fn write_through(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> Result<()> {
    let writing = |source| Error::Writing {
        path: path.to_owned(),
        source,
    };
    let unfinished = beside(path);
    let folder = folder_of(path);

    fs::create_dir_all(folder).map_err(writing)?;

    let written = synced(&unfinished, write).and_then(|()| fs::rename(&unfinished, path));

    if written.is_err() {
        fs::remove_file(&unfinished).ok();
    }

    written.map_err(writing)?;

    File::open(folder)
        .and_then(|folder| folder.sync_all())
        .map_err(writing)
}

pub fn write_a_folder_through(
    path: &Path,
    write: impl FnOnce(&Path) -> io::Result<()>,
) -> Result<()> {
    let writing = |source| Error::Writing {
        path: path.to_owned(),
        source,
    };
    let unfinished = beside(path);

    let written = fs::create_dir_all(&unfinished)
        .and_then(|()| write(&unfinished))
        .and_then(|()| fs::rename(&unfinished, path));

    if written.is_err() {
        fs::remove_dir_all(&unfinished).ok();
    }

    written.map_err(writing)?;

    File::open(folder_of(path))
        .and_then(|folder| folder.sync_all())
        .map_err(writing)
}

fn header_of_parts(kind: Kind, steps: &[Step], payload: &[&[u8]]) -> Vec<u8> {
    let mut digest = blake3::Hasher::new();

    for part in payload {
        digest.update(part);
    }

    Header {
        kind,
        version: version_after(steps),
        bytes: payload.iter().map(|part| part.len() as u64).sum(),
        digest: *digest.finalize().as_bytes(),
    }
    .written()
}

pub fn header_of(kind: Kind, steps: &[Step], payload: &[u8]) -> Vec<u8> {
    header_of_parts(kind, steps, &[payload])
}

pub fn stored_parts(kind: Kind, steps: &[Step], payload: &[&[u8]]) -> Vec<u8> {
    let header = header_of_parts(kind, steps, payload);

    [&[&header[..]], payload].concat().concat()
}

pub fn write_stored(path: &Path, kind: Kind, steps: &[Step], payload: &[u8]) -> Result<()> {
    write_stored_parts(path, kind, steps, &[payload])
}

pub fn write_stored_parts(
    path: &Path,
    kind: Kind,
    steps: &[Step],
    payload: &[&[u8]],
) -> Result<()> {
    let header = header_of_parts(kind, steps, payload);

    write_whole(path, &[&[&header[..]], payload].concat())
}

pub fn write_stored_later(
    file: &mut File,
    kind: Kind,
    steps: &[Step],
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    file.write_all(&[0; BYTES_OF_A_HEADER])?;
    write(file)?;
    file.seek(SeekFrom::Start(BYTES_OF_A_HEADER as u64))?;

    let mut hasher = blake3::Hasher::new();
    let mut read = vec![0; BYTES_HASHED_AT_ONCE];
    let mut bytes = 0;

    loop {
        let more = file.read(&mut read)?;

        if more == 0 {
            break;
        }

        hasher.update(&read[..more]);
        bytes += more as u64;
    }

    let header = Header {
        kind,
        version: version_after(steps),
        bytes,
        digest: *hasher.finalize().as_bytes(),
    };

    file.seek(SeekFrom::Start(0))?;
    file.write_all(&header.written())
}

pub fn version_after(steps: &[Step]) -> u32 {
    u32::try_from(steps.len())
        .unwrap_or(u32::MAX)
        .saturating_add(1)
}

pub fn payload_of<'a>(
    path: &Path,
    beginning: &[u8],
    (kind, steps): (Kind, &'a [Step]),
    rest: impl FnOnce(u64) -> Result<Vec<u8>>,
) -> Result<(Vec<u8>, &'a [Step])> {
    let header = Header::read(beginning).ok_or_else(|| Error::NotStored {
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

    let payload = rest(header.bytes)?;

    if header.version == 0
        || header.bytes != payload.len() as u64
        || blake3::hash(&payload) != header.digest
    {
        return Err(Error::Damaged {
            path: path.to_owned(),
        });
    }

    Ok((payload, &steps[header.version as usize - 1..]))
}

pub fn read_stored_bytes(
    path: &Path,
    mut bytes: Vec<u8>,
    kind: Kind,
    steps: &[Step],
) -> Result<Vec<u8>> {
    let rest = bytes.split_off(bytes.len().min(BYTES_OF_A_HEADER));
    let (payload, steps) = payload_of(path, &bytes, (kind, steps), |_| Ok(rest))?;

    steps
        .iter()
        .try_fold(payload, |payload, step| step(payload))
}

pub fn read_stored(path: &Path, kind: Kind, steps: &[Step]) -> Result<Vec<u8>> {
    read_stored_bytes(path, read_whole(path, MOST_BYTES)?, kind, steps)
}
