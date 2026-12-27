pub mod beside;
pub mod drawn;
pub mod look;
pub mod polygon;
pub mod smoothed;
pub mod told;
pub mod welded;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::{
    error::Result,
    fbx::{self, FbxSourced},
    figure::{self, FIGURE, FigureSourced},
    files,
    folder::{length_and_time_of, what_is_asked_of, what_is_asked_of_a_model},
    gltf::{self, GltfSourced, data::Source},
    library::{Cooked, Library, shelf::MODELS},
    model::{
        BYTES_OF_A_NAME, Model,
        pages::{Begun, HowFar, Paged},
    },
    obj::{self, ObjSourced},
    plain::Plain,
    rig::Rig,
    tailored::Tailored,
    tidied::Tidied,
};

pub trait Sourced {
    fn parts(&self) -> Vec<&[u8]>;

    fn made(self, path: &Path, says: &Tailored, library: &Library) -> Result<(Model, Tidied)>;
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Fbx,
    Figure,
    Gltf,
    Obj,
}

impl Format {
    fn of(path: &Path) -> Self {
        let says = |extension: &str| {
            path.extension()
                .is_some_and(|said| said.eq_ignore_ascii_case(extension))
        };

        if says("obj") {
            Self::Obj
        } else if says("fbx") {
            Self::Fbx
        } else if says(FIGURE) {
            Self::Figure
        } else {
            Self::Gltf
        }
    }
}

pub fn stamp_of(model: &Path, linked: &Path) -> Vec<u8> {
    let within = linked
        .strip_prefix(model.parent().unwrap_or(Path::new("")))
        .unwrap_or(linked);
    let mut stamp = within.as_os_str().as_encoded_bytes().to_vec();

    stamp.extend(length_and_time_of(linked));
    stamp.extend(what_is_asked_of(linked));

    stamp
}

fn whole(cooked: Cooked<Begun>) -> Cooked<Model> {
    let Cooked {
        name,
        unheld,
        made,
        tidied,
        it,
    } = cooked;

    Cooked {
        name,
        unheld,
        made,
        tidied,
        it: it.model,
    }
}

fn name_of(sourced: &impl Sourced, says: &Tailored) -> [u8; BYTES_OF_A_NAME] {
    let mut parts = sourced.parts();
    let asked = what_is_asked_of_a_model(says);

    if !asked.is_empty() {
        parts.push(&asked);
    }

    Library::name_of_a_model_from(&parts)
}

fn cooked_from(
    sourced: impl Sourced,
    path: &Path,
    says: &Tailored,
    library: &Library,
    how_far: Option<HowFar<'_>>,
) -> Result<Cooked<Begun>> {
    let name = name_of(&sourced, says);
    let cooked = library.model_named(name, how_far, || {
        sourced
            .made(path, says, library)
            .map(|(mut model, tidied)| {
                model.measures_its_skulls();

                (model, tidied)
            })
    })?;

    if let Some(tidied) = &cooked.tidied {
        tidied.is_told_of(path);
    }

    Ok(cooked)
}

fn as_far_as(path: &Path, library: &Library, how_far: Option<HowFar<'_>>) -> Result<Cooked<Begun>> {
    if files::pack_around(path).is_some() {
        return library.model_packed_at(path, how_far);
    }

    let says = Tailored::of(path);

    match Format::of(path) {
        Format::Fbx => cooked_from(FbxSourced::read(path)?, path, &says, library, how_far),
        Format::Figure => cooked_from(FigureSourced::read(path)?, path, &says, library, how_far),
        Format::Gltf => cooked_from(GltfSourced::read(path)?, path, &says, library, how_far),
        Format::Obj => cooked_from(ObjSourced::read(path)?, path, &says, library, how_far),
    }
}

pub fn drafted_figure(path: &Path, text: &str, library: &Library) -> Result<Begun> {
    let sourced = FigureSourced::of(path, text.as_bytes().to_vec())?;
    let (mut model, _) = sourced.made(path, &Tailored::default(), library)?;

    model.measures_its_skulls();

    Ok(Begun::of_a_whole(model))
}

pub fn links_of(path: &Path) -> Result<Vec<PathBuf>> {
    if files::pack_around(path).is_some() {
        return Ok(Vec::new());
    }

    match Format::of(path) {
        Format::Fbx => fbx::links_of(path),
        Format::Figure => figure::links_of(path),
        Format::Gltf => gltf::links_of(path),
        Format::Obj => obj::links_of(path),
    }
}

pub fn nodes_of(path: &Path) -> Result<Vec<String>> {
    if files::pack_around(path).is_some() {
        return Ok(Vec::new());
    }

    match Format::of(path) {
        Format::Fbx => fbx::nodes_of(path),
        Format::Figure => Ok(Vec::new()),
        Format::Gltf => gltf::nodes_of(path),
        Format::Obj => obj::nodes_of(path),
    }
}

pub fn clips_of(path: &Path) -> Result<Option<Vec<String>>> {
    if files::pack_around(path).is_some() {
        return Ok(None);
    }

    match Format::of(path) {
        Format::Fbx => Ok(None),
        Format::Gltf => gltf::clips_of(path).map(Some),
        Format::Figure | Format::Obj => Ok(Some(Vec::new())),
    }
}

fn once_cooked(path: &Path, library: &Library) -> Result<Option<Paged>> {
    let cooked = if files::pack_around(path).is_some() {
        path.to_owned()
    } else {
        library.path_of_model(&name_of_a_model(path)?)
    };

    if !files::is_file(&cooked) {
        return Ok(None);
    }

    Ok(Some(MODELS.in_pages(&cooked)?))
}

pub fn rig_once_cooked(path: &Path, library: &Library) -> Result<Option<Arc<Rig>>> {
    Ok(once_cooked(path, library)?.map(|paged| Arc::clone(&paged.head.rig)))
}

pub fn slots_once_cooked(path: &Path, library: &Library) -> Result<Option<Vec<String>>> {
    Ok(once_cooked(path, library)?.map(|paged| {
        paged
            .head
            .slots_of_its_own()
            .map(|number| paged.head.slot(number))
            .collect()
    }))
}

pub fn name_of_a_model(path: &Path) -> Result<[u8; BYTES_OF_A_NAME]> {
    if files::pack_around(path).is_some() {
        return Ok(Library::name_of_a_packed_model(path));
    }

    let says = Tailored::of(path);

    match Format::of(path) {
        Format::Fbx => FbxSourced::read(path).map(|sourced| name_of(&sourced, &says)),
        Format::Figure => FigureSourced::read(path).map(|sourced| name_of(&sourced, &says)),
        Format::Gltf => GltfSourced::read(path).map(|sourced| name_of(&sourced, &says)),
        Format::Obj => ObjSourced::read(path).map(|sourced| name_of(&sourced, &says)),
    }
}

pub fn imported(path: &Path, library: &Library) -> Result<Cooked<Model>> {
    as_far_as(path, library, None).map(whole)
}

pub fn plain_cooked(plain: Plain, library: &Library) -> Result<Cooked<Model>> {
    let path = Path::new(plain.name());
    let sourced = GltfSourced::of(path, Source::of(plain.as_glb())?)?;

    cooked_from(sourced, path, &Tailored::default(), library, None).map(whole)
}

pub fn begun(path: &Path, library: &Library, how_far: HowFar<'_>) -> Result<Cooked<Begun>> {
    as_far_as(path, library, Some(how_far))
}
