use std::sync::Arc;

use glam::Vec3;
use laurus_asset::{Area, Covering, Ground, Grown, Heights, Library, Mesh, Model, PatchId, Sowing};
use laurus_core::span;
use laurus_physics::Stature;
use laurus_render::{BedId, Loader, MOST_DETAILS, MaterialId, MeshId, Parcel, Shape, Sprig};
use laurus_scene::{self as scene, Strewn};
use rayon::prelude::*;

use crate::{
    error::{Error, Result},
    finer::tails_of,
    models::{materials_of, reach_of},
    roots::Roots,
    terrains::Shaped,
    watch::Eye,
};

const SHARES: [f32; MOST_DETAILS - 1] = [0.4, 0.16, 0.06, 0.02, 0.006, 0.002, 0.0007];
const WORTH_HAVING: f32 = 0.7;
const FEWEST_TRIANGLES: f32 = 80.0;

pub struct Bringer {
    pub library: Library,
    pub roots: Roots,
    pub eye: Eye,
}

pub struct OfTriangles {
    pub meshes: Vec<MeshId>,
    pub triangles: usize,
}

pub struct Sapling {
    pub details: Vec<OfTriangles>,
    pub metres: f32,
    pub stature: Stature,
    pub parcel: Parcel,
}

pub struct Patch {
    pub id: PatchId,
    pub bed: Option<(BedId, Parcel)>,
}

pub struct Resowing {
    pub number: u64,
    pub before: (Arc<Ground>, Arc<Sowing>),
    pub ground: Arc<Ground>,
    pub sowing: Arc<Sowing>,
    pub near: Vec<PatchId>,
    pub loader: Loader,
}

pub struct Resown {
    pub number: u64,
    pub sowing: Arc<Sowing>,
    pub touched: Option<Area>,
    pub patches: Vec<Patch>,
}

pub enum Need {
    Model {
        file: String,
        loader: Box<Loader>,
    },
    Sowing {
        strewn: Box<Strewn>,
        shaped: Shaped,
    },
    Resown(Box<Resowing>),
    Patches {
        number: u64,
        ground: Arc<Ground>,
        sowing: Arc<Sowing>,
        patches: Vec<(PatchId, Loader)>,
    },
}

pub enum Brought {
    Model(Box<Sapling>),
    Sowing(Sowing),
    Patches { number: u64, patches: Vec<Patch> },
    Resown(Resown),
}

impl Resowing {
    fn resown(self) -> laurus_render::Result<Resown> {
        let Self {
            number,
            before: (ground_before, sowing_before),
            ground,
            sowing,
            near,
            loader,
        } = self;

        let touched = Area::of_both(
            ground.grows_otherwise_in(&ground_before),
            sowing
                .grows
                .lies_otherwise_in(&sowing_before.grows, ground.heights()),
        );
        let patches = near
            .into_par_iter()
            .filter(|patch| {
                touched.is_some_and(|touched| ground.grows_in(&sowing, *patch, touched))
            })
            .map_init(
                || span("sow patches"),
                |_, patch| sown(&ground, &sowing, patch, loader.another()),
            )
            .collect::<laurus_render::Result<_>>()?;

        Ok(Resown {
            number,
            sowing,
            touched,
            patches,
        })
    }
}

fn sprig_of(grown: &Grown) -> Sprig {
    let Grown {
        at,
        up,
        turn,
        size,
        goes_at,
    } = *grown;

    Sprig {
        at,
        up,
        turn,
        size,
        goes_at,
    }
}

pub fn sowing_of(strewn: &Strewn, painted: Option<Arc<Heights>>) -> Sowing {
    Sowing {
        a_square_metre: strewn.a_square_metre,
        sizes: [strewn.smallest, strewn.largest],
        leans: strewn.leans,
        sinks: strewn.sinks,
        gathers: strewn.gathers,
        number: strewn.number,
        grows: Covering {
            flattest: strewn.flattest,
            steepest: strewn.steepest,
            lowest: strewn.lowest,
            highest: strewn.highest,
            painted,
        },
    }
}

fn stature_of([least, most]: [Vec3; 2]) -> Stature {
    let across = most - least;

    Stature {
        tall: most.y.max(0.0),
        wide: f32::midpoint(across.x, across.z),
    }
}

fn meshes_into(
    loader: &mut Loader,
    meshes: &[Mesh],
    materials: &[MaterialId],
) -> laurus_render::Result<Vec<MeshId>> {
    meshes
        .iter()
        .map(|mesh| {
            loader.mesh(&Shape {
                grid: mesh.grid,
                corners: &mesh.corners,
                indices: &mesh.indices,
                material: materials[mesh.material as usize],
                holds: &[],
                besides: mesh.besides.as_slice(),
                morphs: &[],
            })
        })
        .collect()
}

fn lighter_and_lighter(whole: Vec<Mesh>) -> Vec<Vec<Mesh>> {
    let triangles =
        |meshes: &[Mesh]| -> f32 { meshes.iter().map(|mesh| mesh.triangles() as f32).sum() };
    let lighter: Vec<Vec<Mesh>> = SHARES
        .par_iter()
        .map(|share| {
            whole
                .par_iter()
                .map_init(
                    || span("lighten plants"),
                    |_, mesh| mesh.lighter(*share).unwrap_or_else(|| mesh.clone()),
                )
                .collect()
        })
        .collect();
    let mut details = vec![whole];

    for meshes in lighter {
        let is_worth_having = details
            .last()
            .is_some_and(|last| triangles(&meshes) < triangles(last) * WORTH_HAVING)
            && triangles(&meshes) >= FEWEST_TRIANGLES;

        if is_worth_having {
            details.push(meshes);
        }
    }

    details
}

fn sown(
    ground: &Ground,
    sowing: &Sowing,
    id: PatchId,
    mut loader: Loader,
) -> laurus_render::Result<Patch> {
    let sprigs: Vec<Sprig> = ground.grown_in(sowing, id).iter().map(sprig_of).collect();

    if sprigs.is_empty() {
        return Ok(Patch { id, bed: None });
    }

    let bed = loader.bed(&sprigs)?;

    Ok(Patch {
        id,
        bed: Some((bed, loader.parcel()?)),
    })
}

impl Bringer {
    fn read(&self, file: &str) -> Result<(Model, Library)> {
        self.eye.on(file);

        let found = self.roots.found(file)?;
        let links = laurus_asset::links_of(&found).unwrap_or_default();

        self.eye.on_what_it_links_to(file, links);

        let library = self
            .library
            .of_the_pack_around(&found)
            .unwrap_or_else(|| self.library.clone());

        let model = laurus_asset::imported(&found, &library)
            .map_err(|source| Error::Asset { source })?
            .it;

        Ok((model, library))
    }

    pub fn stature(&self, file: &str) -> Result<Stature> {
        let (model, _) = self.read(file)?;

        Ok(stature_of(reach_of(&model, &[]).unwrap_or_default()))
    }

    fn model(&self, file: &str, mut loader: Loader) -> Result<Sapling> {
        let (model, library) = self.read(file)?;
        let asked = scene::Model {
            file: file.to_owned(),
            ..scene::Model::default()
        };
        let render = |source| Error::Render { source };

        let textures = tails_of(&mut loader, &library, &model)?;
        let materials = materials_of(&model, &textures, &asked)
            .iter()
            .map(|material| loader.material(material))
            .collect::<laurus_render::Result<Vec<MaterialId>>>()
            .map_err(render)?;

        let details = lighter_and_lighter(model.as_one_thing())
            .iter()
            .map(|meshes| {
                Ok(OfTriangles {
                    meshes: meshes_into(&mut loader, meshes, &materials)?,
                    triangles: meshes.iter().map(Mesh::triangles).sum(),
                })
            })
            .collect::<laurus_render::Result<Vec<OfTriangles>>>()
            .map_err(render)?;

        tracing::info!(
            model = file,
            triangles = ?details
                .iter()
                .map(|detail| detail.triangles)
                .collect::<Vec<_>>(),
            "brought in what is strewn about"
        );

        let reach = reach_of(&model, &[]).unwrap_or_default();

        Ok(Sapling {
            details,
            metres: (reach[1] - reach[0]).max_element(),
            stature: stature_of(reach),
            parcel: loader.parcel().map_err(render)?,
        })
    }

    pub fn sowing(&self, strewn: &Strewn, shaped: &Shaped) -> Result<Sowing> {
        self.painted(&strewn.painted, shaped)
            .map(|painted| sowing_of(strewn, painted))
    }

    fn painted(&self, file: &str, shaped: &Shaped) -> Result<Option<Arc<Heights>>> {
        if file.is_empty() {
            return Ok(None);
        }

        if let Some(painted) = shaped.get(file) {
            return Ok(Some(Arc::clone(painted)));
        }

        self.eye.on(file);

        Heights::read(&self.roots.found(file)?)
            .map(|painted| Some(Arc::new(painted)))
            .map_err(|source| Error::Asset { source })
    }

    pub fn brings(&self, need: Need) -> Result<Brought> {
        match need {
            Need::Model { file, loader } => self
                .model(&file, *loader)
                .map(|sapling| Brought::Model(Box::new(sapling))),

            Need::Sowing { strewn, shaped } => self.sowing(&strewn, &shaped).map(Brought::Sowing),

            Need::Resown(resowing) => resowing
                .resown()
                .map(Brought::Resown)
                .map_err(|source| Error::Render { source }),

            Need::Patches {
                number,
                ground,
                sowing,
                patches,
            } => patches
                .into_par_iter()
                .map_init(
                    || span("sow patches"),
                    |_, (patch, loader)| sown(&ground, &sowing, patch, loader),
                )
                .collect::<laurus_render::Result<_>>()
                .map(|patches| Brought::Patches { number, patches })
                .map_err(|source| Error::Render { source }),
        }
    }
}
