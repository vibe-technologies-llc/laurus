use std::{
    borrow::Cow,
    sync::{Arc, OnceLock},
};

use glam::Vec3;
use laurus_asset::{Mesh, Model, Pages};
use laurus_core::Hierarchy;
use laurus_render::{Loader, MaterialId, MeshId, Part, Shape, Shaped, StoredShape, StreamedShape};

use super::heard::{at_least_across, pages_to_be_heard};

pub type EachMeshsPages = [Option<Arc<Pages>>];

#[derive(Clone, Copy, Debug)]
pub enum Reads<'a> {
    AllOfIt,
    WhatMoves,
    WhatIsSeen {
        variant: &'a str,
        across: &'a OnceLock<f32>,
    },
}

struct InPages(Arc<Pages>);

fn parts_of(mesh: &Mesh) -> Vec<Part> {
    mesh.clumps
        .iter()
        .map(|clump| Part {
            corners: clump.corners,
            indices: clump.indices,
        })
        .collect()
}

impl InPages {
    fn read_whole(&self, stages: u32) -> Option<Shaped> {
        match self.0.begun_with(stages as usize) {
            Ok(mesh) => Some(Shaped {
                stages,
                grid: mesh.grid,
                parts: parts_of(&mesh),
                corners: mesh.corners,
                indices: mesh.indices,
                besides: mesh.besides,
                hierarchy: mesh.hierarchy,
            }),

            Err(error) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    stages,
                    "pages of a mesh could not be read; it is shown by those before them"
                );

                None
            }
        }
    }
}

impl StoredShape for InPages {
    fn begun_with(&self, stages: u32) -> Option<Shaped> {
        (1..=stages)
            .rev()
            .find_map(|stages| self.read_whole(stages))
    }
}

fn is_worn_as(head: &Model, variant: &str, number: usize) -> Option<usize> {
    let Some(alternate) = number.checked_sub(head.meshes.len()) else {
        return Some(number);
    };

    head.variants
        .iter()
        .find(|one| one.name == variant)?
        .worn
        .iter()
        .find(|worn| {
            worn.instead
                .is_some_and(|instead| instead as usize == alternate)
        })
        .map(|worn| worn.mesh as usize)
}

impl Reads<'_> {
    pub fn pages(self, head: &Model, number: usize, pages: &Pages) -> usize {
        match self {
            Self::AllOfIt => pages.count(),
            Self::WhatMoves => 1,

            Self::WhatIsSeen { variant, across } => {
                is_worn_as(head, variant, number).map_or(1, |mesh| {
                    let across = *across.get_or_init(|| at_least_across(head));

                    pages_to_be_heard((head, across), mesh, pages)
                })
            }
        }
    }
}

pub fn glows(model: &Model) -> Vec<bool> {
    model
        .materials_at_their_farthest()
        .iter()
        .map(|material| material.glow.factor.iter().any(|part| *part > 0.0))
        .collect()
}

pub fn own_reach(pages: &EachMeshsPages, mesh: usize) -> Option<[Vec3; 2]> {
    pages
        .get(mesh)?
        .as_ref()
        .map(|pages| pages.reach().map(Vec3::from))
}

pub fn put_down(
    loader: &mut Loader,
    mesh: &Mesh,
    material: MaterialId,
    pages: Option<&Arc<Pages>>,
) -> laurus_render::Result<Vec<MeshId>> {
    let first = if pages.is_some() && mesh.count_of_pages() > 1 {
        Cow::Owned(mesh.begun_with(1))
    } else {
        Cow::Borrowed(mesh)
    };

    let shape = Shape {
        grid: first.grid,
        corners: &first.corners,
        indices: &first.indices,
        material,
        holds: &first.holds,
        besides: first.besides.as_slice(),
        morphs: &first.morphs,
    };
    let parts = parts_of(&first);
    let hierarchy: &Hierarchy = &first.hierarchy;

    match pages {
        None => loader.meshes(&shape, &parts, hierarchy),

        Some(pages) => loader.streamed_meshes(&StreamedShape {
            begun: shape,
            parts: &parts,
            hierarchy,
            parts_of_the_whole: pages.clumps(),
            stages: pages.stages(),
            from: Arc::new(InPages(Arc::clone(pages))),
        }),
    }
}
