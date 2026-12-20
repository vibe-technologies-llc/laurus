use std::{
    ffi::{OsStr, OsString},
    os::unix::ffi::{OsStrExt as _, OsStringExt as _},
    path::PathBuf,
};

use rustix::system::uname;

pub const LISTED_AS: &str = "text/uri-list";

const OF_A_FILE: &[u8] = b"file";
const THIS_MACHINE: &[u8] = b"localhost";
const MOST_FILES: usize = 1024;
const MOST_BYTES_OF_A_PATH: usize = 4096;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum NoFile {
    #[error("it is something else than a file")]
    OfAnotherKind,
    #[error("it is on another machine, {}", host.display())]
    OnAnotherMachine { host: OsString },
    #[error("it does not say where it is from the root")]
    NotFromTheRoot,
    #[error("a letter of its path is written as none can be")]
    Garbled,
    #[error("its path has a null in it")]
    HoldsANull,
    #[error("its path is {bytes} bytes long, which no path is")]
    TooLong { bytes: usize },
    #[error("there are more than {MOST_FILES} of them")]
    OneTooMany,
}

fn unescaped(path: &[u8]) -> Option<Vec<u8>> {
    let mut plain = Vec::with_capacity(path.len());
    let mut left = path;

    while let Some((first, rest)) = left.split_first() {
        if *first != b'%' {
            plain.push(*first);
            left = rest;
            continue;
        }

        let (digits, rest) = rest.split_first_chunk::<2>()?;
        let [high, low] = digits.map(|digit| char::from(digit).to_digit(16));

        plain.push((high? * 16 + low?) as u8);
        left = rest;
    }

    Some(plain)
}

fn path_on(this_machine: &[u8], line: &[u8]) -> Result<PathBuf, NoFile> {
    let (scheme, rest) = line
        .iter()
        .position(|byte| *byte == b':')
        .map(|colon| (&line[..colon], &line[colon + 1..]))
        .ok_or(NoFile::OfAnotherKind)?;

    if !scheme.eq_ignore_ascii_case(OF_A_FILE) {
        return Err(NoFile::OfAnotherKind);
    }

    let path = match rest.strip_prefix(b"//") {
        None => rest,

        Some(rest) => {
            let root = rest
                .iter()
                .position(|byte| *byte == b'/')
                .ok_or(NoFile::NotFromTheRoot)?;
            let (host, path) = rest.split_at(root);
            let is_here = host.is_empty()
                || [THIS_MACHINE, this_machine]
                    .iter()
                    .any(|here| host.eq_ignore_ascii_case(here));

            if !is_here {
                return Err(NoFile::OnAnotherMachine {
                    host: OsStr::from_bytes(host).to_owned(),
                });
            }

            path
        }
    };

    let path = unescaped(path).ok_or(NoFile::Garbled)?;

    if path.first() != Some(&b'/') {
        return Err(NoFile::NotFromTheRoot);
    }

    if path.contains(&0) {
        return Err(NoFile::HoldsANull);
    }

    if path.len() > MOST_BYTES_OF_A_PATH {
        return Err(NoFile::TooLong { bytes: path.len() });
    }

    Ok(PathBuf::from(OsString::from_vec(path)))
}

pub fn listed(this_machine: &[u8], list: &[u8]) -> (Vec<PathBuf>, Vec<NoFile>) {
    let lines = list
        .split(|byte| *byte == b'\n')
        .map(<[u8]>::trim_ascii)
        .filter(|line| !line.is_empty() && !line.starts_with(b"#"));

    let mut files = Vec::new();
    let mut passed_over = Vec::new();

    for line in lines {
        match path_on(this_machine, line) {
            Ok(_) if files.len() == MOST_FILES => {
                passed_over.push(NoFile::OneTooMany);
                break;
            }

            Ok(file) => files.push(file),
            Err(why) => passed_over.push(why),
        }
    }

    (files, passed_over)
}

pub fn files_in(list: &[u8]) -> Vec<PathBuf> {
    let system = uname();
    let (files, passed_over) = listed(system.nodename().to_bytes(), list);

    if let Some(why) = passed_over.first() {
        tracing::warn!(
            times = passed_over.len(),
            why = why as &dyn std::error::Error,
            "something that was dropped is passed over"
        );
    }

    files
}

#[cfg(test)]
mod tests {
    use std::{
        ffi::{OsStr, OsString},
        os::unix::ffi::OsStrExt as _,
        path::PathBuf,
    };

    use super::{MOST_BYTES_OF_A_PATH, MOST_FILES, NoFile, listed};

    const HERE: &[u8] = b"workbench";

    fn refused(line: &[u8]) -> NoFile {
        let (files, mut why) = listed(HERE, line);

        assert_eq!(files, Vec::<PathBuf>::new());
        assert_eq!(why.len(), 1, "{why:?}");

        why.remove(0)
    }

    #[test]
    fn files_are_read_from_a_list_as_file_managers_write_one() {
        let (files, passed_over) = listed(
            HERE,
            b"#from a file manager\r\nfile:///a/one%20chair.glb\r\nfile://localhost/b.ogg\r\n\
              FILE://WorkBench/c%C5%82.png\r\nfile:/d.toml\r\n\r\n",
        );

        assert_eq!(
            files,
            ["/a/one chair.glb", "/b.ogg", "/cł.png", "/d.toml"].map(PathBuf::from)
        );
        assert_eq!(passed_over, []);
        assert_eq!(listed(HERE, b"file:///last").0, [PathBuf::from("/last")]);
        assert_eq!(listed(HERE, b""), (Vec::new(), Vec::new()));
    }

    #[test]
    fn a_path_that_is_no_text_is_a_path_all_the_same() {
        let (files, _) = listed(HERE, b"file:///a/%ff%FE.glb\r\nfile:///b/\xff.glb");

        assert_eq!(
            files,
            [b"/a/\xff\xfe.glb".as_slice(), b"/b/\xff.glb"]
                .map(|path| PathBuf::from(OsStr::from_bytes(path)))
        );
    }

    #[test]
    fn what_is_no_file_here_is_passed_over_and_the_rest_is_read() {
        for line in [
            b"https://example.org/chair.glb".as_slice(),
            b"chair.glb",
            b"\0\xff\x01",
            b"files:///a",
            b":",
        ] {
            assert_eq!(refused(line), NoFile::OfAnotherKind, "{line:?}");
        }

        for line in [b"file:".as_slice(), b"file://", b"file://a", b"file:a/b"] {
            assert_eq!(refused(line), NoFile::NotFromTheRoot, "{line:?}");
        }

        for line in [b"file:///a%".as_slice(), b"file:///a%2", b"file:///a%zz"] {
            assert_eq!(refused(line), NoFile::Garbled, "{line:?}");
        }

        for line in [b"file:///a%00b".as_slice(), b"file:///a\0"] {
            assert_eq!(refused(line), NoFile::HoldsANull, "{line:?}");
        }

        assert_eq!(
            refused(b"file://elsewhere/a"),
            NoFile::OnAnotherMachine {
                host: OsString::from("elsewhere")
            }
        );

        let (files, passed_over) = listed(HERE, b"mailto:a\nfile:///a\nfile://b/c\nfile:///d");

        assert_eq!(files, ["/a", "/d"].map(PathBuf::from));
        assert_eq!(passed_over.len(), 2);
    }

    #[test]
    fn a_list_and_a_path_are_read_no_further_than_makes_sense() {
        let long = format!("file:///{}", "a".repeat(MOST_BYTES_OF_A_PATH));
        let many = "file:///a\r\n".repeat(MOST_FILES + 10);

        let (files, passed_over) = listed(HERE, many.as_bytes());

        assert_eq!(
            refused(long.as_bytes()),
            NoFile::TooLong {
                bytes: MOST_BYTES_OF_A_PATH + 1
            }
        );
        assert_eq!(files.len(), MOST_FILES);
        assert_eq!(passed_over, [NoFile::OneTooMany]);
    }
}
