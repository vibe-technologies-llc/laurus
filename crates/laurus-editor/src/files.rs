use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::glyph;

const MOST_LOOKED_AT: usize = 50_000;
const PROJECT: &str = "project.toml";
const DEEPEST: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Scene,
    Model,
    Sound,
    Script,
    Picture,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Found {
    pub kind: Kind,
    pub file: String,
}

#[derive(Clone, Debug, Default)]
pub struct Files {
    found: Vec<Found>,
    looked_in: Vec<PathBuf>,
}

impl Kind {
    pub const ALL: [Self; 5] = [
        Self::Scene,
        Self::Model,
        Self::Sound,
        Self::Script,
        Self::Picture,
    ];

    fn of(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "toml" if path.file_name()? != PROJECT => Some(Self::Scene),
            "gltf" | "glb" => Some(Self::Model),
            "ogg" | "wav" | "flac" | "mp3" => Some(Self::Sound),
            "rhai" => Some(Self::Script),
            "png" | "jpg" | "jpeg" => Some(Self::Picture),
            _ => None,
        }
    }

    pub const fn named(self) -> &'static str {
        match self {
            Self::Scene => "Scenes",
            Self::Model => "Models",
            Self::Sound => "Sounds",
            Self::Script => "Scripts",
            Self::Picture => "Pictures",
        }
    }

    pub const fn glyph(self) -> &'static str {
        match self {
            Self::Scene => glyph::SCENE,
            Self::Model => glyph::MODEL,
            Self::Sound => glyph::SOUND,
            Self::Script => glyph::SCRIPT,
            Self::Picture => glyph::PICTURE,
        }
    }
}

fn relative(root: &Path, path: &Path) -> Option<String> {
    let parts = path
        .strip_prefix(root)
        .ok()?
        .components()
        .map(|part| part.as_os_str().to_str())
        .collect::<Option<Vec<_>>>()?;

    Some(parts.join("/"))
}

impl Files {
    pub fn within(folders: &[&Path]) -> Self {
        let mut files = Self {
            found: Vec::new(),
            looked_in: folders.iter().map(|folder| (*folder).to_owned()).collect(),
        };

        files.look_again();
        files
    }

    pub fn look_again(&mut self) {
        let mut left = MOST_LOOKED_AT;

        self.found.clear();

        for root in &self.looked_in {
            let mut folders = vec![(root.clone(), 0)];

            while let Some((folder, depth)) = folders.pop() {
                let Ok(entries) = fs::read_dir(&folder) else {
                    continue;
                };

                for entry in entries.flatten() {
                    if left == 0 {
                        tracing::warn!(
                            folder = %root.display(),
                            "there are more files than are listed"
                        );

                        break;
                    }

                    left -= 1;

                    let path = entry.path();
                    let is_hidden = entry.file_name().as_encoded_bytes().starts_with(b".");
                    let Ok(is) = fs::metadata(&path) else {
                        continue;
                    };

                    if is_hidden {
                        continue;
                    }

                    if is.is_dir() {
                        if depth < DEEPEST {
                            folders.push((path, depth + 1));
                        }
                    } else if let (Some(kind), Some(file)) =
                        (Kind::of(&path), relative(root, &path))
                    {
                        self.found.push(Found { kind, file });
                    }
                }
            }
        }

        self.found.sort();
        self.found.dedup();
    }

    pub fn of(&self, kind: Kind) -> impl Iterator<Item = &Found> {
        self.found.iter().filter(move |found| found.kind == kind)
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process};

    use super::{Files, Found, Kind};

    #[test]
    fn files_are_found_by_what_a_scene_would_call_them() {
        let folder = env::temp_dir().join(format!("laurus-editor-files-{}", process::id()));

        fs::create_dir_all(folder.join("a/b")).expect("a folder");

        for file in ["a/b/Chair.GLB", "a/b/chair.bin", "hum.ogg", ".hidden.ogg"] {
            fs::write(folder.join(file), []).expect("a file");
        }

        let files = Files::within(&[&folder, &folder, &folder.join("nowhere")]);

        assert_eq!(
            files.of(Kind::Model).collect::<Vec<_>>(),
            [&Found {
                kind: Kind::Model,
                file: "a/b/Chair.GLB".to_owned(),
            }]
        );
        assert_eq!(files.of(Kind::Sound).count(), 1);
        assert_eq!(files.of(Kind::Script).count(), 0);

        fs::remove_dir_all(&folder).ok();
    }
}
