pub mod shelf;
pub mod sweep;

use std::{
    fmt::Write as _,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use laurus_core::span;

pub use crate::library::sweep::{Stale, Swept, Why};
use crate::{
    error::{Error, Result},
    files,
    library::shelf::{
        MODELS, MODELS_COOKED_AS, PICTURES, PORTRAITS, PORTRAITS_DRAWN_AS, Shelf, TEXTURES,
        TEXTURES_COOKED_AS,
    },
    model::{BYTES_OF_A_NAME, Model},
    picture::{Picture, decoded},
    texture::{Role, Texture},
    tidied::Tidied,
};

pub const COOKED: &str = "cooked";

const MOST_BYTES_OF_A_PICTURE: u64 = 1 << 29;
const MOST_BYTES_OF_A_PORTRAIT: u64 = 1 << 22;
const MOST_ACROSS_A_PORTRAIT: u32 = 1024;

#[derive(Clone, Debug, Default)]
pub struct Wanted {
    given_up: Arc<AtomicBool>,
}

impl Wanted {
    pub fn give_up(&self) {
        self.given_up.store(true, Ordering::Relaxed);
    }

    #[must_use]
    pub fn is_given_up(&self) -> bool {
        self.given_up.load(Ordering::Relaxed)
    }

    fn still(&self) -> Result<()> {
        if self.is_given_up() {
            return Err(Error::GivenUp);
        }

        Ok(())
    }
}

pub struct Library {
    folder: PathBuf,
    wanted: Wanted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    JustNow,
    Before,
}

#[derive(Debug)]
pub struct Cooked<T> {
    pub name: [u8; BYTES_OF_A_NAME],
    pub made: Made,
    pub tidied: Option<Tidied>,
    pub it: T,
}

impl<T> Cooked<T> {
    const fn before(name: [u8; BYTES_OF_A_NAME], it: T) -> Self {
        Self {
            name,
            made: Made::Before,
            tidied: None,
            it,
        }
    }
}

fn named(kind: &[u8], cooked_as: u32, parts: &[&[u8]]) -> [u8; BYTES_OF_A_NAME] {
    let mut hasher = blake3::Hasher::new();

    hasher.update(kind);
    hasher.update(&cooked_as.to_le_bytes());

    for part in parts {
        hasher.update(&(part.len() as u64).to_le_bytes());
        hasher.update(part);
    }

    *hasher.finalize().as_bytes()
}

fn name_of_a_model([model, textures]: [u32; 2], source: &[&[u8]]) -> [u8; BYTES_OF_A_NAME] {
    let textures = textures.to_le_bytes();

    named(b"model", model, &[&[&textures[..]], source].concat())
}

fn name_of_a_texture(source: &[u8], role: Role) -> [u8; BYTES_OF_A_NAME] {
    named(b"texture", TEXTURES_COOKED_AS, &[&role.tag(), source])
}

fn name_of_a_portrait(model: &[u8; BYTES_OF_A_NAME]) -> [u8; BYTES_OF_A_NAME] {
    named(b"portrait", PORTRAITS_DRAWN_AS, &[model])
}

pub(crate) fn portrait_in(png: &[u8]) -> Result<Picture> {
    let picture = decoded(png)?;

    if picture.width > MOST_ACROSS_A_PORTRAIT || picture.height > MOST_ACROSS_A_PORTRAIT {
        return Err(Error::PictureSize {
            width: picture.width,
            height: picture.height,
        });
    }

    Ok(picture)
}

fn cooked_texture(source: &[u8], role: Role) -> Result<Texture> {
    let _cooks = span("cook a texture");

    Texture::from_source(source, role)
}

impl Library {
    pub fn in_folder(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
            wanted: Wanted::default(),
        }
    }

    pub fn while_it_is(self, wanted: Wanted) -> Self {
        Self { wanted, ..self }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn of_the_pack_around(&self, file: &Path) -> Option<Self> {
        let pack = files::pack_around(file)?;

        Some(Self {
            folder: pack.join(COOKED),
            wanted: self.wanted.clone(),
        })
    }

    fn is_packed(&self) -> bool {
        files::pack_around(&self.folder).is_some()
    }

    fn path_on(&self, shelf: &Shelf, name: &[u8; BYTES_OF_A_NAME]) -> PathBuf {
        let mut file = String::with_capacity(BYTES_OF_A_NAME * 2);

        for byte in name {
            write!(file, "{byte:02x}").ok();
        }

        self.folder.join(shelf.folder).join(file)
    }

    pub fn path_of_texture(&self, name: &[u8; BYTES_OF_A_NAME]) -> PathBuf {
        self.path_on(&TEXTURES, name)
    }

    pub fn path_of_picture(&self, name: &[u8; BYTES_OF_A_NAME]) -> PathBuf {
        self.path_on(&PICTURES, name)
    }

    pub fn path_of_model(&self, name: &[u8; BYTES_OF_A_NAME]) -> PathBuf {
        self.path_on(&MODELS, name)
    }

    pub fn path_of_portrait(&self, model: &[u8; BYTES_OF_A_NAME]) -> PathBuf {
        self.path_on(&PORTRAITS, &name_of_a_portrait(model))
    }

    pub(crate) fn name_of_a_model_from(source: &[&[u8]]) -> [u8; BYTES_OF_A_NAME] {
        name_of_a_model([MODELS_COOKED_AS, TEXTURES_COOKED_AS], source)
    }

    pub(crate) fn name_of_a_packed_model(path: &Path) -> [u8; BYTES_OF_A_NAME] {
        named(
            b"packed",
            MODELS_COOKED_AS,
            &[path.as_os_str().as_encoded_bytes()],
        )
    }

    pub fn portrait(&self, model: &[u8; BYTES_OF_A_NAME]) -> Result<Picture> {
        self.wanted.still()?;

        let path = self.path_of_portrait(model);
        let bytes = files::bytes_of(&path).map_err(|source| Error::Reading {
            path: path.clone(),
            source,
        })?;

        if bytes > MOST_BYTES_OF_A_PORTRAIT {
            return Err(Error::TooLarge {
                path,
                bytes,
                most: MOST_BYTES_OF_A_PORTRAIT,
            });
        }

        PORTRAITS.used(&path, portrait_in)
    }

    pub fn keeps_a_portrait(&self, model: &[u8; BYTES_OF_A_NAME], png: &[u8]) -> Result<()> {
        if self.is_packed() {
            return Ok(());
        }

        PORTRAITS.keeps(&self.path_of_portrait(model), png)
    }

    fn texture_on(&self, shelf: &Shelf, name: &[u8; BYTES_OF_A_NAME]) -> Result<Texture> {
        self.wanted.still()?;

        shelf.used(&self.path_on(shelf, name), Texture::unpacked)
    }

    pub fn texture(&self, name: &[u8; BYTES_OF_A_NAME]) -> Result<Texture> {
        self.texture_on(&TEXTURES, name)
    }

    pub fn bytes_of_a_texture(&self, name: &[u8; BYTES_OF_A_NAME]) -> u64 {
        files::bytes_of(&self.path_of_texture(name)).unwrap_or(0)
    }

    pub(crate) fn model_packed_at(&self, path: &Path) -> Result<Cooked<Model>> {
        self.wanted.still()?;

        Ok(Cooked::before(
            Self::name_of_a_packed_model(path),
            MODELS.used(path, Model::unpacked)?,
        ))
    }

    pub fn picture(&self, path: &Path, role: Role) -> Result<Cooked<Texture>> {
        let reading = |source| Error::Reading {
            path: path.to_owned(),
            source,
        };
        let bytes = files::bytes_of(path).map_err(reading)?;

        if bytes > MOST_BYTES_OF_A_PICTURE {
            return Err(Error::TooLarge {
                path: path.to_owned(),
                bytes,
                most: MOST_BYTES_OF_A_PICTURE,
            });
        }

        let source = files::read(path).map_err(reading)?;
        let name = name_of_a_texture(&source, role);

        if let Ok(it) = self.texture_on(&PICTURES, &name) {
            return Ok(Cooked::before(name, it));
        }

        let cooked = match self.texture(&name) {
            Ok(it) => Cooked::before(name, it),

            Err(_) => Cooked {
                name,
                made: Made::JustNow,
                tidied: None,
                it: cooked_texture(&source, role)?,
            },
        };

        if !self.is_packed() {
            PICTURES.keeps(&self.path_of_picture(&name), &cooked.it.packed())?;
        }

        Ok(cooked)
    }

    pub(crate) fn texture_from(&self, source: &[u8], role: Role) -> Result<Cooked<Texture>> {
        self.wanted.still()?;

        let name = name_of_a_texture(source, role);

        if let Ok(it) = self.texture(&name) {
            return Ok(Cooked::before(name, it));
        }

        let it = cooked_texture(source, role)?;

        TEXTURES.keeps(&self.path_of_texture(&name), &it.packed())?;

        Ok(Cooked {
            name,
            made: Made::JustNow,
            tidied: None,
            it,
        })
    }

    pub(crate) fn model_from(
        &self,
        source: &[&[u8]],
        make: impl FnOnce() -> Result<(Model, Tidied)>,
    ) -> Result<Cooked<Model>> {
        self.wanted.still()?;

        let name = Self::name_of_a_model_from(source);
        let path = self.path_of_model(&name);

        if let Ok(it) = MODELS.used(&path, Model::unpacked) {
            let all_there = it
                .textures
                .iter()
                .all(|name| files::is_file(&self.path_of_texture(name)));

            if all_there {
                return Ok(Cooked::before(name, it));
            }
        }

        let (it, tidied) = {
            let _cooks = span("cook a model");

            make()?
        };

        MODELS.keeps(&path, &it.packed())?;

        Ok(Cooked {
            name,
            made: Made::JustNow,
            tidied: Some(tidied),
            it,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::name_of_a_model;

    #[test]
    fn a_model_is_cooked_again_when_either_it_or_its_textures_would_be_cooked_otherwise() {
        let source: &[&[u8]] = &[b"a document", b"a buffer"];
        let name = name_of_a_model([5, 5], source);

        assert_eq!(name, name_of_a_model([5, 5], source));
        assert_ne!(name, name_of_a_model([6, 5], source));
        assert_ne!(name, name_of_a_model([5, 6], source));
    }
}
