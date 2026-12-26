use std::{
    fs,
    path::{Component, Path, PathBuf},
    time::UNIX_EPOCH,
};

use crate::{
    error::{Error, Result, Unsupported},
    stored::read_whole,
    tailored::Tailored,
};

pub const MOST_BYTES: u64 = 4 << 30;
pub const INLINE: &str = "data:";
const INLINE_CODING: &str = ";base64,";
const SAID_OF_A_SIDE: &[u8] = b"most across";
const SAID_TO_TURN_GREEN: &[u8] = b"turns green";
const SAID_AS_NUMBERS: &[u8] = b"as numbers";
const SAID_NOT_TO_PACK: &[u8] = b"unpacked";
const SAID_OF_A_SCALE: &[u8] = b"scale";
const SAID_TO_TURN: &[u8] = b"turned";
const SAID_TO_LEAVE_OUT: &[u8] = b"leaves out";
const SAID_OF_CLIPS_A_SECOND: &[u8] = b"clips a second";

pub struct Folder {
    path: PathBuf,
}

fn unescaped(link: &str) -> Vec<u8> {
    let digit = |byte: Option<&u8>| byte.and_then(|byte| char::from(*byte).to_digit(16));
    let bytes = link.as_bytes();
    let mut plain = Vec::with_capacity(bytes.len());
    let mut at = 0;

    while let Some(byte) = bytes.get(at) {
        match (*byte, digit(bytes.get(at + 1)), digit(bytes.get(at + 2))) {
            (b'%', Some(high), Some(low)) => {
                plain.push((high * 16 + low) as u8);
                at += 3;
            }

            (byte, ..) => {
                plain.push(byte);
                at += 1;
            }
        }
    }

    plain
}

fn out_of_base64(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    let mut held = 0_u32;
    let mut bits = 0;

    for letter in text.trim_end_matches('=').bytes() {
        let six = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };

        held = held << 6 | u32::from(six);
        bits += 6;

        if bits >= 8 {
            bits -= 8;
            bytes.push((held >> bits) as u8);
        }
    }

    Some(bytes)
}

pub fn length_and_time_of(file: &Path) -> Vec<u8> {
    let Ok(held) = fs::metadata(file) else {
        return Vec::new();
    };
    let changed = held
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_nanos());

    [&held.len().to_le_bytes()[..], &changed.to_le_bytes()[..]].concat()
}

pub fn what_is_asked_of(picture: &Path) -> Vec<u8> {
    let says = Tailored::of(picture);
    let mut stamp = Vec::new();

    if let Some(most) = says.most_across {
        stamp.extend(SAID_OF_A_SIDE);
        stamp.extend(most.to_le_bytes());
    }

    if says.turns_green == Some(true) {
        stamp.extend(SAID_TO_TURN_GREEN);
    }

    if let Some(as_numbers) = says.as_numbers {
        stamp.extend(SAID_AS_NUMBERS);
        stamp.push(u8::from(as_numbers));
    }

    if says.packs == Some(false) {
        stamp.extend(SAID_NOT_TO_PACK);
    }

    stamp
}

pub fn what_is_asked_of_a_model(says: &Tailored) -> Vec<u8> {
    let mut stamp = Vec::new();

    if let Some(scale) = says.scale.filter(|scale| *scale != 1.0) {
        stamp.extend(SAID_OF_A_SCALE);
        stamp.extend(scale.to_bits().to_le_bytes());
    }

    if let Some(turned) = says.turned {
        let wrapped = turned.map(|part| {
            let part = part.rem_euclid(360.0);

            if part == 360.0 { 0.0 } else { part }
        });

        if wrapped != [0.0; 3] {
            stamp.extend(SAID_TO_TURN);

            for part in wrapped {
                stamp.extend(part.to_bits().to_le_bytes());
            }
        }
    }

    if let Some(leaves_out) = says.leaves_out.as_deref().filter(|list| !list.is_empty()) {
        stamp.extend(SAID_TO_LEAVE_OUT);
        stamp.extend((leaves_out.len() as u64).to_le_bytes());

        for pattern in leaves_out {
            let text = pattern.as_str().as_bytes();

            stamp.extend((text.len() as u64).to_le_bytes());
            stamp.extend(text);
        }
    }

    if let Some(rate) = says.clips_a_second {
        stamp.extend(SAID_OF_CLIPS_A_SECOND);
        stamp.extend(rate.to_le_bytes());
    }

    stamp
}

impl Folder {
    pub fn holding(file: &Path) -> Self {
        Self {
            path: file.parent().unwrap_or(Path::new("")).to_owned(),
        }
    }

    pub fn inside(&self, link: &str) -> Result<PathBuf> {
        if link.contains("://") {
            return Err(Error::Unsupported(Unsupported::Link));
        }

        let relative = String::from_utf8(unescaped(link))
            .map(PathBuf::from)
            .map_err(|_| Error::Unsupported(Unsupported::Link))?;
        let stays = relative
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));

        if stays {
            Ok(self.path.join(relative))
        } else {
            Err(Error::LeavesTheFolder { path: relative })
        }
    }

    pub fn stamp_of(&self, link: &str) -> Vec<u8> {
        let mut stamp = link.as_bytes().to_vec();

        if let Ok(path) = self.inside(link) {
            stamp.extend(length_and_time_of(&path));
            stamp.extend(what_is_asked_of(&path));
        }

        stamp
    }

    pub fn fetched(&self, link: &str) -> Result<Vec<u8>> {
        match link.strip_prefix(INLINE) {
            Some(inline) => inline
                .split_once(INLINE_CODING)
                .and_then(|(_, text)| out_of_base64(text))
                .ok_or(Error::Unsupported(Unsupported::Link)),

            None => read_whole(&self.inside(link)?, MOST_BYTES),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{Folder, out_of_base64};
    use crate::error::Error;

    #[test]
    fn a_link_stays_inside_its_folder() {
        let folder = Folder::holding(Path::new("/models/one/scene.gltf"));

        assert_eq!(
            folder.inside("./a%20b/c.png").expect("a path inside"),
            PathBuf::from("/models/one/./a b/c.png")
        );

        for leaves in [
            "../x.png",
            "/etc/passwd",
            "a/../../x",
            "%2e%2e/x",
            "a/%2E%2E/x",
        ] {
            assert!(
                matches!(folder.inside(leaves), Err(Error::LeavesTheFolder { .. })),
                "{leaves}"
            );
        }

        assert!(matches!(
            folder.inside("https://example.com/x"),
            Err(Error::Unsupported(_))
        ));
    }

    #[test]
    fn inline_data_is_read_as_it_was_written() {
        let folder = Folder::holding(Path::new("scene.gltf"));

        assert_eq!(
            folder
                .fetched("data:application/octet-stream;base64,TGF1cnVzIQ==")
                .expect("inline bytes"),
            b"Laurus!"
        );
        assert_eq!(out_of_base64("T*"), None);
    }
}
