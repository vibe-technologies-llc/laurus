use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read, Seek, Write},
    path::Path,
};

use zip::{ZipArchive, result::ZipError};

use crate::{
    Coding, MOST_BYTES_OF_AN_ASSET, Map, Stop,
    error::{Error, Result},
};

const MOST_ENTRIES: usize = 256;
const BYTES_AT_A_TIME: usize = 1 << 16;

fn map_named(file: &str) -> Option<(Map, Coding)> {
    let (stem, extension) = file.rsplit_once('.')?;
    let coding = match extension {
        "jpg" => Coding::Jpg,
        "png" => Coding::Png,
        _ => return None,
    };
    let map = match stem.rsplit_once('_')?.1 {
        "Color" => Map::Colour,
        "NormalGL" => Map::Relief,
        "Roughness" => Map::Rough,
        "Metalness" => Map::Metal,
        "Opacity" => Map::LetsThrough,
        "Emission" => Map::Glow,
        _ => return None,
    };

    Some((map, coding))
}

fn is_a_sky(file: &str) -> bool {
    file.rsplit_once('.')
        .is_some_and(|(_, extension)| extension == Coding::Exr.word())
}

fn damaged(source: ZipError) -> Error {
    Error::DamagedArchive {
        source: Box::new(source),
    }
}

fn copied(from: &mut impl Read, into: &Path, most: u64, stop: &Stop) -> Result<u64> {
    let writing = |source| Error::Writing {
        path: into.to_owned(),
        source,
    };
    let mut file = File::create_new(into).map_err(writing)?;
    let mut bytes = vec![0; BYTES_AT_A_TIME];
    let mut came = 0;

    loop {
        stop.unless_asked()?;

        let read = match from.read(&mut bytes) {
            Ok(0) => break,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            read => read.map_err(|source| damaged(ZipError::Io(source)))?,
        };

        came += read as u64;

        if came > most {
            return Err(Error::OfAnotherLength {
                file: into
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                said: most,
            });
        }

        file.write_all(&bytes[..read]).map_err(writing)?;
    }

    file.sync_all().map_err(writing)?;

    Ok(came)
}

fn opened<Bytes: Read + Seek>(archive: Bytes) -> Result<ZipArchive<Bytes>> {
    let archive = ZipArchive::new(archive).map_err(damaged)?;

    let entries = archive.len();

    if entries > MOST_ENTRIES {
        return Err(Error::TooManyInTheArchive { entries });
    }

    Ok(archive)
}

pub fn sky_unpacked(archive: impl Read + Seek, into: &Path, file: &str, stop: &Stop) -> Result<()> {
    let mut archive = opened(archive)?;
    let mut came = false;

    for at in 0..archive.len() {
        let mut entry = archive.by_index(at).map_err(damaged)?;

        if !entry.name().is_ok_and(|name| is_a_sky(&name)) {
            continue;
        }

        if came {
            return Err(Error::TwiceInTheArchive {
                file: file.to_owned(),
            });
        }

        let most = entry.size().min(MOST_BYTES_OF_AN_ASSET);

        copied(&mut entry, &into.join(file), most, stop)?;
        came = true;
    }

    if came {
        Ok(())
    } else {
        Err(Error::NoSkyInTheArchive)
    }
}

pub fn unpacked(
    archive: impl Read + Seek,
    into: &Path,
    stop: &Stop,
) -> Result<BTreeMap<Map, String>> {
    let mut archive = opened(archive)?;

    let mut came = BTreeMap::new();
    let mut left = MOST_BYTES_OF_AN_ASSET;

    for at in 0..archive.len() {
        let mut entry = archive.by_index(at).map_err(damaged)?;

        let Some((map, coding)) = entry.name().ok().as_deref().and_then(map_named) else {
            continue;
        };

        let file = map.file(coding);

        if came.contains_key(&map) {
            return Err(Error::TwiceInTheArchive { file });
        }

        let most = entry.size().min(left);

        left -= copied(&mut entry, &into.join(&file), most, stop)?;
        came.insert(map, file);
    }

    if came.contains_key(&Map::Colour) {
        Ok(came)
    } else {
        Err(Error::NoColourInTheArchive)
    }
}
