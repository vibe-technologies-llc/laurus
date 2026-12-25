use std::{collections::BTreeMap, sync::Arc};

use glam::{DVec3, Mat3, Vec3};
use laurus_asset::{BYTES_OF_A_NAME, Draws, Library, PartAlong, Stock, Strip, files};
use laurus_core::span;
use laurus_physics::{Cast, Form, Piece};
use laurus_render::{
    ColoursIn, Finish, Loader, Material, MaterialId, MeshId, Parcel, Shape, Textured,
};
use rayon::prelude::*;

use crate::{
    along::stocks::{StockKey, brought},
    error::{Error, Result},
    models::{dressed::MadeFor, paged::put_down},
    roots::Roots,
    watch::Eye,
};

const GREY: f32 = 0.5;
const FIRST_PAGE: usize = 1;

pub type Name = [u8; BYTES_OF_A_NAME];

pub struct Wanted {
    pub drawn: Arc<dyn Draws>,
    pub part: usize,
    pub made_for: MadeFor,
    pub loader: Loader,
}

pub enum Need {
    Parts(Vec<Wanted>),
    Stock(StockKey),
    Form {
        drawn: Arc<dyn Draws>,
        cast: Cast,
        known: BTreeMap<Name, Form>,
    },
}

pub struct Loaded {
    pub name: Name,
    pub is_moulded: bool,
    pub materials: usize,
    pub made_for: MadeFor,
    pub meshes: Vec<MeshId>,
    pub parcel: Parcel,
}

pub enum Brought {
    Parts(Vec<Loaded>),
    Stock {
        key: StockKey,
        stock: Arc<Stock>,
    },
    Form {
        drawn: Arc<dyn Draws>,
        cast: Cast,
        felt: BTreeMap<Name, Form>,
        form: Form,
    },
}

pub struct Bringer {
    pub library: Library,
    pub shipped: Option<Library>,
    pub roots: Roots,
    pub eye: Eye,
}

fn grey() -> Material {
    Material {
        colour: Textured {
            factor: Vec3::splat(GREY).extend(1.0).to_array(),
            texture: None,
        },
        finish: Finish::MetalAndRoughness {
            metalness: 0.0,
            roughness: 1.0,
            texture: None,
        },
        colours_in: ColoursIn::Bt709,
        ..Material::default()
    }
}

pub(crate) fn plainly(
    loader: &mut Loader,
    made_for: &MadeFor,
) -> laurus_render::Result<MaterialId> {
    let mut material = [grey()];

    made_for.as_if_worn(&mut material);

    loader.material(&material[0])
}

fn plainly_each(
    loader: &mut Loader,
    made_for: &MadeFor,
    count: usize,
) -> laurus_render::Result<Vec<MaterialId>> {
    let mut materials = vec![grey(); count];

    made_for.as_if_worn(&mut materials);

    materials
        .iter()
        .map(|material| loader.material(material))
        .collect()
}

pub fn drafted(
    drawn: &dyn Draws,
    part: &PartAlong,
    made_for: MadeFor,
    mut loader: Loader,
) -> laurus_render::Result<Loaded> {
    let count = drawn.materials(part).len();
    let materials = plainly_each(&mut loader, &made_for, count)?;
    let mut meshes = Vec::new();

    for strip in drawn.strips(part) {
        if strip.indices.is_empty() {
            continue;
        }

        let material = materials
            .get(strip.material as usize)
            .or_else(|| materials.first())
            .copied();
        let Some(material) = material else {
            continue;
        };

        meshes.push(loader.mesh(&Shape {
            grid: strip.grid,
            corners: strip.packed().as_flattened(),
            indices: &strip.indices,
            material,
            holds: &[],
            besides: strip.besides.as_slice(),
            morphs: &[],
        })?);
    }

    Ok(Loaded {
        name: part.name,
        is_moulded: part.is_moulded,
        materials: count,
        made_for,
        meshes,
        parcel: loader.parcel()?,
    })
}

fn piece_of(strip: &Strip) -> Piece {
    Piece {
        points: strip.corners.iter().map(|corner| corner.position).collect(),
        triangles: strip.indices.as_chunks::<3>().0.to_vec(),
        placed: vec![(Mat3::IDENTITY, Vec3::ZERO)],
    }
}

fn pieces_of(drawn: &dyn Draws, part: &PartAlong) -> Vec<Piece> {
    let materials = drawn.materials(part);

    drawn
        .strips(part)
        .iter()
        .filter(|strip| {
            materials
                .get(strip.material as usize)
                .is_none_or(|material| material.transmission <= 0.0)
        })
        .map(piece_of)
        .collect()
}

fn felt(
    drawn: &dyn Draws,
    cast: Cast,
    known: &BTreeMap<Name, Form>,
) -> (BTreeMap<Name, Form>, Form) {
    let each: Vec<(Name, DVec3, Form)> = drawn
        .parts()
        .par_iter()
        .map(|part| {
            let form = known
                .get(&part.name)
                .cloned()
                .unwrap_or_else(|| Form::cast(cast, &pieces_of(drawn, part)));

            (part.name, part.middle, form)
        })
        .collect();

    let whole = Form::joined(each.iter().map(|(_, at, form)| (form.clone(), *at)));

    (
        each.into_iter()
            .map(|(name, _, form)| (name, form))
            .collect(),
        whole,
    )
}

impl Need {
    pub const fn parts(&self) -> usize {
        match self {
            Self::Parts(wanted) => wanted.len(),
            Self::Stock(_) | Self::Form { .. } => 1,
        }
    }
}

impl Bringer {
    fn part(&self, wanted: Wanted) -> Result<Loaded> {
        let Wanted {
            drawn,
            part,
            made_for,
            mut loader,
        } = wanted;

        let part = &drawn.parts()[part];

        let shipped = self
            .shipped
            .as_ref()
            .filter(|shipped| files::is_file(&shipped.path_of_a_part_along(part)));
        let begun = shipped
            .unwrap_or(&self.library)
            .part_along(&*drawn, part, Some(&|_, _, _| FIRST_PAGE))
            .map_err(|source| Error::Asset { source })?
            .it;
        let rendering = |source| Error::Render { source };

        let count = drawn.materials(part).len();
        let materials = plainly_each(&mut loader, &made_for, count).map_err(rendering)?;
        let mut meshes = Vec::new();

        for (mesh, pages) in begun.model.meshes.iter().zip(&begun.pages) {
            let material = materials
                .get(mesh.material as usize)
                .or_else(|| materials.first())
                .copied();
            let Some(material) = material else {
                continue;
            };

            meshes
                .extend(put_down(&mut loader, mesh, material, pages.as_ref()).map_err(rendering)?);
        }

        Ok(Loaded {
            name: part.name,
            is_moulded: part.is_moulded,
            materials: count,
            made_for,
            meshes,
            parcel: loader.parcel().map_err(rendering)?,
        })
    }

    pub fn stock(&self, key: StockKey) -> Result<Brought> {
        let library = self.shipped.as_ref().unwrap_or(&self.library);
        let stock = brought(&key, &self.roots, library, &self.eye)?;

        Ok(Brought::Stock { key, stock })
    }

    pub fn brings(&self, need: Need) -> Result<Brought> {
        match need {
            Need::Parts(wanted) => wanted
                .into_par_iter()
                .map_init(
                    || span("bring parts laid along a curve"),
                    |_, wanted| self.part(wanted),
                )
                .collect::<Result<_>>()
                .map(Brought::Parts),

            Need::Stock(key) => self.stock(key),

            Need::Form { drawn, cast, known } => {
                let _casts = span("cast what is laid along a curve");
                let (felt, form) = felt(&*drawn, cast, &known);

                Ok(Brought::Form {
                    drawn,
                    cast,
                    felt,
                    form,
                })
            }
        }
    }
}
