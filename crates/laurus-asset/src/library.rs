use std::{
    fmt::Write as _,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use crate::{
    error::{Error, Result},
    files,
    model::{self, BYTES_OF_A_NAME, Model},
    stored::{Kind, read_stored, write_stored},
    texture::{self, Role, Texture},
    tidied::Tidied,
};

const TEXTURES_COOKED_AS: u32 = 5;
const MODELS_COOKED_AS: u32 = 5;
const MOST_BYTES_OF_A_PICTURE: u64 = 1 << 29;

#[derive(Clone, Debug, Default)]
pub struct Wanted {
    given_up: Arc<AtomicBool>,
}

impl Wanted {
    pub fn give_up(&self) {
        self.given_up.store(true, Ordering::Relaxed);
    }

    fn still(&self) -> Result<()> {
        if self.given_up.load(Ordering::Relaxed) {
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

    fn path_of(&self, shelf: &str, name: &[u8; BYTES_OF_A_NAME]) -> PathBuf {
        let mut file = String::with_capacity(BYTES_OF_A_NAME * 2);

        for byte in name {
            write!(file, "{byte:02x}").ok();
        }

        self.folder.join(shelf).join(file)
    }

    pub fn path_of_texture(&self, name: &[u8; BYTES_OF_A_NAME]) -> PathBuf {
        self.path_of("textures", name)
    }

    pub fn path_of_model(&self, name: &[u8; BYTES_OF_A_NAME]) -> PathBuf {
        self.path_of("models", name)
    }

    pub fn texture(&self, name: &[u8; BYTES_OF_A_NAME]) -> Result<Texture> {
        self.wanted.still()?;

        Texture::unpacked(&read_stored(
            &self.path_of_texture(name),
            Kind::Texture,
            texture::STEPS,
        )?)
    }

    pub fn bytes_of_a_texture(&self, name: &[u8; BYTES_OF_A_NAME]) -> u64 {
        files::bytes_of(&self.path_of_texture(name)).unwrap_or(0)
    }

    pub(crate) fn model_packed_at(&self, path: &Path) -> Result<Cooked<Model>> {
        self.wanted.still()?;

        Ok(Cooked {
            name: named(
                b"packed",
                MODELS_COOKED_AS,
                &[path.as_os_str().as_encoded_bytes()],
            ),
            made: Made::Before,
            tidied: None,
            it: Model::unpacked(&read_stored(path, Kind::Model, model::STEPS)?)?,
        })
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

        self.texture_from(&files::read(path).map_err(reading)?, role)
    }

    pub(crate) fn texture_from(&self, source: &[u8], role: Role) -> Result<Cooked<Texture>> {
        self.wanted.still()?;

        let name = named(b"texture", TEXTURES_COOKED_AS, &[&role.tag(), source]);

        if let Ok(it) = self.texture(&name) {
            return Ok(Cooked {
                name,
                made: Made::Before,
                tidied: None,
                it,
            });
        }

        let it = Texture::from_source(source, role)?;

        write_stored(
            &self.path_of_texture(&name),
            Kind::Texture,
            texture::STEPS,
            &it.packed(),
        )?;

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

        let name = name_of_a_model([MODELS_COOKED_AS, TEXTURES_COOKED_AS], source);
        let path = self.path_of_model(&name);
        let before =
            read_stored(&path, Kind::Model, model::STEPS).and_then(|bytes| Model::unpacked(&bytes));

        if let Ok(it) = before {
            let all_there = it
                .textures
                .iter()
                .all(|name| files::is_file(&self.path_of_texture(name)));

            if all_there {
                return Ok(Cooked {
                    name,
                    made: Made::Before,
                    tidied: None,
                    it,
                });
            }
        }

        let (it, tidied) = make()?;

        write_stored(&path, Kind::Model, model::STEPS, &it.packed())?;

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
