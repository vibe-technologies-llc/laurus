#[cfg(test)]
pub mod binary;
mod clips;
mod material;
mod morphs;
mod shape;
mod walked;

use std::path::{Path, PathBuf};

use fbx_rs::{Limits, LoadOptions, Scene, UnsupportedKind, load_with_limits, syntax};
use glam::{DAffine3, DQuat, DVec3};
use laurus_core::span;

use self::{clips::Clips, material::Materials, shape::Shapes, walked::Walked};
use crate::{
    brought::{
        Sourced,
        beside::{Beside, Found},
        stamp_of,
        told::Told,
    },
    error::{Error, Result},
    gltf::document::Node,
    library::Library,
    model::Model,
    stored::read_whole,
    tailored::Tailored,
    tidied::Tidied,
};

const READ_AS: u32 = 1;
const MOST_BYTES: u64 = 2 << 30;
const ANY_FILE_MAY_UNFOLD_INTO: usize = 64 << 20;
const MOST_OUT_OF_A_BYTE_WE_UNFOLD: usize = 128;
const MOST_UNFOLDED: usize = 4 << 30;
const TIMES_UNFOLDED_IT_IS_HELD: usize = 4;
const STANDS_AS_ITS_PARENT_WITHIN: f64 = 1e-9;

pub struct FbxSourced {
    read_as: [u8; 4],
    bytes: Vec<u8>,
    beside: Beside,
    walked: Walked,
    stamps: Vec<Vec<u8>>,
}

fn limits_for(bytes: &[u8]) -> Limits {
    let unfolded = bytes
        .len()
        .saturating_mul(MOST_OUT_OF_A_BYTE_WE_UNFOLD)
        .clamp(ANY_FILE_MAY_UNFOLD_INTO, MOST_UNFOLDED);

    Limits {
        max_input_bytes: MOST_BYTES as usize,
        max_string_length: bytes.len(),
        max_decompressed_bytes: unfolded,
        max_allocation: unfolded.saturating_mul(TIMES_UNFOLDED_IT_IS_HELD),
        ..Limits::default()
    }
}

fn walked_over(bytes: &[u8]) -> Result<Walked> {
    let limits = limits_for(bytes);

    Walked::over(
        bytes,
        &syntax::Limits {
            max_string_length: limits.max_string_length,
            max_decompressed_bytes: limits.max_decompressed_bytes,
            max_allocation: limits.max_allocation,
            ..syntax::Limits::default()
        },
    )
}

fn pictures_beside(walked: &Walked, beside: &Beside) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = walked
        .pictures
        .iter()
        .filter_map(|written| match beside.picture(written) {
            Found::At(path) => Some(path),
            Found::OfAKindNotRead | Found::Nowhere => None,
        })
        .collect();

    found.sort();
    found.dedup();

    found
}

pub fn links_of(path: &Path) -> Result<Vec<PathBuf>> {
    let walked = walked_over(&read_whole(path, MOST_BYTES)?)?;

    Ok(pictures_beside(&walked, &Beside::of(path)))
}

pub fn nodes_of(path: &Path) -> Result<Vec<String>> {
    let bytes = read_whole(path, MOST_BYTES)?;
    let walked = walked_over(&bytes)?;
    let scene = load_with_limits(&bytes, &LoadOptions::default(), &limits_for(&bytes))
        .map_err(|source| Error::BrokenFbx { source })?;

    let hierarchy = Hierarchy::of(&scene, &walked);

    Ok(scene.nodes()[hierarchy.first..]
        .iter()
        .map(|node| node.name())
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect())
}

const fn named(kind: &UnsupportedKind) -> Option<&'static str> {
    match kind {
        UnsupportedKind::CurveOrSurfaceGeometry => Some("curves and smooth surfaces"),
        UnsupportedKind::Cache => Some("shapes kept frame by frame"),
        UnsupportedKind::Constraint => Some("constraints"),
        UnsupportedKind::Audio => Some("sounds"),
        _ => None,
    }
}

fn affine_of(matrix: &fbx_rs::Matrix) -> DAffine3 {
    DAffine3::from_cols_array(&matrix.0)
}

struct Hierarchy {
    first: usize,
    is_hidden: Vec<bool>,
}

impl Hierarchy {
    fn of(scene: &Scene, walked: &Walked) -> Self {
        let root = scene.root();
        let is_plain = affine_of(root.node_to_parent())
            .abs_diff_eq(DAffine3::IDENTITY, STANDS_AS_ITS_PARENT_WITHIN);
        let nodes = scene.nodes();
        let is_of_levels = |node: usize| {
            nodes[node]
                .source_id()
                .is_some_and(|id| walked.groups_of_levels.contains(&id))
        };
        let mut is_a_lower_level = vec![false; nodes.len()];

        for (number, node) in nodes.iter().enumerate() {
            let Some(under) = node.parent() else {
                continue;
            };

            is_a_lower_level[number] = is_a_lower_level[under]
                || is_of_levels(under) && nodes[under].children().first() != Some(&number);
        }

        let is_hidden = nodes
            .iter()
            .zip(is_a_lower_level)
            .map(|(node, is_a_lower_level)| is_a_lower_level || !node.visible())
            .collect();

        Self {
            first: usize::from(is_plain),
            is_hidden,
        }
    }

    const fn number(&self, node: usize) -> usize {
        node - self.first
    }

    fn told(&self, scene: &Scene, told: &mut Told) {
        for node in &scene.nodes()[self.first..] {
            let transform = node.local_transform();
            let turn = DQuat::from_array(transform.rotation).normalize();
            let children = node.children().iter().map(|child| self.number(*child));

            told.document.nodes.push(Node {
                name: (!node.name().is_empty()).then(|| node.name().to_owned()),
                children: children.collect(),
                translation: Some(DVec3::from(transform.translation).as_vec3().into()),
                rotation: Some(turn.as_quat().into()),
                scale: Some(DVec3::from(transform.scale).as_vec3().into()),
                ..Node::default()
            });
        }
    }
}

impl FbxSourced {
    pub fn read(path: &Path) -> Result<Self> {
        let bytes = read_whole(path, MOST_BYTES)?;
        let beside = Beside::of(path);
        let walked = walked_over(&bytes)?;

        let stamps = pictures_beside(&walked, &beside)
            .iter()
            .map(|picture| stamp_of(path, picture))
            .collect();

        Ok(Self {
            read_as: READ_AS.to_le_bytes(),
            bytes,
            beside,
            walked,
            stamps,
        })
    }

    fn told(self, path: &Path) -> Result<Told> {
        let model = path.display().to_string();
        let scene = {
            let _reads = span("read an FBX");

            load_with_limits(
                &self.bytes,
                &LoadOptions::default(),
                &limits_for(&self.bytes),
            )
            .map_err(|source| Error::BrokenFbx { source })?
        };

        drop(self.bytes);

        let mut left_out: Vec<&str> = scene
            .unsupported()
            .iter()
            .filter_map(|unsupported| named(&unsupported.kind))
            .collect();

        left_out.sort_unstable();
        left_out.dedup();

        if !left_out.is_empty() {
            tracing::warn!(model, ?left_out, "a model holds what is not brought in");
        }

        let mut told = Told::default();
        let hierarchy = Hierarchy::of(&scene, &self.walked);

        hierarchy.told(&scene, &mut told);

        let morphed = Shapes {
            scene: &scene,
            hierarchy: &hierarchy,
            walked: &self.walked,
            materials: Materials::of(&scene, &self.beside, &self.walked, &model),
            told: &mut told,
            model: &model,
        }
        .told()?;

        if told.document.meshes.is_empty() && scene.animation_stacks().is_empty() {
            return Err(Error::HoldsNoFace {
                path: path.to_owned(),
            });
        }

        Clips {
            scene: &scene,
            hierarchy: &hierarchy,
            morphed: &morphed,
            model: &model,
        }
        .told(&mut told)?;

        Ok(told)
    }
}

impl Sourced for FbxSourced {
    fn parts(&self) -> Vec<&[u8]> {
        [&self.read_as[..], &self.bytes[..]]
            .into_iter()
            .chain(self.stamps.iter().map(|stamp| &stamp[..]))
            .collect()
    }

    fn made(self, path: &Path, says: &Tailored, library: &Library) -> Result<(Model, Tidied)> {
        self.told(path)?.made(path, says, library)
    }
}
