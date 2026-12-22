use std::fmt;

const SPECIFICATIONS: [&str; 3] = [
    "https://git-lfs.github.com/spec/v1",
    "https://hawser.github.com/spec/v1",
    "http://git-media.io/v/2",
];
const ANY_SPECIFICATION: &str = "https://git-lfs.github.com/spec/";
const VERSION: &str = "version ";
const DIGEST: &str = "oid ";
const SIZE: &str = "size ";
const EXTENSION: &str = "ext-";
const ALGORITHM: &str = "sha256:";
const BYTES_OF_A_DIGEST: usize = 32;
const MOST_BYTES_OF_AN_OBJECT: u64 = 1 << 40;

pub(crate) const BYTES_NO_POINTER_REACHES: u64 = 1024;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Oid([u8; BYTES_OF_A_DIGEST]);

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pointer {
    pub oid: Oid,
    pub bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Broken {
    #[error("it is no pointer to a large file")]
    NoPointer,
    #[error("it is of a version of the format that is not known")]
    AnotherVersion,
    #[error("it goes through extensions, which are not read")]
    Extended,
    #[error("it names no digest where one belongs")]
    NoDigest,
    #[error("its digest is not a SHA-256 in lower-case hexadecimal")]
    NotADigest,
    #[error("it gives no size where one belongs")]
    NoSize,
    #[error("its size is no whole number")]
    NotASize,
    #[error("it says {bytes} bytes, more than a file may have")]
    TooLarge { bytes: u64 },
    #[error("it says more than a pointer does")]
    MoreThanAPointer,
}

impl Oid {
    pub(crate) const fn of(digest: [u8; BYTES_OF_A_DIGEST]) -> Self {
        Self(digest)
    }

    pub(crate) fn read(hexadecimal: &str) -> Option<Self> {
        let digits = hexadecimal.as_bytes();

        if digits.len() != 2 * BYTES_OF_A_DIGEST {
            return None;
        }

        let value = |digit: u8| match digit {
            b'0'..=b'9' => Some(digit - b'0'),
            b'a'..=b'f' => Some(digit - b'a' + 10),
            _ => None,
        };
        let mut digest = [0; BYTES_OF_A_DIGEST];

        for (byte, pair) in digest.iter_mut().zip(digits.as_chunks::<2>().0) {
            *byte = value(pair[0])? << 4 | value(pair[1])?;
        }

        Some(Self(digest))
    }
}

impl fmt::Display for Oid {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|byte| write!(formatter, "{byte:02x}"))
    }
}

impl Pointer {
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, Broken> {
        if bytes.len() as u64 >= BYTES_NO_POINTER_REACHES {
            return Err(Broken::NoPointer);
        }

        let text = str::from_utf8(bytes).map_err(|_| Broken::NoPointer)?;
        let mut lines = text.lines();

        let version = lines
            .next()
            .and_then(|line| line.strip_prefix(VERSION))
            .ok_or(Broken::NoPointer)?;

        if !SPECIFICATIONS.contains(&version) {
            return Err(if version.starts_with(ANY_SPECIFICATION) {
                Broken::AnotherVersion
            } else {
                Broken::NoPointer
            });
        }

        let digest = lines.next().ok_or(Broken::NoDigest)?;

        if digest.starts_with(EXTENSION) {
            return Err(Broken::Extended);
        }

        let digest = digest.strip_prefix(DIGEST).ok_or(Broken::NoDigest)?;
        let oid = digest
            .strip_prefix(ALGORITHM)
            .and_then(Oid::read)
            .ok_or(Broken::NotADigest)?;

        let size = lines
            .next()
            .and_then(|line| line.strip_prefix(SIZE))
            .ok_or(Broken::NoSize)?;

        if size.is_empty() || !size.bytes().all(|digit| digit.is_ascii_digit()) {
            return Err(Broken::NotASize);
        }

        let bytes = size.parse().map_err(|_| Broken::NotASize)?;

        if bytes > MOST_BYTES_OF_AN_OBJECT {
            return Err(Broken::TooLarge { bytes });
        }

        if lines.next().is_some() {
            return Err(Broken::MoreThanAPointer);
        }

        Ok(Self { oid, bytes })
    }

    pub(crate) fn written(&self) -> String {
        if self.bytes == 0 {
            return String::new();
        }

        format!(
            "{VERSION}{}\n{DIGEST}{ALGORITHM}{}\n{SIZE}{}\n",
            SPECIFICATIONS[0], self.oid, self.bytes
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Broken, Pointer};

    const DIGEST: &str = "4d7a214614ab2935c943f9e0ff69d22eadbb8f32b1258daaa5e2ca24d17e2393";

    fn said(lines: &[&str]) -> String {
        lines.iter().flat_map(|line| [*line, "\n"]).collect()
    }

    #[test]
    fn a_pointer_is_read_as_git_lfs_writes_it_and_written_as_the_same() {
        let text = said(&[
            "version https://git-lfs.github.com/spec/v1",
            &format!("oid sha256:{DIGEST}"),
            "size 12345",
        ]);

        let pointer = Pointer::read(text.as_bytes()).expect("a pointer");

        assert_eq!(pointer.oid.to_string(), DIGEST);
        assert_eq!(pointer.bytes, 12345);
        assert_eq!(pointer.written(), text);
    }

    #[test]
    fn a_broken_pointer_is_refused_for_what_is_wrong_with_it() {
        let version = "version https://git-lfs.github.com/spec/v1";
        let digest = format!("oid sha256:{DIGEST}");
        let shouted = format!("oid sha256:{}", DIGEST.to_uppercase());

        let cases: [(&[&str], Broken); 13] = [
            (&["laurus = \"scene\""], Broken::NoPointer),
            (
                &["version https://git-lfs.github.com/spec/v7"],
                Broken::AnotherVersion,
            ),
            (&[version], Broken::NoDigest),
            (&[version, "<<<<<<< master"], Broken::NoDigest),
            (&[version, "ext-0-packed sha256:00"], Broken::Extended),
            (&[version, "oid md5:00", "size 1"], Broken::NotADigest),
            (&[version, "oid sha256:00", "size 1"], Broken::NotADigest),
            (&[version, &shouted, "size 1"], Broken::NotADigest),
            (&[version, &digest], Broken::NoSize),
            (&[version, &digest, "size -1"], Broken::NotASize),
            (
                &[version, &digest, "size 99999999999999999999999"],
                Broken::NotASize,
            ),
            (
                &[version, &digest, "size 9999999999999999"],
                Broken::TooLarge {
                    bytes: 9_999_999_999_999_999,
                },
            ),
            (
                &[version, &digest, "size 1", "size 2"],
                Broken::MoreThanAPointer,
            ),
        ];

        for (lines, broken) in cases {
            assert_eq!(
                Pointer::read(said(lines).as_bytes()),
                Err(broken),
                "{lines:?}"
            );
        }
    }
}
