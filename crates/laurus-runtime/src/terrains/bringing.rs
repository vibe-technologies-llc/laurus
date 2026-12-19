use std::sync::Arc;

use glam::Vec3;
use laurus_asset::{
    Covering, Ground, Heights, Lay, Library, MOST_LAID_OVER, Role, Texture, Tile, TileId,
};
use laurus_physics::Form;
use laurus_platform::Size;
use laurus_render::{
    ColoursIn, Covered, Finish, Ground as Dressed, Loader, Material, MaterialId, MeshId, Parcel,
    ParcelId, RoughnessIn, Shape, Texels, TextureId, Textured, World,
};
use laurus_scene::Ground as Cover;
use rayon::prelude::*;

use crate::{
    error::{Error, Result},
    roots::Roots,
    terrains::Asked,
    watch::Eye,
};

const BARE: [f32; 3] = [0.3, 0.28, 0.25];

pub struct Bringer {
    pub library: Library,
    pub roots: Roots,
    pub eye: Eye,
}

#[derive(Clone, Debug)]
pub struct Laid(Vec<Covered>);

pub struct Cutting {
    pub number: u64,
    pub ground: Arc<Ground>,
    pub laid: Laid,
    pub tiles: Vec<(TileId, Loader)>,
}

pub enum Need {
    Form {
        file: String,
    },
    Made {
        asked: Asked,
        heights: Option<Arc<Heights>>,
        loader: Box<Loader>,
    },
    Cut(Cutting),
}

pub struct Made {
    pub heights: Arc<Heights>,
    pub ground: Arc<Ground>,
    pub covers: Vec<(MaterialId, f32)>,
    pub parcel: Parcel,
}

pub enum Brought {
    Form {
        heights: Arc<Heights>,
        form: Form,
    },
    Made(Made),
    Cut {
        number: u64,
        tiles: Vec<(TileId, MeshId, Parcel)>,
    },
}

#[derive(Default)]
struct Pictures {
    colour: Option<Texture>,
    relief: Option<Texture>,
    rough: Option<Texture>,
}

impl Laid {
    pub fn of(
        world: &World,
        parcel: ParcelId,
        covers: &[(MaterialId, f32)],
    ) -> laurus_render::Result<Self> {
        covers
            .iter()
            .map(|(material, repeats_after)| {
                Ok(Covered {
                    look: world.look(parcel, *material)?,
                    repeats_after: *repeats_after,
                })
            })
            .collect::<laurus_render::Result<_>>()
            .map(Self)
    }
}

fn put_up(loader: &mut Loader, texture: &Texture) -> laurus_render::Result<TextureId> {
    loader.texture(&Texels {
        coding: texture.coding,
        size: Size {
            width: texture.width,
            height: texture.height,
        },
        levels: &texture.levels,
    })
}

fn material_of(
    loader: &mut Loader,
    cover: &Cover,
    pictures: &Pictures,
) -> laurus_render::Result<MaterialId> {
    let mut texture = |texture: &Option<Texture>| {
        texture
            .as_ref()
            .map(|texture| put_up(loader, texture))
            .transpose()
    };

    let [colour, relief, rough] = [
        texture(&pictures.colour)?,
        texture(&pictures.relief)?,
        texture(&pictures.rough)?,
    ];

    loader.material(&Material {
        colour: Textured {
            factor: Vec3::from(cover.tint).extend(1.0).to_array(),
            texture: colour,
        },
        finish: Finish::MetalAndRoughness {
            metalness: 0.0,
            roughness: cover.roughness,
            texture: rough.map(|rough| (rough, RoughnessIn::Red)),
        },
        relief: Textured {
            factor: cover.stands_out,
            texture: relief,
        },
        colours_in: ColoursIn::Bt709,
        ..Material::default()
    })
}

fn cut(
    ground: &Ground,
    laid: &Laid,
    id: TileId,
    mut loader: Loader,
) -> laurus_render::Result<Option<(TileId, MeshId, Parcel)>> {
    let Some(tile) = ground.cut(id) else {
        return Ok(None);
    };
    let Tile {
        grid,
        corners,
        indices,
        leans,
        shares: [first, second],
        texels_a_metre,
    } = &tile;

    let leans = put_up(&mut loader, leans)?;
    let shares = [put_up(&mut loader, first)?, put_up(&mut loader, second)?];

    let material = loader.ground(&Dressed {
        grid: *grid,
        leans,
        shares,
        texels_a_metre: *texels_a_metre,
        covers: &laid.0,
    })?;
    let mesh = loader.mesh(&Shape {
        grid: *grid,
        corners,
        indices,
        material,
        holds: &[],
    })?;

    Ok(Some((id, mesh, loader.parcel()?)))
}

impl Bringer {
    fn heights(&self, file: &str) -> Result<Heights> {
        self.eye.on(file);

        Heights::read(&self.roots.found(file)?).map_err(|source| Error::Asset { source })
    }

    fn picture(&self, file: &str, role: Role) -> Option<Texture> {
        if file.is_empty() {
            return None;
        }

        self.eye.on(file);

        let read = self.roots.found(file).and_then(|path| {
            self.library
                .picture(&path, role)
                .map_err(|source| Error::Asset { source })
        });

        match read {
            Ok(cooked) => Some(cooked.it),

            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    file,
                    "a picture of the ground is left out"
                );

                None
            }
        }
    }

    fn painted(&self, file: &str) -> Option<Arc<Heights>> {
        if file.is_empty() {
            return None;
        }

        match self.heights(file) {
            Ok(painted) => Some(Arc::new(painted)),

            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    file,
                    "where a ground is painted is left out"
                );

                None
            }
        }
    }

    fn covering(&self, cover: &Cover) -> Covering {
        Covering {
            flattest: cover.flattest,
            steepest: cover.steepest,
            lowest: cover.lowest,
            highest: cover.highest,
            painted: self.painted(&cover.painted),
        }
    }

    fn made(
        &self,
        asked: &Asked,
        heights: Option<Arc<Heights>>,
        mut loader: Loader,
    ) -> Result<Made> {
        let file = &asked.terrain.heights;

        let heights = match heights {
            Some(heights) => heights,
            None => Arc::new(self.heights(file)?),
        };
        let bare = [Cover {
            tint: BARE,
            ..Cover::default()
        }];
        let covers = if asked.covers.is_empty() {
            &bare[..]
        } else {
            &asked.covers[..]
        };

        if covers.len() > MOST_LAID_OVER + 1 {
            tracing::warn!(
                terrain = file,
                most = MOST_LAID_OVER + 1,
                "a terrain has more grounds than can lie on it; the uppermost are left out"
            );
        }

        let covers = &covers[..covers.len().min(MOST_LAID_OVER + 1)];
        let coverings: Vec<Covering> = covers[1..]
            .iter()
            .map(|cover| self.covering(cover))
            .collect();
        let lay = Lay {
            across: asked.terrain.across,
            rises: asked.terrain.rises,
        };

        let (ground, pictures) = rayon::join(
            || Ground::of(Arc::clone(&heights), lay, &coverings),
            || {
                covers
                    .par_iter()
                    .map(|cover| Pictures {
                        colour: self.picture(&cover.colour, Role::Colour),
                        relief: self.picture(&cover.relief, Role::Normal),
                        rough: self.picture(&cover.rough, Role::RoughnessAndMetalness),
                    })
                    .collect::<Vec<_>>()
            },
        );
        let sizes: Vec<u64> = pictures
            .iter()
            .flat_map(|pictures| [&pictures.colour, &pictures.relief, &pictures.rough])
            .flatten()
            .map(|texture| texture.levels.iter().map(|level| level.len() as u64).sum())
            .collect();

        loader.makes_do_with_the_room_there_is(&sizes, 0);

        let render = |source| Error::Render { source };
        let materials = covers
            .iter()
            .zip(&pictures)
            .map(|(cover, pictures)| {
                Ok((material_of(&mut loader, cover, pictures)?, cover.repeats))
            })
            .collect::<laurus_render::Result<_>>()
            .map_err(render)?;

        tracing::info!(
            terrain = file,
            wide = heights.wide(),
            deep = heights.deep(),
            "brought in a terrain"
        );

        Ok(Made {
            ground: Arc::new(ground),
            heights,
            covers: materials,
            parcel: loader.parcel().map_err(render)?,
        })
    }

    pub fn brings(&self, need: Need) -> Result<Brought> {
        match need {
            Need::Form { file } => {
                let heights = self.heights(&file)?;
                let [wide, deep] = [heights.wide(), heights.deep()].map(|side| side as usize);

                let form =
                    Form::ground(wide, deep, |x, z| f64::from(heights.at(x as u32, z as u32)))
                        .unwrap_or_default();

                Ok(Brought::Form {
                    heights: Arc::new(heights),
                    form,
                })
            }

            Need::Made {
                asked,
                heights,
                loader,
            } => self.made(&asked, heights, *loader).map(Brought::Made),

            Need::Cut(Cutting {
                number,
                ground,
                laid,
                tiles,
            }) => tiles
                .into_par_iter()
                .filter_map(|(tile, loader)| cut(&ground, &laid, tile, loader).transpose())
                .collect::<laurus_render::Result<_>>()
                .map(|tiles| Brought::Cut { number, tiles })
                .map_err(|source| Error::Render { source }),
        }
    }
}
