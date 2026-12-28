mod facing;
mod flipbooks;
mod followed;
mod painting;
mod ranks;
mod sheet;
mod tags;
#[cfg(test)]
mod tests;
mod tiled;
mod wearers;
mod woven;

use std::{
    collections::{BTreeMap, BTreeSet},
    panic,
    path::PathBuf,
    slice,
    sync::{Arc, mpsc::Receiver},
    thread::{Builder, JoinHandle},
};

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    query::{With, Without},
    world::World as Entities,
};
use glam::{DVec3, Mat3, Vec2, Vec3};
use laurus_asset::{
    Cells, Cover, Cutout, Laid, Library, ReadAs, Role, Slices, Tags, Texture, Wanted,
};
use laurus_core::{Besides, Filter, span};
use laurus_physics::Breaks;
use laurus_platform::Size;
use laurus_render::{
    ColoursIn, Cut, Finish, Loader, Material, MaterialId, MeshId, Parcel, ParcelId, Placing, Shape,
    Stillness, Texels, TextureId, Textured, World,
};
use laurus_scene::{
    Among, Cycles, Feels, Id, Kinds, Known, Lattice, Sprite, Standing, Tilemap, Tiles, Weave,
};
use parking_lot::Mutex;
use rayon::prelude::*;

pub use crate::sprites::{
    facing::Looker,
    flipbooks::{
        Finished, VERBS, flipbooks_show, flipbooks_turn, scripts_hear_what_flipbooks_finished,
    },
    followed::{Followed, FollowedAsItBreaks},
    painting::VERBS as PAINTING_VERBS,
    tags::TagsOfFiles,
    tiled::Seen,
    wearers::Wearers,
};
use crate::{
    breaking::flat::{Asunder, DrawnPiece, FlatCuttings, FlatPieces, Parting, PicturesCut},
    error::{Error, Result},
    hands::SOON,
    hidden::OutOfSight,
    meanings::as_meant,
    parallax::Layers,
    roots::Roots,
    sprites::{
        facing::Facing,
        ranks::Ranks,
        sheet::{InFrames, Sheet},
        tiled::{
            Chunks, ReadAcross, Tileset, Windows, chunk_at, cut, keeps_still,
            levels_keeping_tiles_apart, quad, texels_inset, tiles_in, turned, two_triangles,
        },
        woven::Woven,
    },
    watch::{Eye, Watcher},
};

const BRINGS_A_SPRITE: &str = "laurus-sprites";
pub const METRES_A_LAYER: f64 = 0.01;
const MOST_NAMES_PASSED_OVER_TOLD: usize = 8;
const CUT_BELOW: u8 = 128;
const SHARE_CUT_BELOW: f32 = 0.5;
const TEXELS_AN_OUTLINE_IS_TOLD_BY: u32 = 192;
pub const PLACED_BEYOND_THE_EDGES: f64 = 0.5;
const HELD_BEYOND_THE_EDGES: f64 = 1.0;
const BITS_OF_A_CHUNK: u32 = 32;
const BITS_OF_WHERE_A_CHUNK_IS: u32 = 20;
const METRES_HIGH_UNSAID: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Use {
    Colour,
    Relief,
    Glow,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Dress {
    picture: String,
    normals: String,
    glow: String,
    tint: [u32; 3],
    nits: u32,
    nearest: bool,
    loose: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Look {
    dress: Dress,
    flips: [bool; 2],
    sheet: Sheet,
    pivot_of: String,
    breaks: Option<PictureCut>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PictureCut {
    picture: String,
    nearest: bool,
    flips: [bool; 2],
    sheet: Sheet,
    metres: [Option<u32>; 2],
    pivot: [u32; 2],
    pivot_of: String,
    loose: bool,
    parting: Parting,
}

#[derive(Clone, Copy, Debug)]
enum Apart {
    Whole,
    Tiles([u32; 2]),
    Frames(Sheet),
}

struct Worn {
    frames: Vec<MeshId>,
    pieces: Vec<Vec<Option<DrawnPiece>>>,
    parcel: ParcelId,
    proportions: f32,
    slices: Arc<Slices>,
    has: [bool; 3],
}

struct CutFrame {
    pieces: Option<Arc<FlatPieces>>,
    drawn: Vec<Option<DrawnPiece>>,
}

struct Dressed {
    material: MaterialId,
    colour: Option<Arc<Texture>>,
    levels: usize,
    laid: Option<Laid>,
    has: [bool; 3],
}

enum Laying {
    Alike(Option<Laid>),
    Otherwise,
}

#[derive(Clone, Copy)]
struct Mesh {
    mesh: MeshId,
    first: u32,
}

struct Chunk {
    rank: Option<i64>,
    still: Option<Mesh>,
    turning: Vec<(usize, Vec<Option<Mesh>>)>,
}

struct Held {
    window: Windows,
    parcel: ParcelId,
    chunks: BTreeMap<[u32; 2], Vec<Chunk>>,
}

struct Map {
    tiles: Tiles,
    cycles: Cycles,
}

struct Tiled {
    asked: Tilemap,
    woven: Option<Woven>,
    ranks: Ranks,
    map: Option<Arc<Map>>,
    held: Option<Held>,
    coming: bool,
    shown_until_held: Option<Box<Self>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Read {
    file: String,
    used: Use,
    cells: Cells,
    tags: Tags,
    laid_by: Option<String>,
}

type Kept = BTreeMap<Read, Option<Arc<Texture>>>;

struct Dresser {
    library: Library,
    roots: Roots,
    eye: Eye,
    kept: Mutex<Kept>,
}

enum Need {
    Look(Look),
    Chunks {
        entity: Entity,
        asked: Tilemap,
        map: Arc<Map>,
        window: Windows,
    },
}

enum Brought {
    Look {
        frames: Vec<MeshId>,
        cut: Vec<CutFrame>,
        parcel: Parcel,
        proportions: f32,
        slices: Arc<Slices>,
        has: [bool; 3],
    },
    Chunks {
        chunks: BTreeMap<[u32; 2], Vec<Chunk>>,
        past_the_set: BTreeSet<u32>,
        turned_in_vain: BTreeSet<u32>,
        parcel: Parcel,
    },
}

struct Coming {
    need: Need,
    thread: JoinHandle<Result<Brought>>,
}

pub struct Sprites {
    dresser: Arc<Dresser>,
    looks: BTreeMap<Look, Worn>,
    written_since: BTreeSet<Look>,
    pictures_cut: Arc<PicturesCut>,
    followed: Option<FollowedAsItBreaks<Sprite>>,
    wearers: Wearers<Look>,
    facing: Facing,
    changes: u64,
    tilemaps: BTreeMap<Entity, Tiled>,
    coming: Vec<Coming>,
    seen: Vec<Seen>,
    missing: BTreeSet<String>,
    unknown_slices: BTreeSet<(String, String)>,
    said: BTreeSet<String>,
    among: EntityHashMap<f64>,
    written_again: Receiver<String>,
    wanted: Wanted,
}

impl Use {
    const fn role(self) -> Role {
        match self {
            Self::Colour => Role::CutColour { below: CUT_BELOW },
            Self::Relief => Role::Normal,
            Self::Glow => Role::Colour,
        }
    }

    const fn in_cells(self, cells: Cells) -> ReadAs {
        ReadAs {
            role: self.role(),
            cells,
            tags: Tags::Heeded,
        }
    }
}

impl Dress {
    fn of(pictures: [&str; 3], tint: [f32; 3], nits: f32, nearest: bool) -> Self {
        let [picture, normals, glow] = pictures.map(str::to_owned);

        Self {
            picture,
            normals,
            glow,
            tint: tint.map(f32::to_bits),
            nits: nits.to_bits(),
            nearest,
            loose: false,
        }
    }

    fn of_a_sprite(sprite: &Sprite) -> Self {
        Self {
            loose: sprite.loose,
            ..Self::of(
                [&sprite.picture, &sprite.normals, &sprite.glow],
                sprite.tint,
                sprite.nits,
                sprite.nearest,
            )
        }
    }

    fn of_a_tilemap(tilemap: &Tilemap) -> Self {
        Self::of(
            [&tilemap.tileset, &tilemap.normals, &tilemap.glow],
            tilemap.tint,
            tilemap.nits,
            tilemap.nearest,
        )
    }

    fn pictures(&self) -> [(&str, Use); 3] {
        [
            (self.picture.as_str(), Use::Colour),
            (self.normals.as_str(), Use::Relief),
            (self.glow.as_str(), Use::Glow),
        ]
    }

    fn wears(&self, file: &str) -> bool {
        self.pictures().iter().any(|(worn, _)| *worn == file)
    }
}

impl PictureCut {
    pub fn of(sprite: &Sprite, parting: Parting) -> Self {
        Self {
            picture: sprite.picture.clone(),
            nearest: sprite.nearest,
            flips: [sprite.flips_across, sprite.flips_up],
            sheet: Sheet::of(sprite),
            metres: [sprite.wide, sprite.high].map(|metres| metres.map(f32::to_bits)),
            pivot: [sprite.pivot_across, sprite.pivot_up].map(f32::to_bits),
            pivot_of: sprite.pivot_of.clone(),
            loose: sprite.loose,
            parting,
        }
    }

    fn reach(&self, proportions: f32, slices: &Slices, frame: u32) -> [Vec2; 2] {
        let [wide, high] = self.metres.map(|metres| metres.map(f32::from_bits));
        let [pivot_across, pivot_up] = self.pivot.map(f32::from_bits);
        let [flips_across, flips_up] = self.flips;

        let sprite = Sprite {
            wide,
            high,
            pivot_across,
            pivot_up,
            pivot_of: self.pivot_of.clone(),
            flips_across,
            flips_up,
            ..Sprite::default()
        };

        reach_of_a_sprite(quad_of(&sprite, proportions, slices, frame)).map(Vec3::truncate)
    }

    #[cfg(test)]
    pub fn in_pieces(
        &self,
        proportions: f32,
        shows: impl Fn(Vec2) -> bool,
    ) -> Option<Arc<FlatPieces>> {
        self.in_pieces_reaching(self.reach(proportions, &Slices::default(), 0), shows)
    }

    fn in_pieces_reaching(
        &self,
        reach: [Vec2; 2],
        shows: impl Fn(Vec2) -> bool,
    ) -> Option<Arc<FlatPieces>> {
        let cutout = Cutout::pictured(reach.map(|corner| corner.to_array()), |shares| {
            shows(shares.into())
        });

        FlatPieces::of(&cutout, self.parting)
            .inspect_err(|why| {
                tracing::error!(
                    error = why as &dyn std::error::Error,
                    file = self.picture,
                    "a sprite that cannot be cut into pieces never breaks"
                );
            })
            .ok()
            .map(Arc::new)
    }
}

impl Look {
    fn of(sprite: &Sprite, asunder: Option<Asunder>) -> Self {
        Self {
            dress: Dress::of_a_sprite(sprite),
            flips: [sprite.flips_across, sprite.flips_up],
            sheet: Sheet::of(sprite),
            pivot_of: sprite.pivot_of.clone(),
            breaks: asunder.map(|asunder| PictureCut::of(sprite, asunder.parting())),
        }
    }

    const fn apart(&self, sheet: Sheet) -> Apart {
        if self.dress.nearest && !sheet.is_one_picture() {
            Apart::Frames(sheet)
        } else {
            Apart::Whole
        }
    }

    const fn cells(&self, sheet: Sheet) -> Cells {
        cells_of_a_sheet(self.dress.nearest, sheet)
    }
}

pub fn tilemaps_shown(entities: &mut Entities) -> BTreeMap<Entity, (Tilemap, Standing)> {
    let mut tilemaps =
        entities.query_filtered::<(Entity, &Tilemap, &Standing), Without<OutOfSight>>();

    tilemaps
        .iter(entities)
        .map(|(entity, tilemap, standing)| {
            let tilemap = as_meant(entities, entity, tilemap).into_owned();

            (entity, (tilemap, *standing))
        })
        .collect()
}

fn shows_what_is_gone(before: [bool; 3], now: [bool; 3]) -> bool {
    before.iter().zip(now).any(|(had, has)| *had && !has)
}

const fn cells_of_a_sheet(nearest: bool, sheet: Sheet) -> Cells {
    if sheet.is_one_picture() {
        Cells::Whole
    } else if nearest {
        Cells::Adjoining([sheet.columns, sheet.rows])
    } else {
        Cells::Frames([sheet.columns, sheet.rows])
    }
}

fn cells_of_a_tileset(tilemap: &Tilemap) -> Cells {
    if tilemap.nearest {
        Cells::Adjoining([1, 1])
    } else {
        Cells::Tiles(Lattice::of(tilemap).pixels_of_a_picture(tilemap))
    }
}

pub fn tinted(tint: [f32; 3], colours_in: ColoursIn) -> [f32; 4] {
    let [red, green, blue] = colours_in
        .from_bt709(tint.map(f64::from))
        .map(|part| part as f32);

    [red, green, blue, 1.0]
}

fn laid_alike(worn: &[&Option<Arc<Texture>>; 3]) -> Laying {
    let mut worn = worn.iter().filter_map(|texture| texture.as_deref());

    let Some(first) = worn.next() else {
        return Laying::Alike(None);
    };
    let is_alike = worn.all(|texture| match (&first.laid, &texture.laid) {
        (Some(one), Some(other)) => one.is_read_at_the_same_shares_as(other),
        (one, other) => one.is_none() && other.is_none(),
    });

    if is_alike {
        Laying::Alike(first.laid)
    } else {
        Laying::Otherwise
    }
}

fn levels_put_up(texture: &Texture, apart: Apart) -> usize {
    let size = [texture.width, texture.height];
    let levels = texture.levels.len();

    match apart {
        Apart::Whole => levels,
        Apart::Tiles(pixels) => levels_keeping_tiles_apart(pixels, size, levels),

        Apart::Frames(sheet) => sheet
            .frame(size)
            .map_or(1, |frame| levels_keeping_tiles_apart(frame, size, levels)),
    }
}

fn put_up(
    loader: &mut Loader,
    texture: &Texture,
    apart: Apart,
) -> laurus_render::Result<TextureId> {
    loader.texture(&Texels {
        coding: texture.coding,
        size: Size {
            width: texture.width,
            height: texture.height,
        },
        levels: &texture.levels[..levels_put_up(texture, apart)],
    })
}

fn bytes_of(texture: &Texture, apart: Apart) -> u64 {
    texture.levels[..levels_put_up(texture, apart)]
        .iter()
        .map(|level| level.len() as u64)
        .sum()
}

fn proportions_of(texture: Option<&Texture>) -> f32 {
    texture.map_or(1.0, |texture| {
        let [wide, high] = texture
            .laid
            .map_or([texture.width, texture.height], |laid| laid.source);

        wide.max(1) as f32 / high.max(1) as f32
    })
}

pub fn layered(at: DVec3, layer: i32) -> DVec3 {
    layered_toward(at, layer, DVec3::Z)
}

fn layered_toward(at: DVec3, layer: i32, toward: DVec3) -> DVec3 {
    at + toward * (f64::from(layer) * METRES_A_LAYER)
}

pub fn whose(entity: Entity, chunk: u32) -> u64 {
    u64::from(entity.index_u32()) << BITS_OF_A_CHUNK | u64::from(chunk)
}

pub fn pictures_of_a_sprite(
    sprite: &Sprite,
    found: impl FnOnce(&str) -> Option<PathBuf>,
) -> ([(&str, ReadAs); 3], Option<&str>) {
    let InFrames {
        sheet, is_loose, ..
    } = InFrames::of_the_picture(
        (&sprite.picture, sprite.loose),
        Sheet::of(sprite),
        found,
        |_| {},
    );
    let cells = cells_of_a_sheet(sprite.nearest, sheet);
    let pictures = [
        (&sprite.picture[..], Use::Colour.in_cells(cells)),
        (&sprite.normals[..], Use::Relief.in_cells(cells)),
        (&sprite.glow[..], Use::Glow.in_cells(cells)),
    ];

    (pictures, is_loose.then_some(&sprite.picture[..]))
}

pub fn pictures_of_a_tilemap(tilemap: &Tilemap) -> [(&str, ReadAs); 3] {
    let cells = cells_of_a_tileset(tilemap);

    [
        (&tilemap.tileset, Use::Colour.in_cells(cells)),
        (&tilemap.normals, Use::Relief.in_cells(cells)),
        (&tilemap.glow, Use::Glow.in_cells(cells)),
    ]
}

pub fn size_of_a_sprite(sprite: &Sprite, proportions: f32) -> Vec2 {
    match (sprite.wide, sprite.high) {
        (Some(wide), Some(high)) => Vec2::new(wide, high),
        (Some(wide), None) => Vec2::new(wide, wide / proportions),
        (None, Some(high)) => Vec2::new(high * proportions, high),
        (None, None) => Vec2::new(METRES_HIGH_UNSAID * proportions, METRES_HIGH_UNSAID),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub size: Vec2,
    pub pivot: Vec2,
}

pub fn quad_of(sprite: &Sprite, proportions: f32, slices: &Slices, frame: u32) -> Quad {
    let of_a_slice = (!sprite.pivot_of.is_empty())
        .then(|| slices.pivot(&sprite.pivot_of, frame))
        .flatten()
        .map(|[across, up]| {
            let flipped = |share: f32, flips: bool| if flips { 1.0 - share } else { share };

            Vec2::new(
                flipped(across, sprite.flips_across),
                flipped(up, sprite.flips_up),
            )
        });

    Quad {
        size: size_of_a_sprite(sprite, proportions),
        pivot: of_a_slice.unwrap_or_else(|| Vec2::new(sprite.pivot_across, sprite.pivot_up)),
    }
}

pub fn sprite_placed(sprite: &Sprite, quad: Quad, standing: &Standing) -> (DVec3, Mat3) {
    sprite_placed_toward(sprite, quad, standing, DVec3::Z)
}

fn sprite_placed_toward(
    sprite: &Sprite,
    quad: Quad,
    standing: &Standing,
    toward: DVec3,
) -> (DVec3, Mat3) {
    let offset = ((Vec2::splat(0.5) - quad.pivot) * quad.size).extend(0.0);

    (
        layered_toward(standing.point(offset), sprite.layer, toward),
        standing.turned * Mat3::from_diagonal(quad.size.extend(1.0)),
    )
}

pub fn reach_of_a_sprite(Quad { size, pivot }: Quad) -> [Vec3; 2] {
    [-pivot, Vec2::ONE - pivot].map(|shares| (shares * size).extend(0.0))
}

pub(crate) fn reach_of_a_sprite_without_a_card(
    sprite: &Sprite,
    roots: &Roots,
    library: &Library,
) -> [Vec3; 2] {
    let frames = InFrames::of_the_picture(
        (&sprite.picture, sprite.loose),
        Sheet::of(sprite),
        |file| roots.found(file).ok(),
        |_| {},
    );
    let is_sized_as_written = sprite.wide.is_some() && sprite.high.is_some();

    let texture = (!is_sized_as_written && !sprite.picture.is_empty())
        .then(|| {
            let path = roots.found(&sprite.picture).ok()?;
            let read_as = Use::Colour.in_cells(cells_of_a_sheet(sprite.nearest, frames.sheet));

            let cooked = if frames.is_loose {
                library.picture_of_a_loose_sheet(&path, &path, read_as)
            } else {
                library.picture(&path, read_as)
            };

            cooked.ok().map(|cooked| cooked.it)
        })
        .flatten();
    let proportions = frames.sheet.proportions(proportions_of(texture.as_ref()));

    reach_of_a_sprite(quad_of(sprite, proportions, &frames.slices, sprite.frame))
}

fn cover_of(texture: &Texture, sheet: Sheet) -> Option<Cover> {
    if texture.least_alpha() >= CUT_BELOW {
        return None;
    }

    texture.cover(TEXELS_AN_OUTLINE_IS_TOLD_BY.saturating_mul(sheet.columns.max(sheet.rows)))
}

impl Dresser {
    fn picture(
        &self,
        file: &str,
        used: Use,
        (cells, tags): (Cells, Tags),
        laid_by: Option<&str>,
    ) -> Option<Arc<Texture>> {
        if file.is_empty() {
            return None;
        }

        let key = Read {
            file: file.to_owned(),
            used,
            cells,
            tags,
            laid_by: laid_by.map(str::to_owned),
        };

        if let Some(kept) = self.kept.lock().get(&key) {
            return kept.clone();
        }

        self.eye.on(file);

        let read_as = ReadAs {
            tags,
            ..used.in_cells(cells)
        };
        let read = self.roots.found(file).and_then(|path| {
            let cooked = match laid_by {
                Some(colour) => {
                    let colour = self.roots.found(colour)?;

                    self.library
                        .picture_of_a_loose_sheet(&path, &colour, read_as)
                }

                None => self.library.picture(&path, read_as),
            };

            cooked.map_err(|source| Error::Asset { source })
        });

        let texture = match read {
            Ok(cooked) => Some(Arc::new(cooked.it)),

            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    file,
                    "a picture of a sprite or a tilemap is left out"
                );

                None
            }
        };

        self.kept.lock().insert(key, texture.clone());

        texture
    }

    fn pictures(
        &self,
        dress: &Dress,
        cells: Cells,
        laid_by: Option<&str>,
    ) -> ([Option<Arc<Texture>>; 3], Option<Laid>) {
        let read_in = |cells| {
            dress
                .pictures()
                .map(|(file, used)| self.picture(file, used, (cells, Tags::Heeded), laid_by))
        };
        let pictures = read_in(cells);
        let [colour, relief, glow] = &pictures;

        match laid_alike(&[colour, relief, glow]) {
            Laying::Alike(laid) => (pictures, laid),

            Laying::Otherwise => {
                tracing::warn!(
                    file = dress.picture,
                    "the normals or the glow of a sheet or a tileset are not cut as it is, so its neighbours bleed into each other from afar"
                );

                (read_in(cells.without_room()), None)
            }
        }
    }

    fn in_one_space(
        &self,
        dress: &Dress,
        ([colour, relief, glow], laid): ([Option<Arc<Texture>>; 3], Option<Laid>),
        (cells, laid_by): (Cells, Option<&str>),
    ) -> [Option<Arc<Texture>>; 3] {
        let colours =
            |texture: &Option<Arc<Texture>>| texture.as_deref().map(|texture| texture.colours);

        let is_in_one = colours(&colour)
            .zip(colours(&glow))
            .is_none_or(|(one, other)| one == other);

        if is_in_one {
            return [colour, relief, glow];
        }

        let cells = if laid.is_some() {
            cells
        } else {
            cells.without_room()
        };
        let in_the_working_space =
            |file, used| self.picture(file, used, (cells, Tags::IntoTheWorkingSpace), laid_by);

        [
            in_the_working_space(&dress.picture, Use::Colour),
            relief,
            in_the_working_space(&dress.glow, Use::Glow),
        ]
    }

    fn forgets(&self, file: &str) {
        self.kept
            .lock()
            .retain(|kept, _| kept.file != file && kept.laid_by.as_deref() != Some(file));
    }

    fn dressed(
        &self,
        loader: &mut Loader,
        dress: &Dress,
        (apart, cells, laid_by): (Apart, Cells, Option<&str>),
    ) -> laurus_render::Result<Dressed> {
        let (pictures, laid) = self.pictures(dress, cells, laid_by);

        let [colour, relief, glow] = self.in_one_space(dress, (pictures, laid), (cells, laid_by));

        let colours_in = colour
            .as_deref()
            .or(glow.as_deref())
            .map_or(ColoursIn::Bt709, |texture| texture.colours);
        let filter = if dress.nearest {
            Filter::Nearest
        } else {
            Filter::Smooth
        };

        let sizes: Vec<u64> = [&colour, &relief, &glow]
            .into_iter()
            .flatten()
            .map(|texture| bytes_of(texture, apart))
            .collect();

        loader.makes_do_with_the_room_there_is(&sizes, 0);

        let has = [&colour, &relief, &glow].map(Option::is_some);
        let mut texture = |texture: &Option<Arc<Texture>>| {
            texture
                .as_ref()
                .map(|texture| {
                    put_up(loader, texture, apart).map(|texture| texture.filtered(filter))
                })
                .transpose()
        };

        let [colour_texture, relief, glow] =
            [texture(&colour)?, texture(&relief)?, texture(&glow)?];
        let tint = tinted(dress.tint.map(f32::from_bits), colours_in);
        let is_cut = colour
            .as_ref()
            .is_some_and(|texture| texture.least_alpha() < CUT_BELOW);

        let material = loader.material(&Material {
            colour: Textured {
                factor: tint,
                texture: colour_texture,
            },
            finish: Finish::MetalAndRoughness {
                metalness: 0.0,
                roughness: 1.0,
                texture: None,
            },
            nits: Textured {
                factor: Vec3::splat(f32::from_bits(dress.nits)),
                texture: glow,
            },
            relief: Textured {
                factor: 1.0,
                texture: relief,
            },
            cut: if is_cut {
                Cut::Below(SHARE_CUT_BELOW)
            } else {
                Cut::Nothing
            },
            colours_in,
            ..Material::default()
        })?;

        let levels = colour
            .as_deref()
            .map_or(1, |texture| levels_put_up(texture, apart));

        Ok(Dressed {
            material,
            colour,
            levels,
            laid,
            has,
        })
    }

    fn frames_of(&self, look: &Look) -> InFrames {
        InFrames::of_the_picture(
            (&look.dress.picture, look.dress.loose),
            look.sheet,
            |file| {
                self.eye.on(file);
                self.roots.found(file).ok()
            },
            |why| {
                tracing::warn!(
                    why = &why as &dyn std::error::Error,
                    file = look.dress.picture,
                    "the frames of a loose sheet are not found, and the picture is shown whole"
                );
            },
        )
    }

    fn look(&self, look: &Look, mut loader: Loader) -> laurus_render::Result<Brought> {
        let InFrames {
            sheet,
            frames: frames_drawn,
            is_loose,
            slices,
        } = self.frames_of(look);
        let laid_by = is_loose.then_some(look.dress.picture.as_str());

        let Dressed {
            material,
            colour,
            levels,
            laid,
            has,
        } = self.dressed(
            &mut loader,
            &look.dress,
            (look.apart(sheet), look.cells(sheet), laid_by),
        )?;

        let (size, inset) = colour.as_deref().map_or(([1, 1], 0.0), |texture| {
            (
                [texture.width, texture.height],
                texels_inset(look.dress.nearest, levels),
            )
        });

        let read_across = |frame| {
            let read = laid
                .and_then(|laid| laid.corners_of(frame))
                .unwrap_or_else(|| sheet.corners_of(frame, size, inset));

            ReadAcross::of(look.flips, read)
        };

        let frames = (0..frames_drawn)
            .map(|frame| {
                let (grid, corners) = quad(read_across(frame));

                loader.mesh(&Shape {
                    grid,
                    corners: &corners,
                    indices: two_triangles(),
                    material,
                    holds: &[],
                    besides: Besides::NOTHING,
                    morphs: &[],
                })
            })
            .collect::<laurus_render::Result<_>>()?;
        let proportions = sheet.proportions(proportions_of(colour.as_deref()));

        let cut = look
            .breaks
            .as_ref()
            .map(|cut| {
                let cover = colour
                    .as_deref()
                    .and_then(|texture| cover_of(texture, sheet));
                (0..frames_drawn)
                    .into_par_iter()
                    .map_init(
                        || span("cut a sprite into pieces"),
                        |_, frame| {
                            let read = read_across(frame);
                            let reach = cut.reach(proportions, &slices, frame);
                            let shows = |shares: Vec2| {
                                cover.as_ref().is_none_or(|cover| {
                                    cover.alpha_at(read.at(shares)) >= CUT_BELOW
                                })
                            };

                            (read, reach, cut.in_pieces_reaching(reach, shows))
                        },
                    )
                    .collect::<Vec<_>>()
                    .into_iter()
                    .map(|(read, [least, most], pieces)| {
                        let dressed =
                            |at: Vec2| (read.tangent(), read.at((at - least) / (most - least)));
                        let drawn = pieces
                            .as_ref()
                            .map(|pieces| pieces.drawn(&mut loader, material, dressed))
                            .transpose()?
                            .unwrap_or_default();

                        Ok(CutFrame { pieces, drawn })
                    })
                    .collect::<laurus_render::Result<_>>()
            })
            .transpose()?
            .unwrap_or_default();

        Ok(Brought::Look {
            frames,
            cut,
            parcel: loader.parcel()?,
            proportions,
            slices,
            has,
        })
    }

    fn chunks(
        &self,
        asked: &Tilemap,
        Map { tiles, cycles }: &Map,
        window: &Windows,
        mut loader: Loader,
    ) -> laurus_render::Result<Brought> {
        let pixels = Lattice::of(asked).pixels_of_a_picture(asked);
        let apart = if asked.nearest {
            Apart::Tiles(pixels)
        } else {
            Apart::Whole
        };
        let Dressed {
            material,
            colour: tileset,
            levels,
            laid,
            ..
        } = self.dressed(
            &mut loader,
            &Dress::of_a_tilemap(asked),
            (apart, cells_of_a_tileset(asked), None),
        )?;

        let [wide, high] = tileset
            .as_ref()
            .map_or(pixels, |texture| [texture.width, texture.height]);

        let tileset = if let Some(laid) = laid {
            Tileset::Laid(laid)
        } else if tileset.is_some() && asked.nearest {
            Tileset::nearest(wide, high, pixels, levels)
        } else {
            Tileset::smooth(wide, high, pixels)
        };

        let woven = Woven::of(asked);
        let mut chunks = BTreeMap::new();
        let mut past_the_set = BTreeSet::new();
        let mut turned_in_vain = BTreeSet::new();

        for chunk in window.each() {
            let ranks = woven.map_or_else(
                || vec![None],
                |woven| woven.ranks_of(tiles, chunk).into_iter().map(Some).collect(),
            );
            let turn_here: BTreeSet<usize> = tiles_in(tiles, chunk)
                .filter_map(|(_, tile)| cycles.whose(tile.number()))
                .map(|(cycle, _)| cycle)
                .collect();

            if let Some(woven) = woven {
                turned_in_vain.extend(
                    tiles_in(tiles, chunk)
                        .filter(|(_, tile)| woven.lies_in_vain(tile.lie()))
                        .map(|(_, tile)| tile.number()),
                );
            }

            let mut of_the_chunk = Vec::new();

            for rank in ranks {
                let mut mesh = |whose: Option<usize>, shown: &dyn Fn(u32) -> Option<u32>| {
                    let cut = match woven.zip(rank.as_ref()) {
                        Some((woven, rank)) => woven.cut(rank, tileset, shown),
                        None => cut(tiles, asked.metres, tileset, chunk, shown),
                    };
                    let Some(cut) = cut else {
                        return Ok(None);
                    };
                    let is_one = |tile| cycles.whose(tile).map(|(cycle, _)| cycle) == whose;
                    let first = rank.as_ref().map_or(0, |rank| rank.first_of(is_one));

                    past_the_set.extend(cut.past_the_set.iter().copied());

                    loader
                        .mesh(&Shape {
                            grid: cut.grid,
                            corners: &cut.corners,
                            indices: &cut.indices,
                            material,
                            holds: &[],
                            besides: Besides::NOTHING,
                            morphs: &[],
                        })
                        .map(|mesh| Some(Mesh { mesh, first }))
                };

                let still = mesh(None, &keeps_still(cycles))?;
                let turning = cycles
                    .iter()
                    .enumerate()
                    .filter(|(number, _)| turn_here.contains(number))
                    .map(|(number, cycle)| {
                        (0..cycle.frames())
                            .map(|by| mesh(Some(number), &turned(cycles, (number, cycle), by)))
                            .collect::<laurus_render::Result<_>>()
                            .map(|frames| (number, frames))
                    })
                    .collect::<laurus_render::Result<Vec<_>>>()?;

                if still.is_some() || !turning.is_empty() {
                    of_the_chunk.push(Chunk {
                        rank: rank.and_then(|rank| rank.rank),
                        still,
                        turning,
                    });
                }
            }

            if !of_the_chunk.is_empty() {
                chunks.insert(chunk, of_the_chunk);
            }
        }

        Ok(Brought::Chunks {
            chunks,
            past_the_set,
            turned_in_vain,
            parcel: loader.parcel()?,
        })
    }

    fn brings(&self, need: &Need, loader: Loader) -> Result<Brought> {
        let brought = match need {
            Need::Look(look) => self.look(look, loader),

            Need::Chunks {
                asked, map, window, ..
            } => self.chunks(asked, map, window, loader),
        };

        brought.map_err(|source| Error::Render { source })
    }
}

impl Need {
    const fn breaks(&self) -> bool {
        matches!(
            self,
            Self::Look(Look {
                breaks: Some(_),
                ..
            })
        )
    }

    const fn look(&self) -> Option<&Look> {
        match self {
            Self::Look(look) => Some(look),
            Self::Chunks { .. } => None,
        }
    }

    fn file(&self) -> &str {
        match self {
            Self::Look(look) => &look.dress.picture,
            Self::Chunks { asked, .. } => &asked.tileset,
        }
    }
}

impl Worn {
    fn piece(&self, frame: u32, number: u32) -> Option<&DrawnPiece> {
        self.pieces
            .get(frame as usize)?
            .get(number as usize)?
            .as_ref()
    }
}

impl Held {
    fn goes(self, world: &mut World) {
        world.let_go(self.parcel);
    }
}

impl Tiled {
    fn of(asked: &Tilemap) -> Self {
        let tiles = Tiles::of(asked)
            .inspect_err(|error| {
                tracing::error!(
                    error = error as &dyn std::error::Error,
                    tileset = asked.tileset,
                    "the tiles of a tilemap make no sense, so it is left out"
                );
            })
            .ok();
        let cycles = Cycles::of(asked)
            .inspect_err(|error| {
                tracing::error!(
                    error = error as &dyn std::error::Error,
                    tileset = asked.tileset,
                    "how the tiles of a tilemap move makes no sense, so all of them keep still"
                );
            })
            .unwrap_or_default();

        for passed_over in Feels::of(asked)
            .iter()
            .flat_map(|feels| feels.passed_over())
            .take(MOST_NAMES_PASSED_OVER_TOLD)
        {
            tracing::warn!(%passed_over, tileset = asked.tileset, "a tilemap says how a kind of tile feels that it does not have");
        }

        for kind in Kinds::of(asked)
            .iter()
            .flat_map(Kinds::iter)
            .filter(|kind| kind.is_named_like_a_tile())
        {
            tracing::warn!(
                kind = kind.name(),
                tileset = asked.tileset,
                "a kind of tile is named as a turned tile is written, so a script that names it paints the kind"
            );
        }

        Self {
            asked: asked.clone(),
            woven: Woven::of(asked),
            ranks: Ranks::default(),
            map: tiles.map(|tiles| Arc::new(Map { tiles, cycles })),
            held: None,
            coming: false,
            shown_until_held: None,
        }
    }

    fn looks_within(&self, window: &Windows, asked: &Tilemap, map: &Map) -> bool {
        let is_of_the_same_look = Tilemap {
            tiles: self.asked.tiles.clone(),
            kinds: self.asked.kinds.clone(),
            feels: self.asked.feels.clone(),
            means: self.asked.means.clone(),
            ..asked.clone()
        } == self.asked;

        is_of_the_same_look
            && self.map.as_ref().is_some_and(|own| {
                own.tiles.is_of_the_size_of(&map.tiles)
                    && window
                        .tiles()
                        .all(|[from, to]| own.tiles.is_alike_within(&map.tiles, from, to))
            })
    }

    fn after(self, mut before: Self, world: &mut World) -> Self {
        let is_still_shown = before
            .held
            .as_ref()
            .zip(before.map.as_deref())
            .is_some_and(|(held, map)| self.looks_within(&held.window, &before.asked, map));

        if is_still_shown || before.held.is_none() {
            return Self {
                ranks: before.ranks,
                held: before.held,
                coming: before.coming,
                shown_until_held: before.shown_until_held,
                ..self
            };
        }

        if let Some(earlier) = before.shown_until_held.take() {
            earlier.goes(world);
        }

        Self {
            ranks: before.ranks,
            coming: before.coming,
            shown_until_held: Some(Box::new(before)),
            ..self
        }
    }

    fn arrived(&mut self, (asked, map): (&Tilemap, &Arc<Map>), held: Held, world: &mut World) {
        if self.looks_within(&held.window, asked, map) {
            self.is_held(held, world);
        } else if self.held.is_some() {
            held.goes(world);
        } else {
            self.forgets_what_was_shown(world);
            self.shown_until_held = Some(Box::new(Self {
                asked: asked.clone(),
                woven: Woven::of(asked),
                ranks: self.ranks,
                map: Some(Arc::clone(map)),
                held: Some(held),
                coming: false,
                shown_until_held: None,
            }));
        }
    }

    fn shown(&self) -> &Self {
        match &self.shown_until_held {
            Some(before) if self.held.is_none() => before,
            _ => self,
        }
    }

    fn reach(&self) -> Option<[Vec3; 2]> {
        let tiles = &self.map.as_ref()?.tiles;
        let metres = self.asked.metres;

        if let Some(woven) = &self.woven {
            return Some(woven.reach(tiles));
        }

        Some([
            Vec3::new(0.0, -(tiles.high() as f32) * metres, 0.0),
            Vec3::new(tiles.wide() as f32 * metres, 0.0, 0.0),
        ])
    }

    fn window(&self, standing: &[Standing], seen: &[Seen], beyond: f64) -> Windows {
        let Some(map) = &self.map else {
            return Windows::default();
        };

        if seen.is_empty() {
            return [Chunks::all_of(&map.tiles)].into_iter().collect();
        }

        seen.iter()
            .flat_map(|seen| standing.iter().map(move |standing| (seen, standing)))
            .map(|(seen, standing)| {
                let seen = seen.grown_by(beyond);

                match &self.woven {
                    Some(woven) => woven.seen_in(&map.tiles, standing, &seen),
                    None => Chunks::seen_in(&map.tiles, self.asked.metres, standing, &seen),
                }
            })
            .collect()
    }

    fn ranks_what_is_seen(&mut self, standing: &[Standing], seen: &[Seen]) {
        if let Some(woven) = self.woven.filter(Woven::rises) {
            let windows: Vec<[i64; 2]> = seen
                .iter()
                .flat_map(|seen| {
                    standing
                        .iter()
                        .map(move |standing| woven.ranks_seen_in(standing, seen))
                })
                .collect();

            self.ranks = self.ranks.seen_in(&windows);
        }

        if let Some(before) = &mut self.shown_until_held {
            before.ranks_what_is_seen(standing, seen);
        }
    }

    fn nearer_by(&self, rank: Option<i64>) -> f64 {
        rank.map_or(0.0, |rank| self.ranks.nearer_by(rank))
    }

    fn among_it(&self, standing: &Standing, at: DVec3) -> f64 {
        let nearer_by = self
            .woven
            .filter(Woven::rises)
            .map_or(METRES_A_LAYER / 2.0, |woven| {
                self.ranks.nearer_by_among(woven.rank_at(standing, at))
            });

        layered(standing.at, self.asked.layer).z + nearer_by
    }

    fn is_held(&mut self, held: Held, world: &mut World) {
        if let Some(replaced) = self.held.replace(held) {
            replaced.goes(world);
        }

        self.forgets_what_was_shown(world);
    }

    fn forgets_what_was_shown(&mut self, world: &mut World) {
        if let Some(before) = self.shown_until_held.take() {
            before.goes(world);
        }
    }

    fn goes(self, world: &mut World) {
        if let Some(held) = self.held {
            held.goes(world);
        }

        if let Some(before) = self.shown_until_held {
            before.goes(world);
        }
    }
}

impl Sprites {
    pub fn kept_in(library: PathBuf, roots: Roots, watcher: &Watcher, wanted: Wanted) -> Self {
        let (eye, written_again) = watcher.eye();

        Self {
            dresser: Arc::new(Dresser {
                library: Library::in_folder(library).while_it_is(wanted.clone()),
                roots,
                eye,
                kept: Mutex::default(),
            }),
            looks: BTreeMap::new(),
            written_since: BTreeSet::new(),
            pictures_cut: Arc::default(),
            followed: None,
            wearers: Wearers::default(),
            facing: Facing::default(),
            changes: 0,
            tilemaps: BTreeMap::new(),
            coming: Vec::new(),
            seen: Vec::new(),
            missing: BTreeSet::new(),
            unknown_slices: BTreeSet::new(),
            said: BTreeSet::new(),
            among: EntityHashMap::default(),
            written_again,
            wanted,
        }
    }

    pub fn sees(&mut self, seen: impl IntoIterator<Item = Seen>) {
        self.seen.clear();
        self.seen.extend(seen);
    }

    pub fn seen(&self) -> &[Seen] {
        &self.seen
    }

    pub const fn missing(&self) -> &BTreeSet<String> {
        &self.missing
    }

    pub const fn changes(&self) -> u64 {
        self.changes
    }

    pub fn is_bringing(&self) -> Option<&str> {
        self.coming.first().map(|coming| coming.need.file())
    }

    pub fn follow(&mut self, entities: &mut Entities, world: &mut World) {
        self.follows_what_was_written_again(world);

        let finished: Vec<Coming> = self
            .coming
            .extract_if(.., |coming| coming.thread.is_finished())
            .collect();

        for coming in finished {
            self.arrived(coming, world);
        }

        self.follows_the_sprites(entities, world);
        self.follows_the_tilemaps(entities, world);
    }

    pub fn follow_until_all_is_here(&mut self, entities: &mut Entities, world: &mut World) {
        self.follow(entities, world);

        while !self.coming.is_empty() {
            let coming = self.coming.remove(0);

            self.arrived(coming, world);
            self.follow(entities, world);
        }
    }

    pub fn follow_until_what_breaks_is_cut(&mut self, entities: &mut Entities, world: &mut World) {
        let mut breaking = entities.query_filtered::<(), (With<Breaks>, With<Sprite>)>();

        if breaking.iter(entities).next().is_none() {
            return;
        }

        self.follows_the_sprites(entities, world);

        while let Some(at) = self.coming.iter().position(|coming| coming.need.breaks()) {
            let coming = self.coming.remove(at);

            self.arrived(coming, world);
        }

        self.keeps_the_cuts_that_are_worn(entities);
    }

    fn follows_what_was_written_again(&mut self, world: &mut World) {
        while let Ok(file) = self.written_again.try_recv() {
            tracing::info!(file, "a picture of a sprite or a tilemap was written again");

            self.dresser.forgets(&file);
            self.missing.remove(&file);

            let coming = self.coming.iter().filter_map(|coming| coming.need.look());
            let wear_it = self
                .looks
                .keys()
                .chain(coming)
                .filter(|look| look.dress.wears(&file))
                .cloned();

            self.written_since.extend(wear_it);

            for tiled in self.tilemaps.values_mut() {
                if Dress::of_a_tilemap(&tiled.asked).wears(&file)
                    && let Some(held) = tiled.held.take()
                {
                    held.goes(world);
                }
            }
        }
    }

    fn follows_the_sprites(&mut self, entities: &mut Entities, world: &mut World) {
        let mut followed = self
            .followed
            .take()
            .filter(|followed| followed.is_of(entities))
            .unwrap_or_else(|| {
                self.wearers = Wearers::default();
                self.facing = Facing::default();

                FollowedAsItBreaks::new(entities)
            });

        let turned = followed.follow(entities);

        self.followed = Some(followed);

        for entity in turned.gone {
            self.wearers.is_worn(entity, None);
            self.facing.forgets(entity);
        }

        for entity in turned.changed {
            let look = entities.get::<Sprite>(entity).map(|sprite| {
                Look::of(
                    &as_meant(entities, entity, sprite),
                    Asunder::of(entities, entity),
                )
            });

            self.wearers.is_worn(entity, look);
            self.facing.follow(entities, entity);
        }

        let asked = &self.wearers;

        for (_, worn) in self.looks.extract_if(.., |look, _| !asked.wears(look)) {
            world.let_go(worn.parcel);
            self.changes += 1;
        }

        self.written_since.retain(|look| asked.wears(look));
        self.keeps_the_cuts_that_are_worn(entities);

        let coming: BTreeSet<&Look> = self
            .coming
            .iter()
            .filter_map(|coming| coming.need.look())
            .collect();
        let needed: Vec<Look> = self
            .wearers
            .looks()
            .filter(|look| {
                let is_shown_as_written =
                    self.looks.contains_key(*look) && !self.written_since.contains(*look);

                !is_shown_as_written && !coming.contains(look)
            })
            .cloned()
            .collect();

        for look in needed {
            if self.written_since.remove(&look) {
                for (file, _) in look.dress.pictures() {
                    self.dresser.forgets(file);
                }
            }

            self.sends_for(Need::Look(look), world);
        }
    }

    fn keeps_the_cuts_that_are_worn(&mut self, entities: &mut Entities) {
        if !self.pictures_cut.is_empty() {
            let worn: BTreeSet<&PictureCut> = self
                .wearers
                .looks()
                .filter_map(|look| look.breaks.as_ref())
                .collect();

            if self.pictures_cut.keys().any(|cut| !worn.contains(cut)) {
                Arc::make_mut(&mut self.pictures_cut).retain(|cut, _| worn.contains(cut));
            }
        }

        let kept = &entities.resource::<FlatCuttings>().pictures;

        if !Arc::ptr_eq(kept, &self.pictures_cut) {
            entities.resource_mut::<FlatCuttings>().pictures = Arc::clone(&self.pictures_cut);
        }
    }

    fn follows_the_tilemaps(&mut self, entities: &mut Entities, world: &mut World) {
        let asked = tilemaps_shown(entities);

        for (_, gone) in self
            .tilemaps
            .extract_if(.., |entity, _| !asked.contains_key(entity))
        {
            gone.goes(world);
        }

        let mut needs = Vec::new();
        let mut makes_no_sense = Vec::new();

        for (entity, (tilemap, standing)) in &asked {
            let tiled = match self.tilemaps.remove(entity) {
                Some(before) if before.asked == *tilemap => before,

                before => {
                    let is_said_already = before.as_ref().is_some_and(|before| {
                        before.asked.grid == tilemap.grid && before.asked.kinds == tilemap.kinds
                    });

                    if !is_said_already {
                        makes_no_sense.extend(Weave::of(tilemap).err());
                        makes_no_sense.extend(Kinds::of(tilemap).err());
                    }

                    let tiled = Tiled::of(tilemap);

                    match before {
                        Some(before) => tiled.after(before, world),
                        None => tiled,
                    }
                }
            };
            let tiled = self.tilemaps.entry(*entity).or_insert(tiled);

            let Some(map) = tiled.map.clone() else {
                tiled.forgets_what_was_shown(world);

                continue;
            };
            let stands_again = |tiled: &Tiled, beyond: f64| -> Vec<Standing> {
                entities
                    .resource::<Layers>()
                    .again(*entity, standing, || tiled.reach(), beyond)
                    .map(|again| again.of(standing))
                    .collect()
            };
            let placed = stands_again(tiled, PLACED_BEYOND_THE_EDGES);
            let wanted = tiled.window(&placed, &self.seen, PLACED_BEYOND_THE_EDGES);

            tiled.ranks_what_is_seen(&placed, &self.seen);

            let is_held = tiled
                .held
                .as_ref()
                .is_some_and(|held| held.window.holds(&wanted));

            if wanted.is_empty() {
                tiled.forgets_what_was_shown(world);

                continue;
            }

            if is_held || tiled.coming {
                continue;
            }

            let window = tiled.window(
                &stands_again(tiled, HELD_BEYOND_THE_EDGES),
                &self.seen,
                HELD_BEYOND_THE_EDGES,
            );

            tiled.coming = true;
            needs.push(Need::Chunks {
                entity: *entity,
                asked: tilemap.clone(),
                map,
                window,
            });
        }

        for error in makes_no_sense {
            self.says_once(&error);
        }

        for need in needs {
            self.sends_for(need, world);
        }

        self.follows_what_stands_among_tiles(entities);
    }

    fn says_once(&mut self, error: &laurus_scene::Error) {
        if self.said.insert(error.to_string()) {
            tracing::warn!(
                error = error as &dyn std::error::Error,
                "a tilemap says what makes no sense, so it does without"
            );
        }
    }

    fn follows_what_stands_among_tiles(&mut self, entities: &mut Entities) {
        let mut standing = entities
            .query_filtered::<(Entity, &Among, &Standing, Option<&Id>), Without<OutOfSight>>();

        self.among.clear();

        for (entity, among, stands, id) in standing.iter(entities) {
            let map = Id::new(&among.tilemap)
                .and_then(|named| entities.get_resource::<Known>()?.found_from(id, &named))
                .and_then(|map| {
                    let tiled = self.tilemaps.get(&map)?.shown();

                    Some(tiled.among_it(entities.get::<Standing>(map)?, stands.at))
                });

            if let Some(nearer) = map {
                self.among.insert(entity, nearer);
            }
        }
    }

    pub const fn among(&self) -> &EntityHashMap<f64> {
        &self.among
    }

    fn sends_for(&mut self, need: Need, world: &World) {
        let dresser = Arc::clone(&self.dresser);
        let loader = world.loader();

        let sent = Builder::new()
            .name(BRINGS_A_SPRITE.to_owned())
            .spawn({
                let need = match &need {
                    Need::Look(look) => Need::Look(look.clone()),

                    Need::Chunks {
                        entity,
                        asked,
                        map,
                        window,
                    } => Need::Chunks {
                        entity: *entity,
                        asked: asked.clone(),
                        map: Arc::clone(map),
                        window: window.clone(),
                    },
                };

                move || {
                    SOON.do_it(|| {
                        let _brings = span("bring a sprite");

                        dresser.brings(&need, loader)
                    })
                }
            })
            .map_err(|source| Error::NoThreadToReadOn { source });

        match sent {
            Ok(thread) => self.coming.push(Coming { need, thread }),
            Err(error) => self.leaves_out(&need, &error),
        }
    }

    fn leaves_out(&mut self, need: &Need, error: &Error) {
        tracing::error!(
            error = error as &dyn std::error::Error,
            file = need.file(),
            "a sprite or a tilemap is left out"
        );

        self.missing.insert(need.file().to_owned());

        if let Need::Chunks { entity, asked, .. } = need
            && let Some(tiled) = self.tilemaps.get_mut(entity)
        {
            tiled.coming = false;

            if tiled.asked == *asked {
                tiled.map = None;
            }
        }
    }

    fn arrived(&mut self, coming: Coming, world: &mut World) {
        let Coming { need, thread } = coming;

        let brought = thread
            .join()
            .unwrap_or_else(|why| panic::resume_unwind(why));

        if let Err(error) = brought.and_then(|brought| self.take_in(&need, brought, world)) {
            self.leaves_out(&need, &error);
        }
    }

    fn take_in(&mut self, need: &Need, brought: Brought, world: &mut World) -> Result<()> {
        let render = |source| Error::Render { source };

        match (need, brought) {
            (
                Need::Look(look),
                Brought::Look {
                    frames,
                    cut,
                    parcel,
                    proportions,
                    slices,
                    has,
                },
            ) => {
                if self
                    .looks
                    .get(look)
                    .is_some_and(|before| shows_what_is_gone(before.has, has))
                {
                    tracing::warn!(
                        file = look.dress.picture,
                        "a sprite is shown as it was, since what was written again cannot be read"
                    );

                    return Ok(());
                }

                let parcel = world.take_in(parcel).map_err(render)?;
                let (whole, pieces) = cut
                    .into_iter()
                    .map(|frame| (frame.pieces, frame.drawn))
                    .unzip();

                if let Some(cut) = &look.breaks {
                    Arc::make_mut(&mut self.pictures_cut).insert(cut.clone(), whole);
                }

                if !look.pivot_of.is_empty()
                    && slices.named(&look.pivot_of).is_none()
                    && self
                        .unknown_slices
                        .insert((look.dress.picture.clone(), look.pivot_of.clone()))
                {
                    tracing::warn!(
                        file = look.dress.picture,
                        slice = look.pivot_of,
                        "a sprite stands on the pivot of a slice its picture does not have, so its pivot shares hold"
                    );
                }

                let worn = Worn {
                    frames,
                    pieces,
                    parcel,
                    proportions,
                    slices,
                    has,
                };

                if let Some(before) = self.looks.insert(look.clone(), worn) {
                    world.let_go(before.parcel);
                }

                self.changes += 1;
            }

            (
                Need::Chunks {
                    entity,
                    asked,
                    map,
                    window,
                },
                Brought::Chunks {
                    chunks,
                    past_the_set,
                    turned_in_vain,
                    parcel,
                },
            ) => {
                let Some(tiled) = self.tilemaps.get_mut(entity) else {
                    return Ok(());
                };
                let parcel = world.take_in(parcel).map_err(render)?;

                if !past_the_set.is_empty() && tiled.held.is_none() {
                    tracing::warn!(
                        tileset = asked.tileset,
                        tiles = ?past_the_set,
                        "a tilemap names tiles its tileset does not have; they are left empty"
                    );
                }

                if !turned_in_vain.is_empty()
                    && self
                        .said
                        .insert(format!("{} turned on {}", asked.tileset, asked.grid))
                {
                    tracing::warn!(
                        tileset = asked.tileset,
                        grid = asked.grid,
                        tiles = ?turned_in_vain,
                        "only square tiles are turned, so those turned on another grid lie as they are"
                    );
                }

                tiled.coming = false;

                tiled.arrived(
                    (asked, map),
                    Held {
                        window: window.clone(),
                        parcel,
                        chunks,
                    },
                    world,
                );
            }

            (Need::Look(_), Brought::Chunks { .. })
            | (Need::Chunks { .. }, Brought::Look { .. }) => {}
        }

        Ok(())
    }

    pub fn sprite_stood(
        &self,
        entity: Entity,
        (sprite, asunder): (&Sprite, Option<Asunder>),
        stands: (&Standing, &Layers),
    ) -> Vec<Placing> {
        self.stood_as(
            entity,
            (sprite, asunder),
            &Look::of(sprite, asunder),
            stands,
        )
    }

    pub fn sprite_turned(
        &self,
        entity: Entity,
        (sprite, asunder): (&Sprite, Option<Asunder>),
        stands: (&Standing, &Layers),
    ) -> Vec<Placing> {
        self.wearers
            .worn_by(entity)
            .map(|look| self.stood_as(entity, (sprite, asunder), look, stands))
            .unwrap_or_default()
    }

    fn stood_as(
        &self,
        entity: Entity,
        (sprite, asunder): (&Sprite, Option<Asunder>),
        look: &Look,
        (standing, layers): (&Standing, &Layers),
    ) -> Vec<Placing> {
        let reach = || self.reach_of_the(sprite, asunder);
        let Some(placing) = self.sprite_placing(entity, (sprite, asunder), look, standing) else {
            return Vec::new();
        };

        layers
            .again(entity, standing, reach, PLACED_BEYOND_THE_EDGES)
            .map(|again| Placing {
                whose: whose(entity, again.number),
                at: placing.at + again.by,
                ..placing.clone()
            })
            .collect()
    }

    fn sprite_placing(
        &self,
        entity: Entity,
        (sprite, asunder): (&Sprite, Option<Asunder>),
        look: &Look,
        standing: &Standing,
    ) -> Option<Placing> {
        let worn = self.looks.get(look)?;

        let (mesh, (at, turned)) = match asunder.and_then(Asunder::piece) {
            Some(number) => (
                worn.piece(sprite.frame, number)?.mesh,
                (layered(standing.at, sprite.layer), standing.turned),
            ),

            None => {
                let quad = quad_of(sprite, worn.proportions, &worn.slices, sprite.frame);
                let placed = match self.facing.turned_of(entity) {
                    Some(turned) => sprite_placed_toward(
                        sprite,
                        quad,
                        &Standing {
                            turned,
                            ..*standing
                        },
                        turned.z_axis.normalize_or(Vec3::Z).as_dvec3(),
                    ),

                    None => sprite_placed(sprite, quad, standing),
                };

                (*worn.frames.get(sprite.frame as usize)?, placed)
            }
        };

        Some(Placing {
            whose: whose(entity, 0),
            mesh,
            turned,
            at,
            pose: None,
            stillness: Stillness::Moves,
        })
    }

    pub fn tilemap_stood_again(
        &self,
        entity: Entity,
        (standing, layers): (&Standing, &Layers),
        seconds: f64,
    ) -> Vec<(u32, Vec<Placing>)> {
        let Some(tiled) = self.tilemaps.get(&entity).map(Tiled::shown) else {
            return Vec::new();
        };

        layers
            .again(entity, standing, || tiled.reach(), PLACED_BEYOND_THE_EDGES)
            .map(|again| {
                let stood = self.tilemap_stood(entity, &again.of(standing), seconds);

                (again.number, stood)
            })
            .collect()
    }

    fn tilemap_stood(&self, entity: Entity, standing: &Standing, seconds: f64) -> Vec<Placing> {
        let Some(tiled) = self.tilemaps.get(&entity).map(Tiled::shown) else {
            return Vec::new();
        };
        let Some((held, map)) = tiled.held.as_ref().zip(tiled.map.as_deref()) else {
            return Vec::new();
        };

        let turned_by: Vec<usize> = map
            .cycles
            .iter()
            .map(|cycle| cycle.turned_by(seconds))
            .collect();
        let seen = tiled
            .window(
                slice::from_ref(standing),
                &self.seen,
                PLACED_BEYOND_THE_EDGES,
            )
            .each()
            .filter(|chunk| held.window.has(*chunk))
            .collect::<Vec<_>>();
        let [wide, _] = tiled::chunks_of(&map.tiles);

        seen.into_iter()
            .filter_map(|chunk| held.chunks.get(&chunk).map(|held| (chunk, held)))
            .flat_map(|(chunk, held)| held.iter().map(move |held| (chunk, held)))
            .flat_map(|(chunk, held)| {
                let still = held.still.map(|mesh| (0, mesh));
                let turning = held.turning.iter().filter_map(|(cycle, frames)| {
                    frames[turned_by[*cycle]].map(|mesh| (*cycle as u32 + 1, mesh))
                });

                still
                    .into_iter()
                    .chain(turning)
                    .map(move |(layer, mesh)| (chunk, held.rank, layer, mesh))
            })
            .map(|(chunk, rank, layer, Mesh { mesh, first })| {
                let [across, down] = chunk;

                let numbered = if rank.is_some() {
                    first
                } else {
                    layer << BITS_OF_WHERE_A_CHUNK_IS | (down * wide + across)
                };
                let stands = tiled.woven.as_ref().map_or_else(
                    || standing.point(chunk_at(tiled.asked.metres, chunk)),
                    |woven| woven.chunk_stood(standing, chunk),
                );

                Placing {
                    whose: whose(entity, numbered),
                    mesh,
                    turned: standing.turned,
                    at: layered(stands, tiled.asked.layer) + DVec3::Z * tiled.nearer_by(rank),
                    pose: None,
                    stillness: Stillness::Moves,
                }
            })
            .collect()
    }

    pub fn turns_what_faces(
        &mut self,
        entities: &Entities,
        is_flat: bool,
        eyes: &[(Looker, DVec3)],
    ) -> Vec<Entity> {
        self.facing.turn(entities, is_flat, eyes)
    }

    pub fn has_nothing_that_faces(&self) -> bool {
        self.facing.is_of_nothing()
    }

    pub fn seen_standing(&self, entity: Entity, standing: Standing) -> Standing {
        self.facing.standing_of(entity, standing)
    }

    pub fn reach_of(&self, entities: &Entities, entity: Entity) -> Option<[Vec3; 2]> {
        if let Some(sprite) = entities.get::<Sprite>(entity) {
            let sprite = as_meant(entities, entity, sprite);

            return self.reach_of_the(&sprite, Asunder::of(entities, entity));
        }

        self.tilemaps.get(&entity)?.reach()
    }

    fn reach_of_the(&self, sprite: &Sprite, asunder: Option<Asunder>) -> Option<[Vec3; 2]> {
        let worn = self.looks.get(&Look::of(sprite, asunder));

        if let Some(number) = asunder.and_then(Asunder::piece) {
            return Some(worn?.piece(sprite.frame, number)?.reach);
        }

        let proportions = worn.map_or(1.0, |worn| worn.proportions);
        let none = Slices::default();
        let slices = worn.map_or(&none, |worn| &*worn.slices);

        Some(reach_of_a_sprite(quad_of(
            sprite,
            proportions,
            slices,
            sprite.frame,
        )))
    }
}

impl Drop for Sprites {
    fn drop(&mut self) {
        self.wanted.give_up();

        for coming in self.coming.drain(..) {
            coming.thread.join().ok();
        }
    }
}
