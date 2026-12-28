use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use laurus_asset::{
    Cooked, Covering, Ground, Heights, Lay, Library, MOST_LAID_OVER, Pierced, Role, Texture, Tile,
    TileId, Touched,
};
use laurus_core::{Besides, span};
use laurus_physics::{Form, Gaps};
use laurus_platform::Size;
use laurus_render::{
    ColoursIn, Covered, Finish, Ground as Dressed, Loader, Material, MaterialId, MeshId, Parcel,
    ParcelId, RoughnessIn, Shape, Texels, TextureId, Textured, World,
};
use laurus_scene::Ground as Cover;
use rayon::prelude::*;

use crate::{
    error::{Error, Result},
    finer::{self, Shelf, Tail},
    materials::roughness_as_held_in,
    pictured::Pictured,
    roots::Roots,
    sprites::tinted,
    terrains::{
        Asked,
        detail::{Cut, SeenFrom},
        lying::Lies,
    },
    watch::Eye,
};

pub const TILES_CUT_AT_ONCE: usize = 16;
pub const BARE: [f32; 3] = [0.3, 0.28, 0.25];

pub struct Bringer {
    pub library: Library,
    pub roots: Roots,
    pub eye: Eye,
}

#[derive(Clone, Debug, Default)]
pub struct Laid(Vec<Covered>);

pub struct Cutting {
    pub number: u64,
    pub ground: Arc<Ground>,
    pub laid: Laid,
    pub tiles: Vec<(TileId, Loader)>,
}

pub type Shaped = BTreeMap<String, Arc<Heights>>;

pub struct Regrounding {
    pub before: Arc<Ground>,
    pub raw: Arc<Heights>,
    pub own: Option<Arc<Heights>>,
    pub holes: Option<Arc<Heights>>,
    pub lies: Lies,
    pub coverings: Vec<Covering>,
}

pub struct Grounded {
    pub raw: Arc<Heights>,
    pub own: Arc<Heights>,
    pub holes: Option<Arc<Heights>>,
    pub ground: Arc<Ground>,
}

pub struct Reshaping {
    pub number: u64,
    pub changes: Regrounding,
    pub laid: Laid,
    pub seen: Vec<SeenFrom>,
    pub held: BTreeSet<TileId>,
    pub drawn: Vec<TileId>,
    pub loader: Loader,
}

pub enum Need {
    Form {
        file: String,
        heights: Option<Arc<Heights>>,
    },
    Laid {
        ground: Arc<Ground>,
    },
    Made {
        asked: Box<Asked>,
        heights: Option<Arc<Heights>>,
        shaped: Shaped,
        loader: Box<Loader>,
    },
    Cut(Cutting),
    Reshaped(Box<Reshaping>),
}

pub struct Made {
    pub grounded: Grounded,
    pub refused: Option<String>,
    pub covers: Vec<(MaterialId, f32)>,
    pub materials: Vec<Material>,
    pub parcel: Parcel,
}

pub type Tiles = Vec<(TileId, MeshId, Parcel)>;

pub struct Reshaped {
    pub number: u64,
    pub grounded: Grounded,
    pub stale: BTreeSet<TileId>,
    pub tiles: Tiles,
}

pub enum Brought {
    Form { heights: Arc<Heights>, form: Form },
    Laid(Form),
    Made(Box<Made>),
    Cut { number: u64, tiles: Tiles },
    Reshaped(Reshaped),
}

#[derive(Default)]
struct Pictures {
    colour: Option<Tail>,
    relief: Option<Tail>,
    rough: Option<Tail>,
}

pub fn covering_of(cover: &Cover, painted: Option<Arc<Heights>>) -> Covering {
    Covering {
        flattest: cover.flattest,
        steepest: cover.steepest,
        lowest: cover.lowest,
        highest: cover.highest,
        painted,
    }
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

pub(crate) fn dressed_cover(
    cover: &Cover,
    [colour, relief, rough]: [Option<TextureId>; 3],
    colours_in: ColoursIn,
    roughness_in: RoughnessIn,
) -> Material {
    Material {
        colour: Textured {
            factor: tinted(cover.tint, colours_in),
            texture: colour,
        },
        finish: Finish::MetalAndRoughness {
            metalness: 0.0,
            roughness: cover.roughness,
            texture: rough.map(|rough| (rough, roughness_in)),
        },
        relief: Textured {
            factor: cover.stands_out,
            texture: relief,
        },
        colours_in,
        ..Material::default()
    }
}

fn material_of(
    loader: &mut Loader,
    cover: &Cover,
    pictures: &Pictures,
) -> laurus_render::Result<(MaterialId, Material)> {
    let colours_in = pictures
        .colour
        .as_ref()
        .map_or(ColoursIn::Bt709, Tail::colours);
    let roughness_in = pictures.rough.as_ref().map_or(RoughnessIn::Green, |rough| {
        roughness_as_held_in(rough.coding())
    });
    let mut texture =
        |tail: &Option<Tail>| finer::put_up(loader, tail).map(|ids| ids.first().copied());

    let textures = [
        texture(&pictures.colour)?,
        texture(&pictures.relief)?,
        texture(&pictures.rough)?,
    ];
    let material = dressed_cover(cover, textures, colours_in, roughness_in);
    let id = loader.material(&material)?;

    Ok((id, material))
}

fn cut(
    ground: &Ground,
    laid: &Laid,
    id: TileId,
    mut loader: Loader,
) -> laurus_render::Result<Option<((TileId, MeshId), Loader)>> {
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
        aside: ground.lay().aside.to_array(),
        covers: &laid.0,
    })?;
    let mesh = loader.mesh(&Shape {
        grid: *grid,
        corners,
        indices,
        material,
        holds: &[],
        besides: Besides::NOTHING,
        morphs: &[],
    })?;

    Ok(Some(((id, mesh), loader)))
}

fn all_cut(
    ground: &Ground,
    laid: &Laid,
    tiles: Vec<(TileId, Loader)>,
) -> laurus_render::Result<Tiles> {
    let (cut, loaders): (Vec<_>, Vec<_>) = tiles
        .into_par_iter()
        .map_init(
            || span("cut tiles"),
            |_, (tile, loader)| cut(ground, laid, tile, loader).transpose(),
        )
        .flatten_iter()
        .collect::<laurus_render::Result<Vec<_>>>()?
        .into_iter()
        .unzip();

    Ok(cut
        .into_iter()
        .zip(Loader::parcels(loaders)?)
        .map(|((tile, mesh), parcel)| (tile, mesh, parcel))
        .collect())
}

pub fn pictures_of(cover: &Cover) -> [Pictured<&str>; 3] {
    [
        Pictured::alone(&cover.colour, Role::Colour),
        Pictured::alone(&cover.relief, Role::Normal),
        Pictured::alone(&cover.rough, Role::RoughnessAndMetalness).over(
            &cover.relief,
            cover.stands_out,
            cover.roughness,
        ),
    ]
}

impl Regrounding {
    pub fn grounded(self) -> (Grounded, Touched) {
        let Self {
            before,
            raw,
            own,
            holes,
            lies,
            mut coverings,
        } = self;

        let own = own.unwrap_or_else(|| {
            for (covering, sheet) in coverings
                .iter_mut()
                .rev()
                .zip(lies.sheets(&raw, &before.lay()).into_iter().rev())
            {
                covering.painted = Some(sheet);
            }

            lies.own(&raw, &before.lay())
        });
        let (ground, touched) = before.changed_to(lies.together(&own), &coverings, lies.beside());
        let (ground, pierced) = ground
            .crossed_by(Arc::clone(&lies.roads))
            .pierced_by(lies.holes_together(&raw, holes.as_ref()));

        let grounded = Grounded {
            raw,
            own,
            holes,
            ground: Arc::new(ground),
        };

        (grounded, touched.along_with(pierced))
    }
}

impl Reshaping {
    fn reshaped(self) -> laurus_render::Result<Reshaped> {
        let Self {
            number,
            changes,
            laid,
            seen,
            held,
            drawn,
            loader,
        } = self;

        let before = Arc::clone(&changes.before);
        let (grounded, touched) = changes.grounded();
        let ground = &grounded.ground;

        let stale: BTreeSet<TileId> = held
            .iter()
            .filter(|tile| !ground.is_cut_as_before(&before, &touched, **tile))
            .copied()
            .collect();

        let mut anew: BTreeSet<TileId> = drawn
            .into_iter()
            .chain([ground.whole()])
            .filter(|tile| stale.contains(tile))
            .collect();

        let held_after = held
            .iter()
            .filter(|tile| !stale.contains(tile))
            .chain(&anew)
            .copied()
            .collect();
        let wanted = Cut::through(ground, &seen, &held_after).wanted;

        anew.extend(wanted.into_iter().take(TILES_CUT_AT_ONCE));

        let tiles = anew
            .into_iter()
            .map(|tile| (tile, loader.another()))
            .collect();

        Ok(Reshaped {
            number,
            tiles: all_cut(ground, &laid, tiles)?,
            grounded,
            stale,
        })
    }
}

fn felt(heights: &Heights, gaps: &Gaps) -> Form {
    let [wide, deep] = [heights.wide(), heights.deep()].map(|side| side as usize);
    let height = |x: usize, z: usize| f64::from(heights.at(x as u32, z as u32));

    Form::ground_left_by(wide, deep, height, gaps).unwrap_or_default()
}

fn gaps_of(pierced: Pierced) -> Gaps {
    Gaps {
        cells: pierced.cells_left_out,
        corners: pierced.corners,
        triangles: pierced.triangles,
    }
}

fn covers_that_lie_on(asked: &Asked) -> &[Cover] {
    &asked.covers[..asked.covers.len().min(MOST_LAID_OVER + 1)]
}

impl Bringer {
    fn heights(&self, file: &str) -> Result<Heights> {
        self.eye.on(file);

        Heights::read(&self.roots.found(file)?).map_err(|source| Error::Asset { source })
    }

    fn picture(&self, picture: &Pictured<&str>) -> Option<Tail> {
        let file = picture.file;

        if file.is_empty() {
            return None;
        }

        self.eye.on(file);

        let found = picture.found(|file| self.roots.found(file));
        let read = found.and_then(|found| {
            found
                .cooked(&self.library, Tail::SINCE)
                .map_err(|source| Error::Asset { source })
        });

        match read {
            Ok(Cooked { name, it, .. }) => Some(Tail::of(&self.library, Shelf::Pictures, name, it)),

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

    fn painted(&self, file: &str, shaped: &Shaped) -> Option<Arc<Heights>> {
        if file.is_empty() {
            return None;
        }

        if let Some(painted) = shaped.get(file) {
            return Some(Arc::clone(painted));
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

    fn holes(&self, file: &str, shaped: &Shaped, over: &Heights) -> Result<Option<Arc<Heights>>> {
        if file.is_empty() {
            return Ok(None);
        }

        let holes = match shaped.get(file) {
            Some(holes) => Arc::clone(holes),
            None => Arc::new(self.heights(file)?),
        };

        holes
            .fits_as_holes_in(over)
            .map(|()| Some(holes))
            .map_err(|source| Error::Asset { source })
    }

    pub fn grounded(
        &self,
        asked: &Asked,
        heights: Option<Arc<Heights>>,
        shaped: &Shaped,
    ) -> Result<(Grounded, Option<String>)> {
        let file = &asked.terrain.heights;

        let raw = match heights {
            Some(heights) => heights,
            None => Arc::new(self.heights(file)?),
        };
        let file_of_holes = &asked.terrain.holes;

        let (holes, refused) = match self.holes(file_of_holes, shaped, &raw) {
            Ok(holes) => (holes, None),

            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    file = file_of_holes,
                    "the holes of a terrain are left out"
                );

                (None, Some(file_of_holes.clone()))
            }
        };
        let lies = &asked.lies;
        let lay = Lay {
            across: asked.terrain.across,
            rises: asked.terrain.rises,
            aside: lies.aside,
        };

        let sheets = lies.sheets(&raw, &lay);
        let not_along_a_road = asked.covers.len() - sheets.len();

        let coverings: Vec<Covering> = covers_that_lie_on(asked)
            .iter()
            .enumerate()
            .skip(1)
            .map(|(index, cover)| {
                let painted = index
                    .checked_sub(not_along_a_road)
                    .and_then(|road| sheets.get(road).cloned())
                    .or_else(|| self.painted(&cover.painted, shaped));

                covering_of(cover, painted)
            })
            .collect();

        let own = lies.own(&raw, &lay);
        let (ground, _) = Ground::among(lies.together(&own), lay, &coverings, lies.beside())
            .crossed_by(Arc::clone(&lies.roads))
            .pierced_by(lies.holes_together(&raw, holes.as_ref()));

        tracing::info!(
            terrain = file,
            wide = raw.wide(),
            deep = raw.deep(),
            "brought in a terrain"
        );

        Ok((
            Grounded {
                raw,
                own,
                holes,
                ground: Arc::new(ground),
            },
            refused,
        ))
    }

    fn pictures(&self, covers: &[Cover]) -> Vec<Pictures> {
        covers
            .par_iter()
            .map_init(
                || span("read covers"),
                |_, cover| {
                    let [colour, relief, rough] =
                        pictures_of(cover).map(|picture| self.picture(&picture));

                    Pictures {
                        colour,
                        relief,
                        rough,
                    }
                },
            )
            .collect()
    }

    fn made(
        &self,
        asked: &Asked,
        heights: Option<Arc<Heights>>,
        shaped: &Shaped,
        mut loader: Loader,
    ) -> Result<Made> {
        if asked.covers.len() > MOST_LAID_OVER + 1 {
            tracing::warn!(
                terrain = asked.terrain.heights,
                most = MOST_LAID_OVER + 1,
                "a terrain has more grounds than can lie on it; the uppermost are left out"
            );
        }

        let covers = covers_that_lie_on(asked);

        let (grounded, pictures) = rayon::join(
            || self.grounded(asked, heights, shaped),
            || self.pictures(covers),
        );
        let (grounded, refused) = grounded?;
        let render = |source| Error::Render { source };

        let (covers, materials): (Vec<_>, Vec<_>) = covers
            .iter()
            .zip(&pictures)
            .map(|(cover, pictures)| {
                let (id, material) = material_of(&mut loader, cover, pictures)?;

                Ok(((id, cover.repeats), material))
            })
            .collect::<laurus_render::Result<Vec<_>>>()
            .map_err(render)?
            .into_iter()
            .unzip();

        Ok(Made {
            grounded,
            refused,
            covers,
            materials,
            parcel: loader.parcel().map_err(render)?,
        })
    }

    pub fn brings(&self, need: Need) -> Result<Brought> {
        match need {
            Need::Form { file, heights } => {
                let heights = match heights {
                    Some(heights) => heights,
                    None => Arc::new(self.heights(&file)?),
                };
                let form = felt(&heights, &Gaps::default());

                Ok(Brought::Form { heights, form })
            }

            Need::Laid { ground } => {
                let gaps = ground.pierced().map(gaps_of).unwrap_or_default();

                Ok(Brought::Laid(felt(ground.heights(), &gaps)))
            }

            Need::Made {
                asked,
                heights,
                shaped,
                loader,
            } => self
                .made(&asked, heights, &shaped, *loader)
                .map(|made| Brought::Made(Box::new(made))),

            Need::Cut(Cutting {
                number,
                ground,
                laid,
                tiles,
            }) => all_cut(&ground, &laid, tiles)
                .map(|tiles| Brought::Cut { number, tiles })
                .map_err(|source| Error::Render { source }),

            Need::Reshaped(reshaping) => reshaping
                .reshaped()
                .map(Brought::Reshaped)
                .map_err(|source| Error::Render { source }),
        }
    }
}
