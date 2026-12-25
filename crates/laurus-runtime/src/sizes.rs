use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use laurus_asset::{COOKED, Pack, write_whole};
use serde_json::{Value, json};

use crate::error::{Error, Result};

const MODELS_COOKED: &str = "models";
const TEXTURES_COOKED: [&str; 3] = ["textures", "pictures", "panoramas"];

const INDEX_OF_THE_PACK: &str = "game.laurus, its index";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Content {
    Program,
    Libraries,
    Textures,
    Models,
    Sounds,
    Videos,
    Terrain,
    Fonts,
    ScenesAndScripts,
    Rest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stored {
    pub name: String,
    pub kind: Content,
    pub bytes: u64,
    pub sources: Vec<String>,
    pub same_as: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sizes {
    files: Vec<Stored>,
}

#[derive(Default)]
pub(crate) struct Sources {
    pub(crate) of: BTreeMap<String, BTreeSet<String>>,
    pub(crate) terrain: BTreeSet<String>,
}

impl Content {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Program => "program",
            Self::Libraries => "libraries",
            Self::Textures => "textures",
            Self::Models => "models",
            Self::Sounds => "sounds",
            Self::Videos => "videos",
            Self::Terrain => "terrain",
            Self::Fonts => "fonts",
            Self::ScenesAndScripts => "scenes and scripts",
            Self::Rest => "the rest",
        }
    }

    fn of_the_name(name: &str) -> Self {
        let mut parts = name.split('/');

        if parts.next() == Some(COOKED) {
            return match parts.next() {
                Some(MODELS_COOKED) => Self::Models,
                Some(shelf) if TEXTURES_COOKED.contains(&shelf) => Self::Textures,
                _ => Self::Rest,
            };
        }

        let file = name.rsplit('/').next().unwrap_or(name);
        let lowered = file.to_ascii_lowercase();

        if lowered.ends_with(".so") || lowered.contains(".so.") || lowered.ends_with(".dll") {
            return Self::Libraries;
        }

        match lowered.rsplit_once('.').map(|(_, extension)| extension) {
            Some(
                "png" | "jpg" | "jpeg" | "ktx2" | "dds" | "exr" | "hdr" | "webp" | "aseprite"
                | "ase" | "cube" | "ies",
            ) => Self::Textures,
            Some("glb" | "gltf" | "obj" | "fbx") => Self::Models,
            Some("ogg" | "wav" | "flac" | "opus" | "mp3") => Self::Sounds,
            Some("webm" | "mkv") => Self::Videos,
            Some("ttf" | "otf" | "ttc") => Self::Fonts,
            Some("toml" | "rhai" | "slang") => Self::ScenesAndScripts,
            _ => Self::Rest,
        }
    }
}

impl Sources {
    fn kind_of(&self, name: &str) -> Content {
        let is_terrain = self.terrain.iter().any(|file| {
            name.strip_suffix(file.as_str())
                .is_some_and(|before| before.is_empty() || before.ends_with('/'))
        });

        if is_terrain {
            Content::Terrain
        } else {
            Content::of_the_name(name)
        }
    }

    fn sources_of(&self, name: &str) -> Vec<String> {
        self.of.get(name).map_or_else(
            || vec![name.to_owned()],
            |sources| sources.iter().cloned().collect(),
        )
    }
}

fn length_of(path: &Path) -> Result<u64> {
    std::fs::metadata(path)
        .map(|metadata| metadata.len())
        .map_err(|source| Error::MeasuringTheExport {
            path: path.to_owned(),
            source,
        })
}

impl Sizes {
    pub(crate) fn measured(
        pack: &Path,
        sources: &Sources,
        program: &Path,
        beside: &[(&Path, Content)],
    ) -> Result<Self> {
        let packed = Pack::opened(pack).map_err(|source| Error::Asset { source })?;
        let mut first_with: BTreeMap<Vec<[u8; 32]>, &str> = BTreeMap::new();
        let mut files = Vec::new();
        let mut in_entries = 0;

        for name in packed.names() {
            let bytes = packed.stored_bytes_of(name).unwrap_or_default();
            let digests = packed.digests_of(name).unwrap_or_default();
            let same_as = if digests.is_empty() {
                None
            } else {
                let first = *first_with.entry(digests).or_insert(name);

                (first != name).then(|| first.to_owned())
            };

            in_entries += bytes;
            files.push(Stored {
                name: name.to_owned(),
                kind: sources.kind_of(name),
                bytes,
                sources: sources.sources_of(name),
                same_as,
            });
        }

        files.push(Stored {
            name: INDEX_OF_THE_PACK.to_owned(),
            kind: Content::Rest,
            bytes: length_of(pack)?.saturating_sub(in_entries),
            sources: Vec::new(),
            same_as: None,
        });

        for (path, kind) in [(program, Content::Program)].iter().chain(beside) {
            let folder = pack.parent().unwrap_or(Path::new(""));

            files.push(Stored {
                name: path
                    .strip_prefix(folder)
                    .unwrap_or(path)
                    .display()
                    .to_string(),
                kind: *kind,
                bytes: length_of(path)?,
                sources: Vec::new(),
                same_as: None,
            });
        }

        files.sort_by(|one, other| {
            other
                .bytes
                .cmp(&one.bytes)
                .then_with(|| one.name.cmp(&other.name))
        });

        Ok(Self { files })
    }

    pub fn whole(&self) -> u64 {
        self.files.iter().map(|file| file.bytes).sum()
    }

    pub fn by_kind(&self) -> Vec<(Content, u64)> {
        let mut kinds: BTreeMap<Content, u64> = BTreeMap::new();

        for file in &self.files {
            *kinds.entry(file.kind).or_default() += file.bytes;
        }

        let mut kinds: Vec<_> = kinds.into_iter().collect();

        kinds.sort_by(|one, other| other.1.cmp(&one.1).then_with(|| one.0.cmp(&other.0)));

        kinds
    }

    pub fn largest(&self, most: usize) -> &[Stored] {
        &self.files[..most.min(self.files.len())]
    }

    pub fn files(&self) -> &[Stored] {
        &self.files
    }

    fn as_json(&self) -> Value {
        let kinds: Vec<Value> = self
            .by_kind()
            .into_iter()
            .map(|(kind, bytes)| json!({ "kind": kind.name(), "bytes": bytes }))
            .collect();
        let files: Vec<Value> = self
            .files
            .iter()
            .map(|file| {
                json!({
                    "name": file.name,
                    "kind": file.kind.name(),
                    "bytes": file.bytes,
                    "sources": file.sources,
                    "same_as": file.same_as,
                })
            })
            .collect();

        json!({ "bytes": self.whole(), "kinds": kinds, "files": files })
    }

    pub fn written(&self, path: &Path) -> Result<()> {
        let text = format!("{:#}\n", self.as_json());

        write_whole(path, &[text.as_bytes()]).map_err(|source| Error::Asset { source })
    }
}

impl Stored {
    pub fn said(&self) -> String {
        let mut said = self.name.clone();

        if self.sources.iter().any(|source| *source != self.name) {
            said = format!("{said} ({})", self.sources.join(", "));
        }

        if let Some(same) = &self.same_as {
            said = format!("{said}, the same as {same}");
        }

        said
    }
}

#[cfg(test)]
mod tests {
    use super::{Content, Sources};

    #[test]
    fn what_is_packed_is_of_the_kind_its_place_and_name_say() {
        let sources = Sources {
            terrain: ["hills.png".to_owned()].into(),
            ..Sources::default()
        };

        for (name, kind) in [
            ("cooked/models/00ab", Content::Models),
            ("cooked/textures/00ab", Content::Textures),
            ("cooked/surfaces/00ab", Content::Rest),
            ("models/ball.glb", Content::Models),
            ("sounds/step.OGG", Content::Sounds),
            ("film.webm", Content::Videos),
            ("fonts/a.ttf", Content::Fonts),
            ("first.toml", Content::ScenesAndScripts),
            ("lib/libx.so.3", Content::Libraries),
            ("hills.png", Content::Terrain),
            ("packs/a/hills.png", Content::Terrain),
            ("foothills.png", Content::Textures),
            ("notes", Content::Rest),
        ] {
            assert_eq!(sources.kind_of(name), kind, "{name}");
        }
    }
}
