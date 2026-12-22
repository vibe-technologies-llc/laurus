use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{ErrorKind, Read as _, Write as _},
    path::Path,
};

use md5::{Digest as _, Md5};

use crate::{
    Form, Holds, MOST_BYTES_OF_AN_ASSET, Part, Stop,
    error::{Error, Result},
    names::within_a_folder,
    staging::{Going, Standing, writing},
};

const BYTES_AT_A_TIME: usize = 1 << 20;
const MOST_FILES: usize = 256;

pub type Digests = BTreeMap<String, String>;

fn in_hex(digest: Md5) -> String {
    digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn read_through(
    path: &Path,
    stop: &Stop,
    mut takes: impl FnMut(&[u8]) -> Result<()>,
) -> Result<String> {
    let reading = |source| Error::Reading {
        path: path.to_owned(),
        source,
    };
    let about = fs::symlink_metadata(path).map_err(reading)?;

    if !about.is_file() || about.len() > MOST_BYTES_OF_AN_ASSET {
        return Err(reading(ErrorKind::InvalidInput.into()));
    }

    let mut file = File::open(path)
        .map_err(reading)?
        .take(MOST_BYTES_OF_AN_ASSET);
    let mut bytes = vec![0; BYTES_AT_A_TIME];
    let mut digest = Md5::new();

    loop {
        stop.unless_asked()?;

        let read = match file.read(&mut bytes) {
            Ok(0) => return Ok(in_hex(digest)),
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            read => read.map_err(reading)?,
        };

        digest.update(&bytes[..read]);
        takes(&bytes[..read])?;
    }
}

fn takes_the_digests_in(
    folder: &Path,
    under: &str,
    stop: &Stop,
    digests: &mut Digests,
) -> Result<()> {
    let reading = |source| Error::Reading {
        path: folder.to_owned(),
        source,
    };

    for entry in fs::read_dir(folder).map_err(reading)? {
        let entry = entry.map_err(reading)?;
        let named = format!("{under}{}", entry.file_name().to_string_lossy());

        within_a_folder(&named)?;

        if entry.file_type().map_err(reading)?.is_dir() {
            takes_the_digests_in(&entry.path(), &format!("{named}/"), stop, digests)?;
        } else {
            let digest = read_through(&entry.path(), stop, |_| Ok(()))?;

            digests.insert(named, digest);
        }

        if digests.len() > MOST_FILES {
            return Err(Error::TooManyFiles {
                folder: folder.to_owned(),
            });
        }
    }

    Ok(())
}

pub fn digests_in(folder: &Path, stop: &Stop) -> Result<Digests> {
    let mut digests = Digests::new();

    takes_the_digests_in(folder, "", stop, &mut digests)?;

    Ok(digests)
}

pub fn standing_as_in(
    from: &Path,
    files: &Digests,
    into: &Path,
    going: &Going,
) -> Result<Standing> {
    let standing = Standing::beside(into)?;

    if files.len() > MOST_FILES {
        return Err(Error::TooManyFiles {
            folder: from.to_owned(),
        });
    }

    for (named, said) in files {
        let named = within_a_folder(named)?;
        let path = standing.folder().join(named);
        let folder = path.parent().unwrap_or(standing.folder());

        fs::create_dir_all(folder).map_err(writing(folder))?;

        let mut file = File::create_new(&path).map_err(writing(&path))?;

        let digest = read_through(&from.join(named), &going.stop, |piece| {
            file.write_all(piece).map_err(writing(&path))
        })?;

        if digest != *said {
            return Err(Error::OfAnotherDigest {
                file: named.to_owned(),
            });
        }

        file.sync_all().map_err(writing(&path))?;
    }

    Ok(standing)
}

impl Form {
    pub fn told_apart_by(&self) -> String {
        let parts: Vec<&Part> = match &self.holds {
            Holds::Model { itself, beside } => beside.iter().chain([itself]).collect(),
            Holds::Maps(maps) => maps.iter().map(|(_, part)| part).collect(),
            Holds::Archive(part) => vec![part],
        };
        let mut digest = Md5::new();

        for part in parts {
            digest.update((part.named.len() as u64).to_le_bytes());
            digest.update(&part.named);
            digest.update(part.bytes.to_le_bytes());
            digest.update(part.digest.unwrap_or_default());
        }

        in_hex(digest)
    }
}
