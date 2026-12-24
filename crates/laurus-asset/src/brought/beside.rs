use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::files;

const HOLD_PICTURES: [&str; 14] = [
    "textures",
    "texture",
    "tex",
    "maps",
    "map",
    "images",
    "image",
    "img",
    "pictures",
    "materials",
    "material",
    "source",
    "sourceimages",
    "assets",
];
const UNPACKED_BESIDE_AN_FBX: &str = "fbm";
const READ: [&str; 7] = ["png", "jpg", "jpeg", "webp", "dds", "ktx2", "jpe"];
const DEEPEST_NAMED: usize = 8;

pub struct Beside {
    folder: PathBuf,
    holding: Vec<Held>,
}

struct Held {
    folder: PathBuf,
    names: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    At(PathBuf),
    OfAKindNotRead,
    Nowhere,
}

fn names_of(folder: &Path) -> Vec<String> {
    files::names_in(folder).into_iter().collect()
}

fn is_a_name(part: &str) -> bool {
    !part.is_empty() && part != "." && !part.contains(':') && !part.contains('\0')
}

fn parts_of(written: &str) -> Vec<&str> {
    let parts: Vec<&str> = written
        .trim()
        .trim_matches('"')
        .split(['/', '\\'])
        .filter(|part| is_a_name(part))
        .collect();
    let after_the_last_way_up = parts
        .iter()
        .rposition(|part| *part == "..")
        .map_or(0, |at| at + 1);

    let named = &parts[after_the_last_way_up..];

    named[named.len().saturating_sub(DEEPEST_NAMED)..].to_vec()
}

fn is_read(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| READ.iter().any(|read| read.eq_ignore_ascii_case(extension)))
}

fn stem_of(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

impl Held {
    fn of(folder: PathBuf) -> Self {
        Self {
            names: names_of(&folder),
            folder,
        }
    }

    fn named(&self, is_it: impl Fn(&str) -> bool) -> Option<PathBuf> {
        self.names
            .iter()
            .find(|name| is_it(name))
            .map(|name| self.folder.join(name))
    }
}

impl Beside {
    pub fn of(file: &Path) -> Self {
        let folder = file.parent().unwrap_or(Path::new("")).to_owned();
        let stem = file
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let look_in = if folder.as_os_str().is_empty() {
            Path::new(".")
        } else {
            &folder
        };

        let mut others: Vec<PathBuf> = fs::read_dir(look_in)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.path().is_dir())
            .filter(|entry| {
                let name = entry.file_name().to_string_lossy().to_lowercase();

                HOLD_PICTURES.contains(&name.as_str())
                    || name.strip_suffix(UNPACKED_BESIDE_AN_FBX) == Some(&format!("{stem}."))
            })
            .map(|entry| folder.join(entry.file_name()))
            .collect();

        others.sort();

        Self {
            holding: [folder.clone()]
                .into_iter()
                .chain(others)
                .map(Held::of)
                .collect(),
            folder,
        }
    }

    fn at_any_end_of(&self, parts: &[&str]) -> Option<PathBuf> {
        (0..parts.len())
            .map(|from| self.folder.join(parts[from..].iter().collect::<PathBuf>()))
            .find(|path| files::is_file(path))
    }

    fn in_any_folder(&self, is_it: impl Fn(&str) -> bool) -> Option<PathBuf> {
        self.holding.iter().find_map(|held| held.named(&is_it))
    }

    pub fn file(&self, written: &str) -> Option<PathBuf> {
        let parts = parts_of(written);
        let name = parts.last()?;

        self.at_any_end_of(&parts)
            .or_else(|| self.in_any_folder(|held| held.eq_ignore_ascii_case(name)))
    }

    pub fn picture(&self, written: &str) -> Found {
        let parts = parts_of(written);
        let Some(name) = parts.last() else {
            return Found::Nowhere;
        };
        let found = self.file(written);

        if let Some(found) = &found
            && is_read(name)
        {
            return Found::At(found.clone());
        }

        let of_another_kind = self.in_any_folder(|held| {
            is_read(held) && stem_of(held).eq_ignore_ascii_case(stem_of(name))
        });

        match (of_another_kind, found) {
            (Some(other), _) => Found::At(other),
            (None, Some(_)) => Found::OfAKindNotRead,
            (None, None) => Found::Nowhere,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use laurus_fuzz::Scratch;

    use super::{Beside, Found};

    #[test]
    fn a_picture_named_by_a_path_of_another_machine_is_found_beside_the_model_and_nowhere_else() {
        let scratch = Scratch::made();

        for folder in ["kit/textures", "kit/Chair.fbm", "kit/deep/er"] {
            fs::create_dir_all(scratch.path(folder)).expect("a folder");
        }

        for file in [
            "out.png",
            "kit/wood.png",
            "kit/deep/er/seat.png",
            "kit/textures/Cloth.JPG",
            "kit/Chair.fbm/rust.png",
            "kit/textures/paint.png",
            "kit/raw.tga",
        ] {
            scratch.write(file, b"a picture");
        }

        let beside = Beside::of(&scratch.path("kit/chair.fbx"));

        for (written, found) in [
            ("wood.png", "kit/wood.png"),
            ("C:\\Users\\someone\\work\\wood.png", "kit/wood.png"),
            ("D:\\work\\deep\\er\\seat.png", "kit/deep/er/seat.png"),
            ("/home/someone/CLOTH.jpg", "kit/textures/Cloth.JPG"),
            ("..\\..\\rust.png", "kit/Chair.fbm/rust.png"),
            ("paint.tga", "kit/textures/paint.png"),
            ("\"wood.png\"", "kit/wood.png"),
        ] {
            assert_eq!(
                beside.picture(written),
                Found::At(scratch.path(found)),
                "{written}"
            );
        }

        assert_eq!(beside.picture("raw.tga"), Found::OfAKindNotRead);

        for nowhere in ["../out.png", "out.png", "", "..", "/", "C:\\", "seat.png"] {
            assert_eq!(beside.picture(nowhere), Found::Nowhere, "{nowhere}");
        }
    }
}
