use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use parking_lot::Mutex;

use crate::{
    error::Result,
    pack::{Pack, PackedFile, name_within},
};

pub const PACKED: &str = "laurus";

static OPENED: Mutex<BTreeMap<PathBuf, Arc<Pack>>> = Mutex::new(BTreeMap::new());

pub enum Opened {
    Loose(File),
    Packed(PackedFile),
}

struct Within {
    pack: Arc<Pack>,
    name: String,
}

pub fn pack_around(path: &Path) -> Option<&Path> {
    path.ancestors().find(|above| {
        above
            .extension()
            .is_some_and(|extension| extension == PACKED)
            && above.is_file()
    })
}

fn pack_at(path: &Path) -> Result<Arc<Pack>> {
    if let Some(pack) = OPENED.lock().get(path) {
        return Ok(Arc::clone(pack));
    }

    let pack = Arc::new(Pack::opened(path)?);

    OPENED.lock().insert(path.to_owned(), Arc::clone(&pack));

    Ok(pack)
}

fn within_a_pack(path: &Path) -> io::Result<Option<Within>> {
    let Some(around) = pack_around(path) else {
        return Ok(None);
    };
    let Some(name) = path.strip_prefix(around).ok().and_then(name_within) else {
        return Ok(None);
    };

    Ok(Some(Within {
        pack: pack_at(around).map_err(io::Error::other)?,
        name,
    }))
}

pub fn is_file(path: &Path) -> bool {
    match within_a_pack(path) {
        Ok(Some(Within { pack, name })) => pack.bytes_of(&name).is_some(),
        Ok(None) => path.is_file(),

        Err(error) => {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                path = %path.display(),
                "a pack could not be opened"
            );

            false
        }
    }
}

pub fn bytes_of(path: &Path) -> io::Result<u64> {
    match within_a_pack(path)? {
        Some(Within { pack, name }) => pack
            .bytes_of(&name)
            .ok_or_else(|| io::ErrorKind::NotFound.into()),

        None => Ok(fs::metadata(path)?.len()),
    }
}

pub fn when_written(path: &Path) -> Option<SystemTime> {
    if pack_around(path).is_some() {
        return None;
    }

    fs::metadata(path).ok()?.modified().ok()
}

pub fn opened(path: &Path) -> io::Result<Opened> {
    match within_a_pack(path)? {
        Some(Within { pack, name }) => pack.file(&name).map(Opened::Packed),
        None => File::open(path).map(Opened::Loose),
    }
}

pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    whole(opened(path)?)
}

pub fn whole(mut file: Opened) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(usize::try_from(file.length()?).unwrap_or(0));

    file.read_to_end(&mut bytes)?;

    Ok(bytes)
}

pub fn read_to_string(path: &Path) -> io::Result<String> {
    String::from_utf8(read(path)?).map_err(|_| io::ErrorKind::InvalidData.into())
}

impl Opened {
    pub fn length(&self) -> io::Result<u64> {
        match self {
            Self::Loose(file) => Ok(file.metadata()?.len()),
            Self::Packed(file) => Ok(file.length()),
        }
    }
}

impl Read for Opened {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Loose(file) => file.read(into),
            Self::Packed(file) => file.read(into),
        }
    }
}

impl Seek for Opened {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        match self {
            Self::Loose(file) => file.seek(to),
            Self::Packed(file) => file.seek(to),
        }
    }
}
