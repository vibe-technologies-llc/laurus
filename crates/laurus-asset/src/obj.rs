mod material;
mod scanned;
mod shape;

use std::path::{Path, PathBuf};

pub use self::scanned::Misspelt;
use self::{
    material::Materials,
    scanned::{Scanned, lines_saying},
    shape::Pieces,
};
use crate::{
    brought::{
        Sourced,
        beside::{Beside, Found},
        stamp_of,
        told::Told,
    },
    error::{Error, Result},
    folder::MOST_BYTES,
    library::Library,
    model::Model,
    stored::read_whole,
    tailored::Tailored,
    tidied::Tidied,
};

const READ_AS: u32 = 1;
const MOST_BYTES_OF_MATERIALS: u64 = 64 << 20;
const NAMES_ITS_MATERIALS: &[u8] = b"mtllib";

pub struct ObjSourced {
    read_as: [u8; 4],
    text: Vec<u8>,
    beside: Beside,
    materials: Vec<Vec<u8>>,
    missing: Vec<String>,
    stamps: Vec<Vec<u8>>,
}

struct Linked {
    files: Vec<PathBuf>,
    missing: Vec<String>,
}

fn libraries_of(text: &[u8], beside: &Beside) -> Linked {
    let mut linked = Linked {
        files: Vec::new(),
        missing: Vec::new(),
    };

    for line in lines_saying(text, NAMES_ITS_MATERIALS) {
        let whole = line.name().into_owned();

        if let Some(file) = beside.file(&whole) {
            linked.files.push(file);

            continue;
        }

        for word in line.words() {
            let word = String::from_utf8_lossy(word).into_owned();

            match beside.file(&word) {
                Some(file) => linked.files.push(file),
                None => linked.missing.push(word),
            }
        }
    }

    linked.files.sort();
    linked.files.dedup();

    linked
}

fn pictures_of<'a>(materials: &'a Materials, beside: &'a Beside) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = materials
        .pictures()
        .filter_map(|written| match beside.picture(written) {
            Found::At(path) => Some(path),
            Found::OfAKindNotRead | Found::Nowhere => None,
        })
        .collect();

    found.sort();
    found.dedup();

    found
}

fn materials_in(texts: &[Vec<u8>]) -> Materials {
    let mut materials = Materials::default();

    for text in texts {
        materials.read(text);
    }

    materials
}

fn read_all(files: &[PathBuf]) -> Result<Vec<Vec<u8>>> {
    files
        .iter()
        .map(|file| read_whole(file, MOST_BYTES_OF_MATERIALS))
        .collect()
}

pub fn links_of(path: &Path) -> Result<Vec<PathBuf>> {
    let text = read_whole(path, MOST_BYTES)?;
    let beside = Beside::of(path);

    let libraries = libraries_of(&text, &beside).files;
    let materials = materials_in(&read_all(&libraries)?);
    let pictures = pictures_of(&materials, &beside);

    Ok(libraries.into_iter().chain(pictures).collect())
}

pub fn nodes_of(path: &Path) -> Result<Vec<String>> {
    let text = read_whole(path, MOST_BYTES)?;
    let scanned = Scanned::of(&text)?;

    Ok(Pieces::of(&scanned).names())
}

impl ObjSourced {
    pub fn read(path: &Path) -> Result<Self> {
        let text = read_whole(path, MOST_BYTES)?;
        let beside = Beside::of(path);

        let Linked { files, missing } = libraries_of(&text, &beside);
        let materials = read_all(&files)?;
        let stamps = pictures_of(&materials_in(&materials), &beside)
            .iter()
            .map(|picture| stamp_of(path, picture))
            .collect();

        Ok(Self {
            read_as: READ_AS.to_le_bytes(),
            text,
            beside,
            materials,
            missing,
            stamps,
        })
    }

    fn told(self, path: &Path) -> Result<Told> {
        let model = path.display().to_string();
        let scanned = Scanned::of(&self.text)?;

        drop(self.text);

        if !self.missing.is_empty() {
            tracing::warn!(
                model,
                files = ?self.missing,
                "the materials of a model are not beside it"
            );
        }

        if scanned.curves > 0 {
            tracing::warn!(
                model,
                lines = scanned.curves,
                "curves, lines and points of a model are left out"
            );
        }

        let mut told = Told::default();
        let pieces = Pieces::of(&scanned);
        let materials = materials_in(&self.materials);

        let materials = pieces
            .materials
            .iter()
            .map(|name| materials.look(name, &self.beside).told(&mut told, &model))
            .collect::<Result<Vec<_>>>()?;

        pieces.told(scanned, &mut told, &materials);

        if told.document.meshes.is_empty() {
            return Err(Error::HoldsNoFace {
                path: path.to_owned(),
            });
        }

        Ok(told)
    }
}

impl Sourced for ObjSourced {
    fn parts(&self) -> Vec<&[u8]> {
        [&self.read_as[..], &self.text[..]]
            .into_iter()
            .chain(self.materials.iter().map(|text| &text[..]))
            .chain(self.stamps.iter().map(|stamp| &stamp[..]))
            .collect()
    }

    fn made(self, path: &Path, says: &Tailored, library: &Library) -> Result<(Model, Tidied)> {
        self.told(path)?.made(path, says, library)
    }
}
