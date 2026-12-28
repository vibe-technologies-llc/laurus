use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, Read, Seek, Write},
    path::Path,
};

use zip::{ZipArchive, result::ZipError};

use crate::{
    Coding, MOST_BYTES_OF_AN_ASSET, Map, Stop,
    error::{Error, Result},
    names::{a_material_library, a_model_file, a_picture_of_a_model, said_plainly},
};

const MOST_ENTRIES: usize = 256;
const BYTES_AT_A_TIME: usize = 1 << 16;
const MOST_BYTES_OF_A_LINE: usize = 1024;
const MOST_BYTES_OF_A_LIBRARY: u64 = 4 << 20;
const LETTERS_OF_A_BAD_LINE: usize = 120;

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

fn is_an_obj(file: &str) -> bool {
    file.rsplit_once('.')
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("obj"))
}

fn is_a_map_word(word: &str) -> bool {
    word.starts_with("map_") || matches!(word, "bump" | "norm" | "disp" | "refl" | "decal")
}

fn first_words(rest: &str) -> (&str, &str) {
    let rest = rest.trim_start();

    rest.split_once(|letter: char| letter.is_ascii_whitespace())
        .unwrap_or((rest, ""))
}

fn skips_numbers(rest: &mut &str, most: usize) {
    for _ in 0..most {
        let (word, after) = first_words(rest);

        if word.parse::<f64>().is_err() {
            break;
        }

        *rest = after;
    }
}

fn map_file_in(mut rest: &str) -> &str {
    while let (option, after) = first_words(rest)
        && option.starts_with('-')
        && !after.is_empty()
    {
        rest = after;

        match option.to_ascii_lowercase().as_str() {
            "-o" | "-s" | "-t" => skips_numbers(&mut rest, 3),
            "-mm" => skips_numbers(&mut rest, 2),
            "-bm" => skips_numbers(&mut rest, 1),

            "-imfchan" | "-clamp" | "-blendu" | "-blendv" | "-cc" | "-boost" | "-texres"
            | "-type" => {
                rest = first_words(rest).1;
            }

            _ => break,
        }
    }

    rest.trim()
}

fn bad_line(bytes: &[u8]) -> Error {
    Error::NotAName {
        name: said_plainly(&String::from_utf8_lossy(bytes), LETTERS_OF_A_BAD_LINE),
    }
}

fn each_line(
    path: &Path,
    stop: &Stop,
    mut takes: impl FnMut(&[u8], bool) -> Result<()>,
) -> Result<()> {
    let reading = |source| Error::Reading {
        path: path.to_owned(),
        source,
    };
    let mut file = File::open(path).map_err(reading)?;
    let mut chunk = vec![0; BYTES_AT_A_TIME];
    let mut line = Vec::new();
    let mut truncated = false;

    loop {
        stop.unless_asked()?;

        let read = match file.read(&mut chunk) {
            Ok(0) => break,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            read => read.map_err(reading)?,
        };

        for &byte in &chunk[..read] {
            if matches!(byte, b'\n' | b'\r') {
                if !line.is_empty() {
                    takes(&line, truncated)?;
                    line.clear();
                    truncated = false;
                }
            } else if line.len() < MOST_BYTES_OF_A_LINE {
                line.push(byte);
            } else {
                truncated = true;
            }
        }
    }

    if !line.is_empty() {
        takes(&line, truncated)?;
    }

    Ok(())
}

fn split_line(line: &[u8]) -> Option<(&[u8], &[u8])> {
    let line = line.trim_ascii();

    if line.is_empty() || line[0] == b'#' {
        return None;
    }

    let word = line
        .iter()
        .position(|byte| byte.is_ascii_whitespace())
        .unwrap_or(line.len());

    Some((&line[..word], line[word..].trim_ascii_start()))
}

fn libraries_named_in(
    path: &Path,
    entries: &BTreeMap<String, Vec<usize>>,
    stop: &Stop,
) -> Result<BTreeSet<String>> {
    let mut libraries = BTreeSet::new();

    each_line(path, stop, |line, truncated| {
        let Some((word, rest)) = split_line(line) else {
            return Ok(());
        };

        if !word.eq_ignore_ascii_case(b"mtllib") {
            return Ok(());
        }

        if truncated {
            return Err(bad_line(rest));
        }

        let rest = std::str::from_utf8(rest).map_err(|_| bad_line(rest))?;

        if rest.is_empty() {
            return Ok(());
        }

        if entries.contains_key(rest) || !rest.contains(|letter: char| letter.is_ascii_whitespace())
        {
            libraries.insert(a_material_library(rest)?.to_owned());
        } else {
            for name in rest.split_ascii_whitespace() {
                libraries.insert(a_material_library(name)?.to_owned());
            }
        }

        Ok(())
    })?;

    Ok(libraries)
}

fn pictures_named_in(path: &Path, stop: &Stop) -> Result<BTreeSet<String>> {
    let mut pictures = BTreeSet::new();

    each_line(path, stop, |line, truncated| {
        let Some((word, rest)) = split_line(line) else {
            return Ok(());
        };
        let Ok(word) = std::str::from_utf8(word) else {
            return Ok(());
        };

        if !is_a_map_word(&word.to_ascii_lowercase()) {
            return Ok(());
        }

        if truncated {
            return Err(bad_line(rest));
        }

        let rest = std::str::from_utf8(rest).map_err(|_| bad_line(rest))?;
        let file = map_file_in(rest);

        if !file.is_empty() {
            pictures.insert(a_picture_of_a_model(file)?.to_owned());
        }

        Ok(())
    })?;

    Ok(pictures)
}

fn copied(from: &mut impl Read, into: &Path, most: u64, stop: &Stop) -> Result<u64> {
    let writing = |source| Error::Writing {
        path: into.to_owned(),
        source,
    };

    if let Some(folder) = into.parent() {
        fs::create_dir_all(folder).map_err(|source| Error::Writing {
            path: folder.to_owned(),
            source,
        })?;
    }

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

struct ModelEntry {
    name: String,
    size: u64,
}

fn unpack_named<Bytes: Read + Seek>(
    archive: &mut ZipArchive<Bytes>,
    entries: &BTreeMap<String, Vec<usize>>,
    seen: &mut BTreeSet<String>,
    file: &str,
    into: &Path,
    (left, cap): (&mut u64, u64),
    stop: &Stop,
) -> Result<()> {
    let at = match entries.get(file).map(Vec::as_slice) {
        Some([at]) => *at,

        Some(_) => {
            return Err(Error::TwiceInTheArchive {
                file: file.to_owned(),
            });
        }

        None => {
            return Err(Error::MissingFromTheArchive {
                file: file.to_owned(),
            });
        }
    };

    if !seen.insert(file.to_ascii_lowercase()) {
        return Err(Error::TwiceInTheArchive {
            file: file.to_owned(),
        });
    }

    let mut entry = archive.by_index(at).map_err(damaged)?;

    let most = entry.size().min(*left).min(cap);

    *left -= copied(&mut entry, &into.join(file), most, stop)?;

    Ok(())
}

pub fn model_unpacked(archive: impl Read + Seek, into: &Path, stop: &Stop) -> Result<String> {
    model_unpacked_within(archive, into, MOST_BYTES_OF_AN_ASSET, stop)
}

fn model_unpacked_within(
    archive: impl Read + Seek,
    into: &Path,
    most_bytes: u64,
    stop: &Stop,
) -> Result<String> {
    let mut archive = opened(archive)?;

    let mut entries: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut models = Vec::new();

    for at in 0..archive.len() {
        let entry = archive.by_index(at).map_err(damaged)?;

        if entry.is_dir() {
            continue;
        }

        let Ok(name) = entry.name() else {
            continue;
        };
        let name = name.into_owned();

        if is_an_obj(&name) {
            a_model_file(&name)?;
            models.push(ModelEntry {
                name: name.clone(),
                size: entry.size(),
            });
        }

        entries.entry(name).or_default().push(at);
    }

    let chosen = models
        .into_iter()
        .max_by(|one, other| {
            one.size
                .cmp(&other.size)
                .then_with(|| other.name.cmp(&one.name))
        })
        .ok_or(Error::NoModelInTheArchive)?;

    let mut left = most_bytes;
    let mut seen = BTreeSet::new();

    unpack_named(
        &mut archive,
        &entries,
        &mut seen,
        &chosen.name,
        into,
        (&mut left, most_bytes),
        stop,
    )?;

    let libraries = libraries_named_in(&into.join(&chosen.name), &entries, stop)?;
    let mut pictures = BTreeSet::new();

    for library in &libraries {
        unpack_named(
            &mut archive,
            &entries,
            &mut seen,
            library,
            into,
            (&mut left, MOST_BYTES_OF_A_LIBRARY),
            stop,
        )?;
        pictures.extend(pictures_named_in(&into.join(library), stop)?);
    }

    for picture in &pictures {
        unpack_named(
            &mut archive,
            &entries,
            &mut seen,
            picture,
            into,
            (&mut left, most_bytes),
            stop,
        )?;
    }

    Ok(chosen.name)
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write as _};

    use laurus_fuzz::Scratch;
    use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

    use super::{Error, model_unpacked, model_unpacked_within};
    use crate::Stop;

    fn archive_of(files: &[(&str, &[u8])]) -> Cursor<Vec<u8>> {
        let mut archive = ZipWriter::new(Cursor::new(Vec::new()));

        for (name, bytes) in files {
            archive
                .start_file(
                    *name,
                    SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
                )
                .expect("an entry");
            archive.write_all(bytes).expect("its bytes");
        }

        Cursor::new(archive.finish().expect("an archive").into_inner())
    }

    #[test]
    fn a_model_in_an_archive_comes_out_with_its_library_and_pictures_under_their_own_names() {
        let scratch = Scratch::made();
        let into = scratch.path("into");
        let archive = archive_of(&[
            (
                "3DMango001_HQ-1K-JPG.obj",
                b"mtllib 3DMango001_HQ-1K-JPG.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n",
            ),
            (
                "3DMango001_HQ-1K-JPG.mtl",
                b"newmtl mango\nmap_Kd 3DMango001_HQ-1K-JPG_Color.jpg\nmap_bump -bm 1 3DMango001_HQ-1K-JPG_NormalGL.jpg\n",
            ),
            ("3DMango001_HQ-1K-JPG_Color.jpg", b"colour"),
            ("3DMango001_HQ-1K-JPG_NormalGL.jpg", b"relief"),
            ("3DMango001_HQ-1K-JPG_NormalDX.jpg", b"left behind"),
            ("3DMango001.png", b"preview"),
        ]);

        let file = model_unpacked(archive, &into, &Stop::default()).expect("unpacked");

        assert_eq!(file, "3DMango001_HQ-1K-JPG.obj");
        assert!(into.join("3DMango001_HQ-1K-JPG.obj").is_file());
        assert!(into.join("3DMango001_HQ-1K-JPG.mtl").is_file());
        assert!(into.join("3DMango001_HQ-1K-JPG_Color.jpg").is_file());
        assert!(into.join("3DMango001_HQ-1K-JPG_NormalGL.jpg").is_file());
        assert!(!into.join("3DMango001_HQ-1K-JPG_NormalDX.jpg").exists());
        assert!(!into.join("3DMango001.png").exists());
    }

    #[test]
    fn a_model_lacking_its_library_or_a_picture_is_refused() {
        let scratch = Scratch::made();
        let without_library = archive_of(&[("a.obj", b"mtllib a.mtl\nv 0 0 0\n")]);
        let without_picture = archive_of(&[
            ("a.obj", b"mtllib a.mtl\nv 0 0 0\n"),
            ("a.mtl", b"newmtl m\nmap_Kd color.jpg\n"),
        ]);

        assert!(matches!(
            model_unpacked(without_library, &scratch.path("no-mtl"), &Stop::default()),
            Err(Error::MissingFromTheArchive { file }) if file == "a.mtl"
        ));
        assert!(matches!(
            model_unpacked(without_picture, &scratch.path("no-pic"), &Stop::default()),
            Err(Error::MissingFromTheArchive { file }) if file == "color.jpg"
        ));
    }

    #[test]
    fn a_climbing_name_in_a_model_archive_is_refused() {
        let scratch = Scratch::made();
        let climbing_obj = archive_of(&[("../evil.obj", b"v 0 0 0\n")]);
        let climbing_mtl = archive_of(&[
            ("a.obj", b"mtllib ../evil.mtl\n"),
            ("../evil.mtl", b"newmtl m\n"),
        ]);
        let climbing_pic = archive_of(&[
            ("a.obj", b"mtllib a.mtl\n"),
            ("a.mtl", b"newmtl m\nmap_Kd ../evil.jpg\n"),
            ("../evil.jpg", b"bytes"),
        ]);

        assert!(matches!(
            model_unpacked(climbing_obj, &scratch.path("obj"), &Stop::default()),
            Err(Error::NotAName { .. })
        ));
        assert!(matches!(
            model_unpacked(climbing_mtl, &scratch.path("mtl"), &Stop::default()),
            Err(Error::NotAName { .. })
        ));
        assert!(matches!(
            model_unpacked(climbing_pic, &scratch.path("pic"), &Stop::default()),
            Err(Error::NotAName { .. })
        ));
    }

    #[test]
    fn the_largest_model_in_an_archive_is_taken_when_several_lie_there() {
        let scratch = Scratch::made();
        let into = scratch.path("two");
        let archive = archive_of(&[
            ("low.obj", b"v 0 0 0\n"),
            (
                "high.obj",
                b"mtllib high.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n",
            ),
            ("high.mtl", b"newmtl m\nmap_Kd high.jpg\n"),
            ("high.jpg", b"colour"),
        ]);

        let file = model_unpacked(archive, &into, &Stop::default()).expect("unpacked");

        assert_eq!(file, "high.obj");
        assert!(into.join("high.obj").is_file());
        assert!(into.join("high.mtl").is_file());
        assert!(into.join("high.jpg").is_file());
        assert!(!into.join("low.obj").exists());
    }

    #[test]
    fn a_model_archive_larger_than_allowed_is_refused() {
        let scratch = Scratch::made();
        let archive = archive_of(&[
            ("a.obj", b"mtllib a.mtl\nv 0 0 0\n"),
            ("a.mtl", b"newmtl m\nmap_Kd big.jpg\n"),
            ("big.jpg", &[7; 2048]),
        ]);

        assert!(matches!(
            model_unpacked_within(archive, &scratch.path("big"), 512, &Stop::default()),
            Err(Error::OfAnotherLength { .. })
        ));
    }
}
