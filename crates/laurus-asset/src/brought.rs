use std::path::{Path, PathBuf};

use crate::{
    error::Result,
    files,
    gltf::{self, GltfSourced, data::Source},
    library::{Cooked, Library},
    model::{
        BYTES_OF_A_NAME, Model,
        pages::{Begun, HowFar},
    },
    plain::Plain,
    tidied::Tidied,
};

pub trait Sourced {
    fn parts(&self) -> Vec<&[u8]>;

    fn made(self, path: &Path, library: &Library) -> Result<(Model, Tidied)>;
}

fn whole(cooked: Cooked<Begun>) -> Cooked<Model> {
    let Cooked {
        name,
        made,
        tidied,
        it,
    } = cooked;

    Cooked {
        name,
        made,
        tidied,
        it: it.model,
    }
}

fn name_of(sourced: &impl Sourced) -> [u8; BYTES_OF_A_NAME] {
    Library::name_of_a_model_from(&sourced.parts())
}

fn cooked_from(
    sourced: impl Sourced,
    path: &Path,
    library: &Library,
    how_far: Option<HowFar<'_>>,
) -> Result<Cooked<Begun>> {
    let name = name_of(&sourced);
    let cooked = library.model_named(name, how_far, || sourced.made(path, library))?;

    if let Some(tidied) = &cooked.tidied {
        tidied.is_told_of(path);
    }

    Ok(cooked)
}

fn as_far_as(path: &Path, library: &Library, how_far: Option<HowFar<'_>>) -> Result<Cooked<Begun>> {
    if files::pack_around(path).is_some() {
        return library.model_packed_at(path, how_far);
    }

    cooked_from(GltfSourced::read(path)?, path, library, how_far)
}

pub fn links_of(path: &Path) -> Result<Vec<PathBuf>> {
    gltf::links_of(path)
}

pub fn name_of_a_model(path: &Path) -> Result<[u8; BYTES_OF_A_NAME]> {
    if files::pack_around(path).is_some() {
        return Ok(Library::name_of_a_packed_model(path));
    }

    GltfSourced::read(path).map(|sourced| name_of(&sourced))
}

pub fn imported(path: &Path, library: &Library) -> Result<Cooked<Model>> {
    as_far_as(path, library, None).map(whole)
}

pub fn plain_cooked(plain: Plain, library: &Library) -> Result<Cooked<Model>> {
    let path = Path::new(plain.name());
    let sourced = GltfSourced::of(path, Source::of(plain.as_glb())?)?;

    cooked_from(sourced, path, library, None).map(whole)
}

pub fn begun(path: &Path, library: &Library, how_far: HowFar<'_>) -> Result<Cooked<Begun>> {
    as_far_as(path, library, Some(how_far))
}
