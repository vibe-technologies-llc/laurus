use std::{
    collections::BTreeMap,
    env::consts::ARCH,
    fs::{self, File, Metadata},
    io::{self, Read, Write},
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
};

use flate2::{Compression, GzBuilder};
use laurus_asset::write_through;
use laurus_scene::Release;

use crate::{
    error::{Error, Result},
    gathered::named_within,
    sums::SUM_OF_ONE_FILE,
};

const SYSTEM: &str = "linux";
const PROCESSORS: [&str; 3] = ["x86_64", "aarch64", "riscv64"];
const KIND_OF_ONE_FILE: &str = ".tar.gz";

const BLOCK: usize = 512;
const BYTES_PACKED_AT_ONCE: usize = 1 << 16;
const LONGEST_NAME_IN_A_HEADER: usize = 100;
const LARGEST_SIZE_IN_A_HEADER: u64 = 0o77_777_777_777;
const PERMISSIONS_OF_A_FOLDER: u32 = 0o755;
const PERMISSIONS_OF_WHAT_SAYS_MORE: u32 = 0o644;
const PERMISSIONS_KEPT: u32 = 0o777;
const MAGIC_AND_VERSION: &[u8] = b"ustar\x0000";

const A_FILE: u8 = b'0';
const A_FOLDER: u8 = b'5';
const MORE_OF_THE_NEXT: u8 = b'x';
const NAME_OF_WHAT_SAYS_MORE: &str = "more-of-the-next";

pub(crate) fn stem_of_one_file(program: &str, release: Option<&Release>) -> String {
    let release = release
        .map(|release| format!("-{release}"))
        .unwrap_or_default();

    format!("{program}{release}-{SYSTEM}-{ARCH}")
}

pub(crate) fn file_of(stem: &str) -> String {
    format!("{stem}{KIND_OF_ONE_FILE}")
}

pub(crate) fn is_one_file_of_an_export(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let name = name.strip_suffix(SUM_OF_ONE_FILE).unwrap_or(name);

    name.strip_suffix(KIND_OF_ONE_FILE).is_some_and(|stem| {
        PROCESSORS
            .iter()
            .any(|processor| stem.ends_with(&format!("-{SYSTEM}-{processor}")))
    })
}

fn put_in_octal(field: &mut [u8], number: u64) {
    let digits = field.len() - 1;

    field[..digits].copy_from_slice(format!("{number:0digits$o}").as_bytes());
    field[digits] = 0;
}

fn put(field: &mut [u8], bytes: &[u8]) {
    let held = bytes.len().min(field.len());

    field[..held].copy_from_slice(&bytes[..held]);
}

fn header(name: &str, kind: u8, permissions: u32, size: u64) -> [u8; BLOCK] {
    let mut header = [0; BLOCK];

    put(&mut header[..LONGEST_NAME_IN_A_HEADER], name.as_bytes());
    put_in_octal(&mut header[100..108], u64::from(permissions));
    put_in_octal(&mut header[108..116], 0);
    put_in_octal(&mut header[116..124], 0);
    put_in_octal(&mut header[124..136], size);
    put_in_octal(&mut header[136..148], 0);
    put(&mut header[148..156], b"        ");
    header[156] = kind;
    put(&mut header[257..265], MAGIC_AND_VERSION);

    let sum: u64 = header.iter().map(|byte| u64::from(*byte)).sum();

    put_in_octal(&mut header[148..155], sum);

    header
}

fn said_more(key: &str, value: &str) -> String {
    let rest = format!(" {key}={value}\n");
    let digits = |number: usize| number.to_string().len();

    let guessed = rest.len() + digits(rest.len());
    let whole = rest.len() + digits(guessed);

    format!("{whole}{rest}")
}

fn filled(out: &mut impl Write, size: u64) -> io::Result<()> {
    let past = (size % BLOCK as u64) as usize;

    if past == 0 {
        Ok(())
    } else {
        out.write_all(&[0; BLOCK][past..])
    }
}

fn headed(
    out: &mut impl Write,
    name: &str,
    kind: u8,
    permissions: u32,
    size: u64,
) -> io::Result<()> {
    let mut more = String::new();

    if name.len() > LONGEST_NAME_IN_A_HEADER {
        more.push_str(&said_more("path", name));
    }

    if size > LARGEST_SIZE_IN_A_HEADER {
        more.push_str(&said_more("size", &size.to_string()));
    }

    if !more.is_empty() {
        let length = more.len() as u64;

        out.write_all(&header(
            NAME_OF_WHAT_SAYS_MORE,
            MORE_OF_THE_NEXT,
            PERMISSIONS_OF_WHAT_SAYS_MORE,
            length,
        ))?;
        out.write_all(more.as_bytes())?;
        filled(out, length)?;
    }

    let held = if size > LARGEST_SIZE_IN_A_HEADER {
        0
    } else {
        size
    };

    out.write_all(&header(name, kind, permissions, held))
}

fn read_until_full(file: &mut File, held: &mut [u8]) -> io::Result<usize> {
    let mut full = 0;

    while full < held.len() {
        match file.read(&mut held[full..]) {
            Ok(0) => break,
            Ok(read) => full += read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }

    Ok(full)
}

fn packed(out: &mut impl Write, name: &str, path: &Path, metadata: &Metadata) -> io::Result<()> {
    let size = metadata.len();
    let permissions = metadata.permissions().mode() & PERMISSIONS_KEPT;

    headed(out, name, A_FILE, permissions, size)?;

    let mut file = File::open(path)?;
    let mut held = vec![0; BYTES_PACKED_AT_ONCE];
    let mut left = size;

    while left > 0 {
        let wanted = held.len().min(usize::try_from(left).unwrap_or(usize::MAX));
        let read = read_until_full(&mut file, &mut held[..wanted])?;

        if read < wanted {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }

        out.write_all(&held[..read])?;
        left -= read as u64;
    }

    filled(out, size)
}

fn members(folder: &Path, files: &[PathBuf], stem: &str) -> BTreeMap<String, Option<PathBuf>> {
    let mut members = BTreeMap::from([(format!("{stem}/"), None)]);

    for file in files {
        let Some(name) = named_within(folder, file) else {
            continue;
        };

        for (at, _) in name.match_indices('/') {
            members.insert(format!("{stem}/{}", &name[..=at]), None);
        }

        members.insert(format!("{stem}/{name}"), Some(file.clone()));
    }

    members
}

pub(crate) fn one_file_written(
    folder: &Path,
    files: &[PathBuf],
    stem: &str,
    into: &Path,
) -> Result<()> {
    let members = members(folder, files, stem);

    write_through(into, |file| {
        let mut out = GzBuilder::new()
            .mtime(0)
            .write(&mut *file, Compression::default());

        for (name, path) in &members {
            match path {
                None => headed(&mut out, name, A_FOLDER, PERMISSIONS_OF_A_FOLDER, 0)?,
                Some(path) => packed(&mut out, name, path, &fs::metadata(path)?)?,
            }
        }

        out.write_all(&[0; 2 * BLOCK])?;
        out.finish()?;

        Ok(())
    })
    .map_err(|source| Error::WritingOneFile {
        path: into.to_owned(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{header, is_one_file_of_an_export, said_more};

    #[test]
    fn a_header_says_the_name_the_size_and_a_sum_of_itself() {
        let header = header("game/a", b'0', 0o755, 8);

        let blanked: u64 = header
            .iter()
            .enumerate()
            .map(|(at, byte)| {
                u64::from(if (148..156).contains(&at) {
                    b' '
                } else {
                    *byte
                })
            })
            .sum();

        assert_eq!(&header[..7], b"game/a\0");
        assert_eq!(&header[100..108], b"0000755\0");
        assert_eq!(&header[124..136], b"00000000010\0");
        assert_eq!(&header[148..156], format!("{blanked:06o}\0 ").as_bytes());
        assert_eq!(&header[257..265], b"ustar\x0000");
    }

    #[test]
    fn a_record_of_more_says_how_long_it_is_itself() {
        for value in [1, 90, 91, 92, 990, 991, 992] {
            let record = said_more("path", &"a".repeat(value));
            let (said, _) = record.split_once(' ').expect("a length");

            assert_eq!(said.parse(), Ok(record.len()), "{value}");
        }
    }

    #[test]
    fn only_a_file_named_as_an_export_names_one_is_taken_for_one() {
        for name in [
            "walk-1.2-linux-x86_64.tar.gz",
            "walk-linux-aarch64.tar.gz.sha256",
        ] {
            assert!(is_one_file_of_an_export(Path::new(name)), "{name}");
        }

        for name in [
            "walk.tar.gz",
            "linux-x86_64.zip",
            "a-linux-sparc.tar.gz",
            "a.sha256",
        ] {
            assert!(!is_one_file_of_an_export(Path::new(name)), "{name}");
        }
    }
}
