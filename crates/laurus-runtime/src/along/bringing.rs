use std::{collections::BTreeMap, sync::Arc};

use bevy_ecs::entity::Entity;
use glam::{DVec3, Mat3, Vec3};
use laurus_asset::{BYTES_OF_A_NAME, DrawnAlong, Library, PartAlong, Strip};
use laurus_core::{Besides, span};
use laurus_physics::{Cast, Form, Piece};
use laurus_render::{
    ColoursIn, Finish, Loader, Material, MaterialId, MeshId, Parcel, Shape, Textured,
};
use rayon::prelude::*;

use crate::{
    error::{Error, Result},
    models::{dressed::MadeFor, paged::put_down},
};

const GREY: f32 = 0.5;
const FIRST_PAGE: usize = 1;

pub type Name = [u8; BYTES_OF_A_NAME];

pub struct Wanted {
    pub drawn: Arc<DrawnAlong>,
    pub part: usize,
    pub made_for: MadeFor,
    pub loader: Loader,
}

pub enum Need {
    Parts(Vec<Wanted>),
    Form {
        drawn: Arc<DrawnAlong>,
        cast: Cast,
        known: BTreeMap<Name, Form>,
    },
}

pub struct Loaded {
    pub name: Name,
    pub made_for: MadeFor,
    pub meshes: Vec<MeshId>,
    pub parcel: Parcel,
}

pub enum Brought {
    Parts {
        entity: Entity,
        parts: Vec<Loaded>,
    },
    Form {
        entity: Entity,
        drawn: Arc<DrawnAlong>,
        cast: Cast,
        felt: BTreeMap<Name, Form>,
        form: Form,
    },
}

pub struct Bringer {
    pub library: Library,
}

pub(crate) fn plainly(
    loader: &mut Loader,
    made_for: &MadeFor,
) -> laurus_render::Result<MaterialId> {
    let mut material = [Material {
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
    }];

    made_for.as_if_worn(&mut material);

    loader.material(&material[0])
}

pub fn drafted(
    drawn: &DrawnAlong,
    part: &PartAlong,
    made_for: MadeFor,
    mut loader: Loader,
) -> laurus_render::Result<Loaded> {
    let strip = drawn.strip(part);
    let material = plainly(&mut loader, &made_for)?;

    let mesh = (!strip.indices.is_empty())
        .then(|| {
            loader.mesh(&Shape {
                grid: strip.grid,
                corners: strip.packed().as_flattened(),
                indices: &strip.indices,
                material,
                holds: &[],
                besides: Besides::NOTHING,
                morphs: &[],
            })
        })
        .transpose()?;

    Ok(Loaded {
        name: part.name,
        made_for,
        meshes: mesh.into_iter().collect(),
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

fn felt(
    drawn: &DrawnAlong,
    cast: Cast,
    known: &BTreeMap<Name, Form>,
) -> (BTreeMap<Name, Form>, Form) {
    let each: Vec<(Name, DVec3, Form)> = drawn
        .parts
        .par_iter()
        .map(|part| {
            let form = known
                .get(&part.name)
                .cloned()
                .unwrap_or_else(|| Form::cast(cast, &[piece_of(&drawn.strip(part))]));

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

impl Bringer {
    fn part(&self, wanted: Wanted) -> Result<Loaded> {
        let Wanted {
            drawn,
            part,
            made_for,
            mut loader,
        } = wanted;

        let part = &drawn.parts[part];

        let begun = self
            .library
            .part_along(&drawn, part, Some(&|_, _, _| FIRST_PAGE))
            .map_err(|source| Error::Asset { source })?
            .it;
        let rendering = |source| Error::Render { source };

        let material = plainly(&mut loader, &made_for).map_err(rendering)?;
        let mut meshes = Vec::new();

        for (mesh, pages) in begun.model.meshes.iter().zip(&begun.pages) {
            meshes
                .extend(put_down(&mut loader, mesh, material, pages.as_ref()).map_err(rendering)?);
        }

        Ok(Loaded {
            name: part.name,
            made_for,
            meshes,
            parcel: loader.parcel().map_err(rendering)?,
        })
    }

    pub fn brings(&self, entity: Entity, need: Need) -> Result<Brought> {
        match need {
            Need::Parts(wanted) => Ok(Brought::Parts {
                entity,
                parts: wanted
                    .into_par_iter()
                    .map_init(
                        || span("bring parts laid along a curve"),
                        |_, wanted| self.part(wanted),
                    )
                    .collect::<Result<_>>()?,
            }),

            Need::Form { drawn, cast, known } => {
                let _casts = span("cast what is laid along a curve");
                let (felt, form) = felt(&drawn, cast, &known);

                Ok(Brought::Form {
                    entity,
                    drawn,
                    cast,
                    felt,
                    form,
                })
            }
        }
    }
}
