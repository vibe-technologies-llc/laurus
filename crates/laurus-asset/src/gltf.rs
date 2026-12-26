pub mod data;
pub mod document;
pub mod folded;
mod instanced;
mod laying;
mod made;
mod moving;
mod pointed;
mod seeping;
mod shape;
pub mod squeezed;
mod varied;

use std::path::{Path, PathBuf};

pub use self::made::{made, node_names};
use self::{
    data::{Data, Source, json_of},
    document::Document,
    moving::name_of_a_clip,
    pointed::Moved,
};
use crate::{
    brought::Sourced,
    error::{Error, Result},
    folder::{Folder, INLINE},
    library::Library,
    model::Model,
    tailored::Tailored,
    tidied::Tidied,
};

const READ_EXTENSIONS: [&str; 24] = [
    "EXT_mesh_gpu_instancing",
    "EXT_meshopt_compression",
    "EXT_texture_webp",
    "KHR_animation_pointer",
    "KHR_draco_mesh_compression",
    "KHR_lights_punctual",
    "KHR_materials_anisotropy",
    "KHR_materials_clearcoat",
    "KHR_materials_diffuse_transmission",
    "KHR_materials_emissive_strength",
    "KHR_materials_ior",
    "KHR_materials_pbrSpecularGlossiness",
    "KHR_materials_sheen",
    "KHR_materials_specular",
    "KHR_materials_transmission",
    "KHR_materials_unlit",
    "KHR_materials_variants",
    "KHR_materials_volume",
    "KHR_materials_volume_scatter",
    "KHR_mesh_quantization",
    "KHR_meshopt_compression",
    "KHR_texture_basisu",
    "KHR_texture_transform",
    "MSFT_texture_dds",
];

fn document_in(json: &[u8], path: &Path) -> Result<Document> {
    serde_json::from_slice(json).map_err(|source| Error::NotGltf {
        path: path.to_owned(),
        source: Box::new(source),
    })
}

fn links_in(document: &Document) -> impl Iterator<Item = &str> {
    let of_buffers = document
        .buffers
        .iter()
        .filter_map(|buffer| buffer.uri.as_deref());
    let of_images = document
        .images
        .iter()
        .filter_map(|image| image.uri.as_deref());

    of_buffers
        .chain(of_images)
        .filter(|link| !link.starts_with(INLINE))
}

pub fn links_of(path: &Path) -> Result<Vec<PathBuf>> {
    let folder = Folder::holding(path);
    let document = document_in(&json_of(path)?, path)?;

    links_in(&document)
        .map(|link| folder.inside(link))
        .collect()
}

pub fn clips_of(path: &Path) -> Result<Vec<String>> {
    let document = document_in(&json_of(path)?, path)?;

    Ok((0..)
        .zip(&document.animations)
        .map(|(number, animation)| name_of_a_clip(number, animation))
        .collect())
}

pub fn nodes_of(path: &Path) -> Result<Vec<String>> {
    let document = document_in(&json_of(path)?, path)?;

    node_names(&document)
}

pub struct GltfSourced {
    folder: Folder,
    json: Vec<u8>,
    inside: Option<Vec<u8>>,
    document: Document,
    stamps: Vec<Vec<u8>>,
}

impl GltfSourced {
    pub fn read(path: &Path) -> Result<Self> {
        Self::of(path, Source::read(path)?)
    }

    pub fn of(path: &Path, source: Source) -> Result<Self> {
        let folder = Folder::holding(path);
        let document = document_in(&source.json, path)?;

        let stamps = links_in(&document)
            .map(|link| folder.stamp_of(link))
            .collect();

        Ok(Self {
            folder,
            json: source.json,
            inside: source.inside,
            document,
            stamps,
        })
    }

    fn needs_only_what_is_read(&self) -> Result<()> {
        let unread = self
            .document
            .extensions_required
            .iter()
            .find(|name| !READ_EXTENSIONS.contains(&name.as_str()));

        match unread {
            Some(name) => Err(Error::NeedsExtension { name: name.clone() }),
            None => Ok(()),
        }
    }
}

impl Sourced for GltfSourced {
    fn parts(&self) -> Vec<&[u8]> {
        [&self.json[..], self.inside.as_deref().unwrap_or_default()]
            .into_iter()
            .chain(self.stamps.iter().map(|stamp| &stamp[..]))
            .collect()
    }

    fn made(self, path: &Path, says: &Tailored, library: &Library) -> Result<(Model, Tidied)> {
        self.needs_only_what_is_read()?;

        let Self {
            folder,
            inside,
            mut document,
            ..
        } = self;

        for material in &mut document.materials {
            material.is_lit_though_it_asks_not_to_be();
        }

        let inside = inside.filter(|inside| !inside.is_empty());
        let cooked = made(
            &Data::fetched(&document, &folder, inside)?,
            path,
            says,
            library,
        )?;

        tells_what_is_not_moved(&document, path)?;

        Ok(cooked)
    }
}

fn tells_what_is_not_moved(document: &Document, path: &Path) -> Result<()> {
    let Moved { passed_over, .. } = Moved::within(document)?;

    if !passed_over.is_empty() {
        tracing::warn!(
            model = %path.display(),
            pointers = ?passed_over,
            "clips of the model move what stays as it is"
        );
    }

    Ok(())
}
