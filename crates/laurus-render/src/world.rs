mod coded;
mod held;
mod outfits;
mod shapes;
mod uncommon;

use std::{
    collections::{BTreeMap, BTreeSet},
    iter, mem,
    num::NonZeroU64,
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
};

use glam::{Vec2, Vec3};
pub use laurus_color::ColoursIn;
use laurus_color::{Expects, GradingTable, Primaries};
use laurus_core::{
    BYTES_OF_A_CORNER, BYTES_OF_A_HOLD, Besides, Coding, Edge, Edges, Filter, Grid, Hierarchy,
    MOST_SETS_BESIDE, Morph, Sampling, Sets,
    river::rapids::Whitened,
    sea::{coast::Coast, shore::Shore},
};
use laurus_platform::Size;
use laurus_vk::{Bottom, Bottoms, Device, Heap, Ledger, Load, Pace, Pixels, Placed, Room, Texture};
use parking_lot::Mutex;

use self::{
    coded::{Holing, row_of, words_of},
    outfits::Outfit,
    uncommon::{Rows, UncommonRows},
};
pub use self::{
    coded::{MOST_WORDS_OF_VALUES, PictureHolds, Reworded, Value, Works},
    outfits::{Fitted, Lent, OutfitId},
    shapes::{Shaped, StoredShape, StreamedShape},
    uncommon::{Coat, Grain, Seeping, Sheen},
};
pub(crate) use self::{
    shapes::{ShapeSource, Watching, bytes_of as bytes_of_meshes},
    uncommon::Uncommon,
};
use crate::{
    bodies::{Held, Reach},
    clustered::Clustered,
    coded::{CodeId, Codes, Holes, Joint},
    crowd::{Bed, BedId, Sprig, Written},
    error::{Error, Result},
    fitting::{Fitting, WHOLE, levels_shed, size_after},
    glowing::{Glowing, Shining},
    gpu::Gpu,
    grading::{Laid, TableId},
    ground::{Ground, Look},
    projector::Projected,
    scene::Pattern,
    shaders,
    streaming::{Source, Streamed, Streams},
    swell::{NO_SHORE, bytes_of_a_coast, bytes_of_a_reach, bytes_of_a_shore, lattice_of, steps_of},
};

const SECONDS_ARE_WRAPPED_AT: f64 = 65536.0;
const BYTES_STAGED_AT_ONCE: u64 = 256 << 20;
const TRIANGLES_BUILT_A_FRAME: NonZeroU64 = NonZeroU64::new(1 << 17).unwrap();
const FEWEST_MATERIALS: usize = 256;
const IS_WHITENED: u32 = 1 << 31;
pub(crate) const AT_A_WORD: u64 = 4;
pub(crate) const AT_A_CORNER: u64 = AT_A_WORD;

pub const NO_TEXTURE: u32 = u32::MAX;

const SPECULAR_AND_GLOSS: u32 = 1;
const ROUGHNESS_IN_GREEN: u32 = 2;
const CUT_BELOW: u32 = 4;
const CUT_BY_CHANCE: u32 = 8;
const CUT_BY_CODE: u32 = 1 << 27;
const IN_BT709: u32 = 16;
const IN_DISPLAY_P3: u32 = 32;
const STEPS_OF_THE_SHORTER_SIDE: u32 = 0x7fff;
const IS_WIDER_THAN_TALL: u32 = 0x8000;
const COLOURS_IN_FROM: u32 = 16;
const SOLID: u32 = 64;
const GROUND: u32 = 128;
const WAVES: u32 = 256;
const REFLECTS_IN_COLOUR: u32 = 512;
const RUNS: u32 = 1 << 25;
const SETS_FROM: u32 = 10;
const SAMPLING_FROM: u32 = 27;
const BITS_OF_THE_SLOT: u32 = 0xffff;
const BITS_OF_THE_SAMPLING: u32 = u32::MAX << SAMPLING_FROM;
const NOTHING_BESIDE: u32 = u32::MAX;
const NO_CLUSTERS: u32 = u32::MAX;
const DRAWN_BY_THE_FIRST: u32 = u32::MAX - 1;

pub const INDEX_OF_GLASS: f32 = 1.5;
const LEAST_INDEX: f32 = 1.0;
const MOST_INDEX: f32 = 4.0;
const LEAST_LEFT: f64 = 1e-4;
const LEAST_METRES: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TextureId {
    index: u32,
    sampling: Sampling,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MaterialId(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MeshId(u32);

#[cfg(test)]
impl MaterialId {
    pub(crate) const fn first() -> Self {
        Self(0)
    }
}

#[cfg(test)]
impl MeshId {
    pub(crate) const fn numbered(number: u32) -> Self {
        Self(number)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Texels<'a> {
    pub coding: Coding,
    pub size: Size,
    pub levels: &'a [Vec<u8>],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Textured<T> {
    pub factor: T,
    pub texture: Option<TextureId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoughnessIn {
    Red,
    Green,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Finish {
    MetalAndRoughness {
        metalness: f32,
        roughness: f32,
        texture: Option<(TextureId, RoughnessIn)>,
    },
    SpecularAndGloss {
        specular: Vec3,
        gloss: f32,
        texture: Option<TextureId>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cut {
    Nothing,
    Below(f32),
    ByChance,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Inside {
    Nothing,
    Filled { left: Vec3, after_metres: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reflects {
    pub strength: Textured<f32>,
    pub colour: Textured<Vec3>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tiling {
    pub times: Vec2,
    pub moved: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub colour: Textured<[f32; 4]>,
    pub finish: Finish,
    pub nits: Textured<Vec3>,
    pub relief: Textured<f32>,
    pub cut: Cut,
    pub transmission: f32,
    pub index: f32,
    pub inside: Inside,
    pub lets_through: f32,
    pub waves: f32,
    pub runs: Option<f32>,
    pub colours_in: ColoursIn,
    pub reflects: Reflects,
    pub sets: Sets,
    pub occlusion: Textured<f32>,
    pub laid: Tiling,
    pub sheen: Option<Sheen>,
    pub seeps: Option<Seeping>,
    pub coat: Option<Coat>,
    pub grain: Option<Grain>,
}

#[derive(Clone, Copy, Debug)]
pub struct Shape<'a> {
    pub grid: Grid,
    pub corners: &'a [u8],
    pub indices: &'a [u32],
    pub material: MaterialId,
    pub holds: &'a [u8],
    pub besides: Besides<&'a [u8]>,
    pub morphs: &'a [Morph],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Part {
    pub corners: u32,
    pub indices: u32,
}

pub(crate) enum Raster {
    Alone,
    ForAll(Clustered),
    ByTheFirst,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Holdings {
    pub meshes: u32,
    pub triangles: u64,
    pub materials: u32,
}

pub(crate) struct Mesh {
    pub grid: Grid,
    pub over: Reach,
    pub corners: Placed,
    pub indices: Placed,
    pub first_triangle: u32,
    pub count: u32,
    pub bottom: Bottom,
    pub is_opaque: bool,
    pub held: Option<Held>,
    pub besides: Option<Placed>,
    pub material: u32,
    pub shore: u32,
    pub glowing: Option<Glowing>,
    pub raster: Raster,
    pub asks_for: Option<u32>,
    pub shaped_at: u64,
}

impl Mesh {
    fn bytes(&self) -> u64 {
        let placed = [
            Some(&self.corners),
            Some(&self.indices),
            self.besides.as_ref(),
        ]
        .into_iter()
        .flatten()
        .map(Placed::bytes)
        .sum::<u64>();

        placed + self.bottom.bytes()
    }
}

#[derive(Default)]
pub(crate) struct Numbers {
    meshes: AtomicU32,
    beds: AtomicU32,
    materials: Mutex<Free>,
}

#[derive(Default)]
struct Free {
    given_back: Vec<u32>,
    untouched: u32,
}

struct MaterialNumber {
    number: u32,
    of: Arc<Numbers>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stranded {
    Left,
    Moved,
}

struct ValueRow {
    numbered: MaterialNumber,
    pictures: u64,
}

struct CodedMaterial {
    code: CodeId,
    rows: Vec<ValueRow>,
}

struct Contents {
    grounds: Vec<Placed>,
    meshes: Vec<u32>,
    beds: Vec<u32>,
    tables: Vec<TableId>,
    materials: Vec<MaterialNumber>,
    textures: Vec<Texture>,
    streams: Vec<u32>,
    outfits: BTreeMap<u32, Outfit>,
    coded: BTreeMap<u32, CodedMaterial>,
    uncommon: UncommonRows,
}

pub(crate) struct Exchange {
    pub parcel: u32,
    pub texture: u32,
    pub with: Option<Texture>,
    pub faded: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParcelId(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkyPicture {
    parcel: ParcelId,
    seen: TextureId,
    from_afar: TextureId,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThrownPicture {
    parcel: ParcelId,
    texture: TextureId,
    pub(crate) colours_in: ColoursIn,
    pub(crate) size: Size,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Throws {
    pub ahead: f32,
    pub radius: f32,
    pub within: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LampProfile {
    parcel: ParcelId,
    texture: TextureId,
    pub(crate) throws: Throws,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LampWords {
    pub picture: u32,
    pub profile: u32,
    pub laid: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SkyWords {
    pub seen: u32,
    pub from_afar: u32,
}

#[derive(Clone)]
pub(crate) struct Stock {
    numbers: Arc<Numbers>,
    changes: u64,
    redressed: u64,
}

pub struct World {
    pub(crate) heap: Heap,
    pub(crate) table: Ledger,
    pub(crate) device: Device,
    pub(crate) streams: Streams,
    pub(crate) numbers: Arc<Numbers>,
    pub(crate) pace: Arc<Pace>,
    changes: u64,
    redressed: u64,
    reshaped: u64,
    holing: Holing,
    bottoms: Bottoms,
    meshes: Vec<Option<Box<Mesh>>>,
    beds: Vec<Option<Bed>>,
    tables: BTreeMap<TableId, (ParcelId, Laid)>,
    stand_ins: BTreeMap<TableId, TableId>,
    materials: Vec<shaders::Material>,
    parcels: BTreeMap<u32, Contents>,
    faded: BTreeMap<(u32, u32), u32>,
    taken_in: u32,
    outfits: u32,
    codes: Codes,
    seconds: f64,
}

#[must_use]
pub struct Loader {
    device: Device,
    heap: Heap,
    numbers: Arc<Numbers>,
    pace: Option<Arc<Pace>>,
    load: Load,
    staged: u64,
    finest: u64,
    fitting: Option<Fitting>,
    textures: Vec<Texture>,
    streamed: Vec<Source>,
    shapes: Vec<ShapeSource>,
    materials: Vec<(MaterialNumber, shaders::Material)>,
    coded: Vec<(u32, CodedMaterial, Vec<shaders::Material>)>,
    uncommon: UncommonRows,
    uncommon_rows: Vec<(u32, shaders::Material)>,
    grounds: Vec<Placed>,
    meshes: Vec<(u32, Mesh)>,
    beds: Vec<(u32, Bed)>,
    tables: Vec<(TableId, Laid)>,
}

#[must_use]
pub struct Parcel {
    numbers: Arc<Numbers>,
    finest: u64,
    textures: Vec<Texture>,
    streamed: Vec<Source>,
    shapes: Vec<ShapeSource>,
    materials: Vec<(MaterialNumber, shaders::Material)>,
    coded: Vec<(u32, CodedMaterial, Vec<shaders::Material>)>,
    uncommon: UncommonRows,
    uncommon_rows: Vec<(u32, shaders::Material)>,
    grounds: Vec<Placed>,
    meshes: Vec<(u32, Mesh)>,
    beds: Vec<(u32, Bed)>,
    tables: Vec<(TableId, Laid)>,
}

impl Stock {
    pub fn is_of_the_same_world(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.numbers, &other.numbers)
    }

    pub fn is_dressed_alike(&self, other: &Self) -> bool {
        self.redressed == other.redressed && self.is_of_the_same_world(other)
    }
}

impl PartialEq for Stock {
    fn eq(&self, other: &Self) -> bool {
        self.changes == other.changes && self.is_of_the_same_world(other)
    }
}

impl Numbers {
    fn mesh(&self) -> u32 {
        self.meshes.fetch_add(1, Ordering::Relaxed)
    }

    fn bed(&self) -> u32 {
        self.beds.fetch_add(1, Ordering::Relaxed)
    }

    fn material(self: &Arc<Self>) -> MaterialNumber {
        let mut free = self.materials.lock();

        let number = free.given_back.pop().unwrap_or_else(|| {
            free.untouched += 1;

            free.untouched - 1
        });

        MaterialNumber {
            number,
            of: Arc::clone(self),
        }
    }
}

impl Contents {
    fn rows_beside_materials(&self) -> impl Iterator<Item = &ValueRow> {
        let worn_over = self.outfits.values().map(|outfit| &outfit.uncommon);

        self.coded.values().flat_map(|coded| &coded.rows).chain(
            iter::once(&self.uncommon)
                .chain(worn_over)
                .flat_map(UncommonRows::rows),
        )
    }

    fn shows_what_is_uncommon(&self) -> Uncommon {
        let worn_over = self.outfits.values().map(|outfit| outfit.uncommon.shows());
        let by_codes = self.coded.values().map(|coded| Uncommon {
            sheens: coded.code.code().sheens(),
            seeps: coded.code.code().seeps(),
            polished: coded.code.code().coats() || coded.code.code().grains(),
        });

        iter::once(self.uncommon.shows())
            .chain(worn_over)
            .chain(by_codes)
            .fold(Uncommon::default(), Uncommon::and)
    }
}

impl Drop for MaterialNumber {
    fn drop(&mut self) {
        self.of.materials.lock().given_back.push(self.number);
    }
}

impl TextureId {
    pub const fn past_its_edges(self, edges: Edges) -> Self {
        Self {
            sampling: Sampling {
                edges,
                filter: self.sampling.filter,
            },
            ..self
        }
    }

    pub const fn filtered(self, filter: Filter) -> Self {
        Self {
            sampling: Sampling {
                edges: self.sampling.edges,
                filter,
            },
            ..self
        }
    }
}

impl Tiling {
    pub const AS_THE_CORNERS_SAY: Self = Self {
        times: Vec2::ONE,
        moved: Vec2::ZERO,
    };

    fn written(self) -> [f32; 4] {
        let Self { times, moved } = self;

        [times.x, times.y, moved.x, moved.y]
    }
}

impl Reflects {
    pub const AS_ITS_INDEX_SAYS: Self = Self {
        strength: Textured {
            factor: 1.0,
            texture: None,
        },
        colour: Textured {
            factor: Vec3::ONE,
            texture: None,
        },
    };
}

impl Mesh {
    pub fn first_index(&self) -> u32 {
        (self.indices.offset() / AT_A_WORD) as u32 + self.first_triangle * 3
    }

    pub fn clusters_word(&self) -> u32 {
        match &self.raster {
            Raster::Alone => NO_CLUSTERS,
            Raster::ForAll(clustered) => (clustered.placed.offset() / AT_A_WORD) as u32,
            Raster::ByTheFirst => DRAWN_BY_THE_FIRST,
        }
    }

    pub const fn clustered(&self) -> Option<&Clustered> {
        match &self.raster {
            Raster::ForAll(clustered) => Some(clustered),
            Raster::Alone | Raster::ByTheFirst => None,
        }
    }

    pub fn beside(&self) -> u32 {
        self.besides.as_ref().map_or(NOTHING_BESIDE, |placed| {
            (placed.offset() / AT_A_WORD) as u32
        })
    }
}

impl Default for Material {
    fn default() -> Self {
        Self {
            colour: Textured {
                factor: [1.0; 4],
                texture: None,
            },
            finish: Finish::MetalAndRoughness {
                metalness: 0.0,
                roughness: 1.0,
                texture: None,
            },
            nits: Textured {
                factor: Vec3::ZERO,
                texture: None,
            },
            relief: Textured {
                factor: 1.0,
                texture: None,
            },
            cut: Cut::Nothing,
            transmission: 0.0,
            index: INDEX_OF_GLASS,
            inside: Inside::Nothing,
            lets_through: 0.0,
            waves: 0.0,
            runs: None,
            colours_in: ColoursIn::Working,
            reflects: Reflects::AS_ITS_INDEX_SAYS,
            sets: Sets::THE_CORNERS_OWN,
            occlusion: Textured {
                factor: 1.0,
                texture: None,
            },
            laid: Tiling::AS_THE_CORNERS_SAY,
            sheen: None,
            seeps: None,
            coat: None,
            grain: None,
        }
    }
}

fn cover_all(parts: &[Part], shape: &Shape<'_>) -> bool {
    let summed = |of: fn(&Part) -> u32| parts.iter().map(|part| of(part) as usize).sum::<usize>();

    parts.iter().all(|part| part.indices.is_multiple_of(3))
        && summed(|part| part.indices) == shape.indices.len()
        && summed(|part| part.corners) == shape.corners.len() / BYTES_OF_A_CORNER
}

fn of_the_corners(corners: &[u8], first: usize, count: u32) -> &[u8] {
    &corners[first * BYTES_OF_A_CORNER..][..count as usize * BYTES_OF_A_CORNER]
}

fn of_the_holds(holds: &[u8], first: usize, count: u32) -> &[u8] {
    if holds.is_empty() {
        holds
    } else {
        &holds[first * BYTES_OF_A_HOLD..][..count as usize * BYTES_OF_A_HOLD]
    }
}

fn brightest_of(colour: [f32; 3]) -> f32 {
    colour[0].max(colour[1]).max(colour[2])
}

fn slot_among(textures: &[Texture], texture: Option<TextureId>) -> Result<u32> {
    texture.map_or(Ok(NO_TEXTURE), |TextureId { index, sampling }| {
        textures
            .get(index as usize)
            .map(|texture| texture.slot() | u32::from(sampling.number()) << SAMPLING_FROM)
            .ok_or(Error::NotOfThisWorld { index })
    })
}

fn reflected_by(index: f32) -> f32 {
    let index = if index.is_finite() {
        index.clamp(LEAST_INDEX, MOST_INDEX)
    } else {
        INDEX_OF_GLASS
    };
    let root = (index - 1.0) / (index + 1.0);

    root * root
}

struct Reflected {
    alike: f32,
    in_colour: Option<Vec3>,
}

fn reflected_as(material: &Material) -> Reflected {
    let by_index = reflected_by(material.index);

    if material.transmission > 0.0 {
        return Reflected {
            alike: by_index,
            in_colour: None,
        };
    }

    let Reflects { strength, colour } = material.reflects;
    let reflected = colour.factor.max(Vec3::ZERO) * by_index;

    let is_alike = strength.texture.is_none()
        && colour.texture.is_none()
        && colour.factor == Vec3::splat(colour.factor.x);

    Reflected {
        alike: reflected.x.min(1.0) * strength.factor,
        in_colour: (!is_alike).then_some(reflected),
    }
}

fn of_the_sets(sets: Sets) -> u32 {
    Sets::of_each(sets.each().map(|set| set.min(MOST_SETS_BESIDE))).in_bits() << SETS_FROM
}

fn absorbed_by(left: Vec3, after_metres: f32, colours_in: ColoursIn) -> [f32; 3] {
    let after = f64::from(after_metres);

    if after.is_nan() || after <= 0.0 {
        return [0.0; 3];
    }

    let left = left.to_array().map(f64::from);
    let working = match colours_in {
        ColoursIn::Working => None,
        ColoursIn::Bt709 => Primaries::BT709.to(Primaries::WORKING),
        ColoursIn::DisplayP3 => Primaries::DISPLAY_P3.to(Primaries::WORKING),
    }
    .map_or(left, |matrix| matrix * left);

    working.map(|part| (-part.clamp(LEAST_LEFT, 1.0).ln() / after.max(LEAST_METRES)) as f32)
}

const fn word_of_the_colours(colours_in: ColoursIn) -> u32 {
    match colours_in {
        ColoursIn::Working => 0,
        ColoursIn::Bt709 => IN_BT709,
        ColoursIn::DisplayP3 => IN_DISPLAY_P3,
    }
}

fn laid_as(Size { width, height }: Size, colours_in: ColoursIn) -> u32 {
    let shorter = width.min(height).max(1) as f32 / width.max(height).max(1) as f32;
    let is_wider = if width > height {
        IS_WIDER_THAN_TALL
    } else {
        0
    };

    (shorter * STEPS_OF_THE_SHORTER_SIDE as f32).round() as u32
        | is_wider
        | word_of_the_colours(colours_in) << COLOURS_IN_FROM
}

fn written(material: &Material, textures: &[Texture]) -> Result<shaders::Material> {
    let slot = |texture| slot_among(textures, texture);

    let (of_the_finish, surface, gloss, surface_texture) = match material.finish {
        Finish::MetalAndRoughness {
            metalness,
            roughness,
            texture,
        } => (
            match texture {
                Some((_, RoughnessIn::Green)) => ROUGHNESS_IN_GREEN,
                _ => 0,
            },
            [metalness, roughness, material.reflects.strength.factor],
            0.0,
            slot(texture.map(|(texture, _)| texture))?,
        ),

        Finish::SpecularAndGloss {
            specular,
            gloss,
            texture,
        } => (
            SPECULAR_AND_GLOSS,
            specular.to_array(),
            gloss,
            slot(texture)?,
        ),
    };
    let (of_the_cut, cut_below) = match material.cut {
        Cut::Nothing => (0, 0.0),
        Cut::Below(alpha) => (CUT_BELOW, alpha),
        Cut::ByChance => (CUT_BY_CHANCE, 0.0),
    };
    let Reflected { alike, in_colour } = reflected_as(material);
    let of_what_is_reflected = in_colour.map_or(0, |_| REFLECTS_IN_COLOUR);

    let of_the_colours = word_of_the_colours(material.colours_in);

    let (of_the_inside, absorbed) = match material.inside {
        Inside::Filled { left, after_metres } if material.transmission > 0.0 => {
            (SOLID, absorbed_by(left, after_metres, material.colours_in))
        }

        _ => (0, [0.0; 3]),
    };
    let is_waving = material.waves > 0.0 || material.runs.is_some();
    let of_the_run = material.runs.map_or(0, |_| RUNS);
    let (of_the_waves, relief) = if is_waving {
        (WAVES, material.waves)
    } else {
        (0, material.relief.factor)
    };

    Ok(shaders::Material {
        colour: material.colour.factor,
        surface,
        gloss,
        glow: material.nits.factor.to_array(),
        relief,
        cut_below,
        transmission: material.transmission,
        colour_texture: slot(material.colour.texture)?,
        surface_texture,
        glow_texture: slot(material.nits.texture)?,
        relief_texture: slot(material.relief.texture)?,
        flags: of_the_finish
            | of_the_cut
            | of_the_colours
            | of_the_inside
            | of_the_waves
            | of_the_run
            | of_what_is_reflected
            | of_the_sets(material.sets),
        ground: match material.runs {
            Some(metres_a_second) => steps_of(metres_a_second),
            None if is_waving => NO_SHORE,
            None => 0,
        },
        absorbed,
        reflects: alike,
        reflected: in_colour.unwrap_or_default().to_array(),
        strength_texture: slot(material.reflects.strength.texture)?,
        reflected_texture: slot(material.reflects.colour.texture)?,
        occlusion_texture: slot(material.occlusion.texture)?,
        occlusion: material.occlusion.factor,
        laid: material.laid.written(),
        lets_through: if material.transmission > 0.0 {
            0.0
        } else {
            material.lets_through.clamp(0.0, 1.0)
        },
    })
}

const fn is_waved(material: &shaders::Material) -> bool {
    material.flags & WAVES != 0
}

const fn is_a_pane(material: &shaders::Material) -> bool {
    material.transmission > 0.0 && material.flags & SOLID == 0
}

const fn runs(material: &shaders::Material) -> bool {
    material.flags & RUNS != 0
}

const fn is_cut(material: &shaders::Material) -> bool {
    material.flags & (CUT_BELOW | CUT_BY_CHANCE) != 0
}

fn casts_as(material: &shaders::Material) -> (Option<[u32; 10]>, Option<[u32; 8]>) {
    let holes = is_cut(material).then(|| {
        let [across, down, right, below] = material.laid.map(f32::to_bits);

        [
            material.flags & (CUT_BELOW | CUT_BY_CHANCE | CUT_BY_CODE),
            material.cut_below.to_bits(),
            material.colour[3].to_bits(),
            material.colour_texture & (BITS_OF_THE_SLOT | BITS_OF_THE_SAMPLING),
            across,
            down,
            right,
            below,
        ]
    });

    let stains = (material.transmission > 0.0).then(|| {
        let [red, green, blue, _] = material.colour.map(f32::to_bits);
        let [taken_red, taken_green, taken_blue] = material.absorbed.map(f32::to_bits);

        [
            material.flags & (WAVES | SOLID | SPECULAR_AND_GLOSS),
            material.transmission.to_bits(),
            red,
            green,
            blue,
            taken_red,
            taken_green,
            taken_blue,
            material.reflects.to_bits(),
            material.surface[1].to_bits(),
        ]
    });

    (stains, holes)
}

fn bytes_of(materials: &[shaders::Material]) -> Vec<u8> {
    materials
        .iter()
        .flat_map(shaders::Material::bytes)
        .collect()
}

fn table_of(device: &Device, materials: &[shaders::Material]) -> Result<Ledger> {
    let mut table = materials.to_vec();

    table.resize(
        materials
            .len()
            .max(FEWEST_MATERIALS)
            .next_multiple_of(FEWEST_MATERIALS),
        shaders::Material::ZEROED,
    );

    Ok(Ledger::of(device, &bytes_of(&table))?)
}

fn paced(device: &Device, pace: Option<&Arc<Pace>>) -> Load {
    let load = Load::new(device);

    match pace {
        Some(pace) => load.builds_at_the_pace_of(pace),
        None => load,
    }
}

fn runs_that_differ(now: &[shaders::Material], before: &[shaders::Material]) -> Vec<Range<usize>> {
    let mut runs: Vec<Range<usize>> = Vec::new();

    for number in (0..now.len()).filter(|number| {
        before
            .get(*number)
            .is_none_or(|before| before.bytes() != now[*number].bytes())
    }) {
        match runs.last_mut() {
            Some(run) if run.end == number => run.end += 1,
            _ => runs.push(number..number + 1),
        }
    }

    runs
}

impl Shape<'_> {
    const fn deforms(&self) -> bool {
        !self.holds.is_empty() || !self.morphs.is_empty()
    }
}

impl Loader {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();

        Ok(Self::into(
            device,
            &Heap::new(device)?,
            &Arc::default(),
            None,
        ))
    }

    pub(crate) fn into(
        device: &Device,
        heap: &Heap,
        numbers: &Arc<Numbers>,
        pace: Option<&Arc<Pace>>,
    ) -> Self {
        Self {
            heap: heap.clone(),
            numbers: Arc::clone(numbers),
            load: paced(device, pace),
            pace: pace.map(Arc::clone),
            staged: 0,
            finest: WHOLE,
            fitting: None,
            textures: Vec::new(),
            streamed: Vec::new(),
            shapes: Vec::new(),
            materials: Vec::new(),
            coded: Vec::new(),
            uncommon: UncommonRows::default(),
            uncommon_rows: Vec::new(),
            grounds: Vec::new(),
            meshes: Vec::new(),
            beds: Vec::new(),
            tables: Vec::new(),
            device: device.clone(),
        }
    }

    pub fn another(&self) -> Self {
        Self {
            fitting: self.fitting.clone(),
            ..Self::into(&self.device, &self.heap, &self.numbers, self.pace.as_ref())
        }
    }

    pub(crate) fn puts_up(&mut self, pixels: &[Pixels<'_>]) -> Result<Vec<Texture>> {
        Ok(self.load.textures(pixels)?)
    }

    pub(crate) fn lands(&mut self) -> Result<()> {
        let another = paced(&self.device, self.pace.as_ref());

        mem::replace(&mut self.load, another).finish()?;

        Ok(())
    }

    fn staging(&mut self, bytes: u64) -> Result<()> {
        if self.staged > 0 && self.staged + bytes > BYTES_STAGED_AT_ONCE {
            self.lands()?;
            self.staged = 0;
        }

        self.staged += bytes;

        Ok(())
    }

    pub fn makes_do_with_the_room_there_is(&mut self, textures: &[u64], beside_them: u64) -> u64 {
        if let Some(fitting) = &self.fitting {
            self.finest = fitting.finest(textures, beside_them);
        }

        self.finest
    }

    pub fn longest_side_of_a_texture(&self) -> u32 {
        self.device.longest_side_of_a_texture()
    }

    pub const fn keeps_no_texture_over(&mut self, bytes: u64) {
        self.finest = bytes;
    }

    pub fn texture(&mut self, texels: &Texels<'_>) -> Result<TextureId> {
        Ok(self.textures(&[*texels])?[0])
    }

    pub fn textures(&mut self, texels: &[Texels<'_>]) -> Result<Vec<TextureId>> {
        self.textures_no_finer_than(texels, self.finest)
    }

    pub fn streamed(&mut self, streamed: &[Streamed<'_>]) -> Result<Vec<TextureId>> {
        let tails: Vec<Texels<'_>> = streamed.iter().map(|one| one.tail).collect();

        if let Some(one) = streamed
            .iter()
            .find(|one| size_after(one.size, one.left_out) != one.tail.size)
        {
            return Err(Error::NotTheTailOfIt {
                size: one.size,
                left_out: one.left_out,
                tail: one.tail.size,
            });
        }

        let ids = self.textures_no_finer_than(&tails, WHOLE)?;

        self.streamed.extend(
            streamed
                .iter()
                .zip(&ids)
                .filter(|(one, _)| one.left_out > 0)
                .map(|(one, id)| Source {
                    texture: id.index,
                    coding: one.tail.coding,
                    size: one.size,
                    levels: one.left_out + one.tail.levels.len() as u32,
                    left_out: one.left_out,
                    from: Arc::clone(&one.from),
                }),
        );

        Ok(ids)
    }

    fn textures_no_finer_than(
        &mut self,
        texels: &[Texels<'_>],
        finest: u64,
    ) -> Result<Vec<TextureId>> {
        let first = self.textures.len();
        let kept: Vec<_> = texels
            .iter()
            .map(|one| {
                let bytes = one.levels.iter().map(|level| level.len() as u64).sum();
                let shed = levels_shed(bytes, finest, one.levels.len() as u32);
                let levels: Vec<_> = one
                    .levels
                    .iter()
                    .skip(shed as usize)
                    .map(Vec::as_slice)
                    .collect();

                (one.coding, size_after(one.size, shed), levels)
            })
            .collect();

        let mut batch = Vec::new();

        for (coding, size, levels) in &kept {
            let pixels = Pixels {
                format: (*coding).into(),
                size: *size,
                levels,
            };
            let bytes = pixels.staged_bytes();

            if !batch.is_empty() && self.staged + bytes > BYTES_STAGED_AT_ONCE {
                self.textures.extend(self.load.textures(&batch)?);
                batch.clear();
            }

            self.staging(bytes)?;
            batch.push(pixels);
        }

        self.textures.extend(self.load.textures(&batch)?);

        Ok((first..self.textures.len())
            .map(|index| TextureId {
                index: index as u32,
                sampling: Sampling::SMOOTH_AND_REPEATED,
            })
            .collect())
    }

    pub fn material(&mut self, material: &Material) -> Result<MaterialId> {
        let rows = Rows::of(material, &self.textures)?;
        let numbered = self.numbers.material();

        let entered = self
            .uncommon
            .enters(numbered.number, rows, || self.numbers.material());

        self.uncommon_rows.extend(entered.beside);
        self.materials.push((numbered, entered.own));

        Ok(MaterialId(self.materials.len() as u32 - 1))
    }

    pub fn ground(&mut self, ground: &Ground<'_>) -> Result<MaterialId> {
        let slot = |texture| slot_among(&self.textures, Some(texture));

        let [first, second] = ground.shares;

        let material = shaders::Material {
            colour_texture: slot(first)?,
            surface_texture: slot(second)?,
            relief_texture: slot(ground.leans)?,
            flags: GROUND,
            ..written(&Material::default(), &self.textures)?
        };
        let bytes = ground.bytes();

        self.staging(bytes.len() as u64)?;

        let placed = self.load.place(&self.heap, &bytes, AT_A_WORD)?;
        let material = shaders::Material {
            ground: (placed.offset() / AT_A_WORD) as u32,
            ..material
        };

        self.grounds.push(placed);
        self.materials.push((self.numbers.material(), material));

        Ok(MaterialId(self.materials.len() as u32 - 1))
    }

    pub fn water_ashore(&mut self, material: &Material, shore: &Shore) -> Result<MaterialId> {
        self.water_with(material, &bytes_of_a_shore(shore))
    }

    pub fn water_along(&mut self, material: &Material, coast: &Coast) -> Result<MaterialId> {
        self.water_with(material, &bytes_of_a_coast(coast))
    }

    fn water_with(&mut self, material: &Material, shore: &[u8]) -> Result<MaterialId> {
        let written = written(material, &self.textures)?;

        if !is_waved(&written) || runs(&written) {
            return self.material(material);
        }

        self.water_told_by(written, shore, 0)
    }

    pub fn water_running_white(
        &mut self,
        material: &Material,
        whitened: &Whitened,
    ) -> Result<MaterialId> {
        let written = written(material, &self.textures)?;

        if !runs(&written) {
            return self.material(material);
        }

        self.water_told_by(
            written,
            &bytes_of_a_reach(written.ground, whitened),
            IS_WHITENED,
        )
    }

    fn water_told_by(
        &mut self,
        water: shaders::Material,
        bytes: &[u8],
        marked: u32,
    ) -> Result<MaterialId> {
        self.staging(bytes.len() as u64)?;

        let placed = self.load.place(&self.heap, bytes, AT_A_WORD)?;
        let material = shaders::Material {
            ground: (placed.offset() / AT_A_WORD) as u32 | marked,
            ..water
        };

        self.grounds.push(placed);
        self.materials.push((self.numbers.material(), material));

        Ok(MaterialId(self.materials.len() as u32 - 1))
    }

    pub fn mesh(&mut self, shape: &Shape<'_>) -> Result<MeshId> {
        let whole = Part {
            corners: (shape.corners.len() / BYTES_OF_A_CORNER) as u32,
            indices: shape.indices.len() as u32,
        };

        Ok(self.meshes(shape, &[whole], &Hierarchy::default())?[0])
    }

    pub fn sheet_of_water(&mut self, half: Vec2, material: MaterialId) -> Result<MeshId> {
        let (grid, corners, indices) = lattice_of(half);

        self.mesh(&Shape {
            grid,
            corners: &corners,
            indices: &indices,
            material,
            holds: &[],
            besides: Besides::NOTHING,
            morphs: &[],
        })
    }

    pub fn bed(&mut self, sprigs: &[Sprig]) -> Result<BedId> {
        if sprigs.is_empty() {
            return Err(Error::NothingGrowsInTheBed);
        }

        let written = Written::of(sprigs);

        self.staging(written.bytes.len() as u64)?;

        let placed = self.load.place(&self.heap, &written.bytes, AT_A_WORD)?;
        let number = self.numbers.bed();

        self.beds.push((number, written.placed(placed)));

        Ok(BedId(number))
    }

    pub fn table(&mut self, id: TableId, table: &GradingTable, expects: Expects) -> Result<()> {
        let after_them = table.curve().map_or(&[][..], GradingTable::nodes);
        let bytes: Vec<u8> = table
            .nodes()
            .iter()
            .chain(after_them)
            .flatten()
            .flat_map(|number| number.to_ne_bytes())
            .collect();

        self.staging(bytes.len() as u64)?;

        let placed = self.load.place(&self.heap, &bytes, AT_A_WORD)?;
        let laid = Laid::of(table, expects, placed).ok_or(Error::NoTable)?;

        self.tables.push((id, laid));

        Ok(())
    }

    fn glowing(&mut self, shape: &Shape<'_>, nits: f32) -> Result<Glowing> {
        let shining = Shining::of(shape);

        self.staging(shining.bytes.len() as u64)?;

        let boughs = self.load.place(&self.heap, &shining.bytes, AT_A_WORD)?;

        Ok(shining.placed(boughs, nits))
    }

    fn parted(self) -> (Load, Parcel) {
        let parcel = Parcel {
            numbers: self.numbers,
            finest: self.finest,
            textures: self.textures,
            streamed: self.streamed,
            shapes: self.shapes,
            materials: self.materials,
            coded: self.coded,
            uncommon: self.uncommon,
            uncommon_rows: self.uncommon_rows,
            grounds: self.grounds,
            meshes: self.meshes,
            beds: self.beds,
            tables: self.tables,
        };

        (self.load, parcel)
    }

    pub fn parcel(self) -> Result<Parcel> {
        let (load, parcel) = self.parted();

        load.finish()?;

        Ok(parcel)
    }

    pub fn parcels(loaders: Vec<Self>) -> Result<Vec<Parcel>> {
        let mut parcels = Vec::with_capacity(loaders.len());
        let mut together: Option<(Load, u64)> = None;

        for loader in loaders {
            let staged = loader.staged;
            let (load, parcel) = loader.parted();

            parcels.push(parcel);
            together = Some(match together.take() {
                None => (load, staged),

                Some((mut earlier, before)) if before + staged <= BYTES_STAGED_AT_ONCE => {
                    earlier.takes_along(load)?;

                    (earlier, before + staged)
                }

                Some((full, _)) => {
                    full.finish()?;

                    (load, staged)
                }
            });
        }

        if let Some((load, _)) = together {
            load.finish()?;
        }

        Ok(parcels)
    }

    pub fn finish(self) -> Result<World> {
        let mut world = World::over(&self.device, &self.heap, &self.numbers)?;

        world.take_in(self.parcel()?)?;

        Ok(world)
    }
}

impl World {
    pub fn holdings(&self) -> Holdings {
        let held = |mesh: &u32| self.meshes.get(*mesh as usize)?.as_ref();
        let meshes = || {
            self.parcels
                .values()
                .flat_map(|contents| contents.meshes.iter().filter_map(held))
        };

        Holdings {
            meshes: meshes().count() as u32,
            triangles: meshes().map(|mesh| u64::from(mesh.count / 3)).sum(),
            materials: self
                .parcels
                .values()
                .map(|contents| contents.materials.len() as u32)
                .sum(),
        }
    }

    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();

        Self::over(device, &Heap::new(device)?, &Arc::default())
    }

    fn over(device: &Device, heap: &Heap, numbers: &Arc<Numbers>) -> Result<Self> {
        Ok(Self {
            table: table_of(device, &[])?,
            heap: heap.clone(),
            device: device.clone(),
            streams: Streams::default(),
            faded: BTreeMap::new(),
            numbers: Arc::clone(numbers),
            pace: Arc::new(Pace::of(TRIANGLES_BUILT_A_FRAME)),
            changes: 0,
            redressed: 0,
            reshaped: 0,
            holing: Holing::default(),
            bottoms: Bottoms::new(device),
            meshes: Vec::new(),
            beds: Vec::new(),
            tables: BTreeMap::new(),
            stand_ins: BTreeMap::new(),
            materials: Vec::new(),
            parcels: BTreeMap::new(),
            taken_in: 0,
            outfits: 0,
            codes: Codes::default(),
            seconds: 0.0,
        })
    }

    pub fn loader(&self) -> Loader {
        Loader {
            fitting: Some(self.fitting()),
            ..Loader::into(&self.device, &self.heap, &self.numbers, Some(&self.pace))
        }
    }

    pub fn take_in(&mut self, parcel: Parcel) -> Result<ParcelId> {
        let id = self.taken_in;

        self.take_in_all([parcel])?;

        Ok(ParcelId(id))
    }

    pub fn take_in_all(
        &mut self,
        parcels: impl IntoIterator<Item = Parcel>,
    ) -> Result<Vec<ParcelId>> {
        let parcels: Vec<Parcel> = parcels.into_iter().collect();

        if parcels.is_empty() {
            return Ok(Vec::new());
        }

        for parcel in &parcels {
            if !Arc::ptr_eq(&parcel.numbers, &self.numbers) {
                return Err(Error::OfAnotherWorld);
            }

            self.sheds_textures_over(parcel.finest)?;

            for (_, mesh) in &parcel.meshes {
                self.bottoms.hold(&mesh.bottom)?;
            }
        }

        let mut materials = self.materials.clone();

        for (numbered, material) in parcels.iter().flat_map(|parcel| &parcel.materials) {
            put_at(&mut materials, numbered.number, *material, || {
                shaders::Material::ZEROED
            });
        }

        for (_, coded, rows) in parcels.iter().flat_map(|parcel| &parcel.coded) {
            for (row, written) in coded.rows.iter().zip(rows) {
                put_at(&mut materials, row.numbered.number, *written, || {
                    shaders::Material::ZEROED
                });
            }
        }

        for (number, row) in parcels.iter().flat_map(|parcel| &parcel.uncommon_rows) {
            put_at(&mut materials, *number, *row, || shaders::Material::ZEROED);
        }

        self.writes_down(materials)?;

        let held = parcels
            .into_iter()
            .map(|parcel| self.holds(parcel))
            .collect();

        self.works_by_what_is_shown()?;

        Ok(held)
    }

    fn writes_down(&mut self, materials: Vec<shaders::Material>) -> Result<()> {
        let each = size_of::<shaders::Material>() as u64;

        if materials.len() as u64 * each > self.table.bytes() {
            self.table = table_of(&self.device, &materials)?;
        } else {
            let runs: Vec<(u64, Vec<u8>)> = runs_that_differ(&materials, &self.materials)
                .into_iter()
                .map(|run| (run.start as u64 * each, bytes_of(&materials[run])))
                .collect();
            let written: Vec<(u64, &[u8])> = runs
                .iter()
                .map(|(at, bytes)| (*at, bytes.as_slice()))
                .collect();

            if !written.is_empty() {
                self.table.write(&written)?;
            }
        }

        self.materials = materials;

        Ok(())
    }

    fn rewrites(&mut self, changed: &[(u32, shaders::Material)]) -> Result<()> {
        let each = size_of::<shaders::Material>() as u64;
        let written: Vec<(u64, _)> = changed
            .iter()
            .map(|(number, material)| (u64::from(*number) * each, material.bytes()))
            .collect();
        let written: Vec<(u64, &[u8])> = written
            .iter()
            .map(|(at, bytes)| (*at, bytes.as_slice()))
            .collect();

        if written.is_empty() {
            return Ok(());
        }

        self.table.write(&written)?;

        for (number, material) in changed {
            self.materials[*number as usize] = *material;
        }

        Ok(())
    }

    fn takes_in(&mut self, changed: &[(u32, shaders::Material)]) -> Result<()> {
        if changed
            .iter()
            .all(|(number, _)| (*number as usize) < self.materials.len())
        {
            return self.rewrites(changed);
        }

        let mut materials = self.materials.clone();

        for (number, row) in changed {
            put_at(&mut materials, *number, *row, || shaders::Material::ZEROED);
        }

        self.writes_down(materials)
    }

    pub(crate) fn texture_of(&self, parcel: u32, texture: u32) -> Option<Texture> {
        self.parcels
            .get(&parcel)?
            .textures
            .get(texture as usize)
            .cloned()
    }

    pub(crate) fn exchanges(&mut self, exchanges: Vec<Exchange>) -> Result<()> {
        let mut words: BTreeMap<u32, BTreeMap<u32, u32>> = BTreeMap::new();

        for exchange in &exchanges {
            let Some(had) = self.texture_of(exchange.parcel, exchange.texture) else {
                continue;
            };
            let slot = exchange.with.as_ref().unwrap_or(&had).slot();

            words
                .entry(exchange.parcel)
                .or_default()
                .insert(had.slot(), slot | exchange.faded);
        }

        let mut changed = Vec::new();

        for (parcel, words) in &words {
            let contents = &self.parcels[parcel];
            let worn_over = contents
                .outfits
                .values()
                .flat_map(|outfit| outfit.materials.values());

            let numbers: BTreeSet<u32> = contents
                .materials
                .iter()
                .chain(worn_over)
                .map(|numbered| numbered.number)
                .collect();

            for number in numbers {
                let mut material = self.materials[number as usize];

                if redirected(&mut material, None, |slot| words.get(&slot).copied()) {
                    changed.push((number, material));
                }
            }

            for row in contents.rows_beside_materials() {
                let number = row.numbered.number;
                let mut held = self.materials[number as usize];

                if redirected(&mut held, Some(row.pictures), |slot| {
                    words.get(&slot).copied()
                }) {
                    changed.push((number, held));
                }
            }
        }

        self.rewrites(&changed)?;

        for exchange in exchanges {
            let named = (exchange.parcel, exchange.texture);

            if exchange.faded == 0 {
                self.faded.remove(&named);
            } else {
                self.faded.insert(named, exchange.faded);
            }

            if let Some(with) = exchange.with
                && let Some(contents) = self.parcels.get_mut(&exchange.parcel)
            {
                contents.textures[exchange.texture as usize] = with;
            }
        }

        Ok(())
    }

    fn holds(&mut self, mut parcel: Parcel) -> ParcelId {
        let id = self.taken_in;
        let mut asking = BTreeMap::new();
        let weigh: BTreeMap<u32, u64> = parcel
            .meshes
            .iter()
            .filter(|_| !parcel.shapes.is_empty())
            .map(|(number, mesh)| (*number, bytes_of_meshes([mesh])))
            .collect();

        for shape in parcel.shapes {
            let first = shape.meshes.first().copied();
            let bytes = shape.meshes.iter().filter_map(|mesh| weigh.get(mesh)).sum();
            let stream = self.streams.adds_a_shape(id, shape, bytes);

            asking.extend(first.map(|first| (first, stream)));
        }

        for (number, mesh) in &mut parcel.meshes {
            mesh.asks_for = asking.get(number).copied();
        }

        let streams = parcel
            .streamed
            .into_iter()
            .map(|source| {
                let slot = parcel.textures[source.texture as usize].slot();

                self.streams.adds(id, slot, source)
            })
            .chain(asking.into_values())
            .collect();
        let contents = Contents {
            grounds: parcel.grounds,
            meshes: parcel.meshes.iter().map(|(number, _)| *number).collect(),
            beds: parcel.beds.iter().map(|(number, _)| *number).collect(),
            tables: parcel.tables.iter().map(|(table, _)| *table).collect(),
            materials: parcel
                .materials
                .into_iter()
                .map(|(numbered, _)| numbered)
                .collect(),
            textures: parcel.textures,
            streams,
            outfits: BTreeMap::new(),
            coded: parcel
                .coded
                .into_iter()
                .map(|(material, coded, _)| (material, coded))
                .collect(),
            uncommon: parcel.uncommon,
        };

        for (number, mesh) in parcel.meshes {
            put_at(&mut self.meshes, number, Some(Box::new(mesh)), || None);
        }

        for (number, bed) in parcel.beds {
            put_at(&mut self.beds, number, Some(bed), || None);
        }

        for (table, laid) in parcel.tables {
            self.stand_ins.remove(&table);
            self.tables.insert(table, (ParcelId(id), laid));
        }

        self.taken_in += 1;
        self.parcels.insert(id, contents);

        ParcelId(id)
    }

    pub fn look(&self, ParcelId(id): ParcelId, MaterialId(index): MaterialId) -> Result<Look> {
        self.parcels
            .get(&id)
            .and_then(|parcel| parcel.materials.get(index as usize))
            .map(|numbered| Look(numbered.number))
            .ok_or(Error::NotOfThisWorld { index })
    }

    pub fn sky_picture(
        &self,
        parcel: ParcelId,
        seen: TextureId,
        from_afar: TextureId,
    ) -> Result<SkyPicture> {
        let [seen, from_afar] = [seen, from_afar].map(|texture| {
            texture.past_its_edges(Edges {
                across: Edge::Repeated,
                down: Edge::Held,
            })
        });

        let picture = SkyPicture {
            parcel,
            seen,
            from_afar,
        };

        self.words_of_the_sky(picture).map(|_| picture)
    }

    pub(crate) fn words_of_the_sky(&self, picture: SkyPicture) -> Result<SkyWords> {
        Ok(SkyWords {
            seen: self.word_of(picture.parcel, picture.seen)?,
            from_afar: self.word_of(picture.parcel, picture.from_afar)?,
        })
    }

    fn word_of(&self, ParcelId(parcel): ParcelId, texture: TextureId) -> Result<u32> {
        let textures = self
            .parcels
            .get(&parcel)
            .map_or(&[][..], |parcel| &parcel.textures);
        let faded = self.faded.get(&(parcel, texture.index));

        slot_among(textures, Some(texture)).map(|word| word | faded.copied().unwrap_or(0))
    }

    pub fn thrown_picture(
        &self,
        parcel: ParcelId,
        texture: TextureId,
        size: Size,
        colours_in: ColoursIn,
    ) -> Result<ThrownPicture> {
        let texture = texture.past_its_edges(Edges {
            across: Edge::Held,
            down: Edge::Held,
        });

        self.word_of(parcel, texture).map(|_| ThrownPicture {
            parcel,
            texture,
            colours_in,
            size,
        })
    }

    pub fn lamp_profile(
        &self,
        parcel: ParcelId,
        texture: TextureId,
        throws: Throws,
    ) -> Result<LampProfile> {
        let texture = texture.past_its_edges(Edges {
            across: Edge::Repeated,
            down: Edge::Held,
        });

        self.word_of(parcel, texture).map(|_| LampProfile {
            parcel,
            texture,
            throws,
        })
    }

    pub(crate) fn words_of_the_pattern(&self, pattern: &Pattern) -> Result<LampWords> {
        let picture = pattern
            .picture
            .map(|picture| self.word_of(picture.parcel, picture.texture))
            .transpose()?;
        let profile = pattern
            .profile
            .map(|profile| self.word_of(profile.parcel, profile.texture))
            .transpose()?;

        Ok(LampWords {
            picture: picture.unwrap_or(NO_TEXTURE),
            profile: profile.unwrap_or(NO_TEXTURE),
            laid: pattern
                .picture
                .map_or(0, |picture| laid_as(picture.size, picture.colours_in)),
        })
    }

    pub fn let_go(&mut self, ParcelId(id): ParcelId) {
        let Some(contents) = self.parcels.remove(&id) else {
            return;
        };

        self.faded.retain(|(parcel, _), _| *parcel != id);

        for mesh in &contents.meshes {
            if let Some(mesh) = self.meshes[*mesh as usize].take() {
                self.bottoms.let_go(&mesh.bottom);
            }
        }

        for (_, mesh) in contents.outfits.values().flat_map(|outfit| &outfit.meshes) {
            self.meshes[*mesh as usize] = None;
        }

        self.takes_back_what_was_lent_by(ParcelId(id));

        for bed in &contents.beds {
            self.beds[*bed as usize] = None;
        }

        for table in &contents.tables {
            if self
                .tables
                .get(table)
                .is_some_and(|(laid_by, _)| *laid_by == ParcelId(id))
            {
                self.tables.remove(table);
            }
        }

        for stream in contents.streams {
            self.streams.removes(stream);
        }

        self.changes += 1;
    }

    pub fn redress(&mut self, ParcelId(id): ParcelId, with: &[Material]) -> Result<()> {
        let contents = self
            .parcels
            .get(&id)
            .ok_or(Error::NotOfThisWorld { index: id })?;

        if !contents.grounds.is_empty() {
            return Err(Error::GroundIsNotRedressed);
        }

        if with.len() != contents.materials.len() {
            return Err(Error::NotSoManyMaterials {
                given: with.len(),
                held: contents.materials.len(),
            });
        }

        let mut materials = self.materials.clone();
        let mut casts_otherwise = false;

        let dressed: Vec<Rows> = with
            .iter()
            .map(|material| Rows::of(material, &contents.textures))
            .collect::<Result<_>>()?;

        for (numbered, rows) in contents.materials.iter().zip(&dressed) {
            casts_otherwise |=
                casts_as(&materials[numbered.number as usize]) != casts_as(&rows.own);
        }

        if let Some(contents) = self.parcels.get_mut(&id) {
            for (numbered, rows) in contents.materials.iter().zip(dressed) {
                let entered = contents
                    .uncommon
                    .enters(numbered.number, rows, || self.numbers.material());

                for (number, row) in entered.at(numbered.number) {
                    put_at(&mut materials, number, row, || shaders::Material::ZEROED);
                }
            }
        }

        self.redressed += u64::from(casts_otherwise);
        self.writes_down(materials)?;

        if let Some(contents) = self.parcels.get_mut(&id) {
            contents.coded.clear();
        }

        let redressed = self.parcels[&id]
            .materials
            .iter()
            .map(|numbered| numbered.number)
            .collect();

        self.glows_as_said_by(&redressed);
        self.changes += 1;

        Ok(())
    }

    fn glows_as_said_by(&mut self, materials: &BTreeSet<u32>) {
        for mesh in self.meshes.iter_mut().flatten() {
            if let Some(glowing) = &mut mesh.glowing
                && materials.contains(&mesh.material)
            {
                glowing.nits = brightest_of(self.materials[mesh.material as usize].glow);
            }
        }
    }

    pub fn repaint(
        &mut self,
        ParcelId(id): ParcelId,
        (TextureId { index, .. }, still): (TextureId, Projected),
        with: &[Material],
    ) -> Result<()> {
        if !self
            .parcels
            .get(&id)
            .is_some_and(|contents| (index as usize) < contents.textures.len())
        {
            return Err(Error::NotOfThisWorld { index });
        }

        let texture = still.into_texture();

        if !texture.is_of(&self.device) {
            return Err(Error::OfAnotherWorld);
        }

        if let Some(contents) = self.parcels.get_mut(&id) {
            contents.textures[index as usize] = texture;
        }

        self.redress(ParcelId(id), with)
    }

    pub fn room(&self) -> Room {
        self.device.room()
    }

    pub fn room_with_textures_at_their_coarsest(&self) -> Room {
        let Room { most, used } = self.device.room();

        Room {
            most,
            used: used.saturating_sub(self.streams.bytes_past_the_tails()),
        }
    }

    pub fn least_bytes_of(&self, ParcelId(id): ParcelId) -> u64 {
        let Some(contents) = self.parcels.get(&id) else {
            return 0;
        };

        let whole_textures = contents
            .textures
            .iter()
            .filter(|texture| !self.streams.holds(texture.slot()))
            .map(Texture::bytes);
        let tails = contents
            .streams
            .iter()
            .map(|stream| self.streams.bytes_of_the_tail(*stream));
        let streamed: BTreeSet<u32> = contents
            .streams
            .iter()
            .filter_map(|stream| self.streams.shape(*stream))
            .flat_map(|shape| shape.meshes.iter().copied())
            .collect();
        let meshes = contents
            .meshes
            .iter()
            .filter(|mesh| !streamed.contains(mesh))
            .filter_map(|mesh| self.meshes[*mesh as usize].as_deref())
            .map(Mesh::bytes);
        let grounds = contents.grounds.iter().map(Placed::bytes);

        whole_textures
            .chain(tails)
            .chain(meshes)
            .chain(grounds)
            .sum()
    }

    pub fn fitting(&self) -> Fitting {
        let Room { most, used } = self.device.room();
        let held = self
            .parcels
            .values()
            .flat_map(|parcel| &parcel.textures)
            .filter(|texture| !self.streams.holds(texture.slot()))
            .map(Texture::bytes)
            .collect();
        let let_go_of_if_need_be = self.streams.bytes_past_the_tails();

        Fitting::within(most, used.saturating_sub(let_go_of_if_need_be), held)
    }

    pub fn sheds_textures_over(&mut self, bytes: u64) -> Result<u64> {
        self.coarsened_over(bytes, Stranded::Left)
    }

    pub fn closes_holes_and_sheds_textures_over(&mut self, bytes: u64) -> Result<u64> {
        self.coarsened_over(bytes, Stranded::Moved)
    }

    fn coarsened_over(&mut self, bytes: u64, stranded: Stranded) -> Result<u64> {
        let streams = &self.streams;
        let given: Vec<(u32, usize, u32)> = self
            .parcels
            .iter()
            .flat_map(|(id, parcel)| {
                parcel
                    .textures
                    .iter()
                    .enumerate()
                    .map(move |(index, texture)| {
                        let shed = if streams.holds(texture.slot()) {
                            0
                        } else {
                            levels_shed(texture.bytes(), bytes, texture.levels())
                        };

                        (*id, index, shed)
                    })
            })
            .filter(|(_, _, shed)| *shed > 0 || stranded == Stranded::Moved)
            .collect();

        if given.is_empty() {
            return Ok(0);
        }

        let finer: Vec<(&Texture, u32)> = given
            .iter()
            .map(|(id, index, shed)| (&self.parcels[id].textures[*index], *shed))
            .collect();
        let copied = self.device.coarser(&finer)?;
        let slots: BTreeMap<u32, u32> = finer
            .iter()
            .zip(&copied)
            .filter_map(|((finer, _), copied)| Some((finer.slot(), copied.as_ref()?.slot())))
            .collect();
        let freed = finer
            .iter()
            .zip(&copied)
            .filter_map(|((finer, _), copied)| {
                Some(finer.bytes().saturating_sub(copied.as_ref()?.bytes()))
            })
            .sum();

        if slots.is_empty() {
            return Ok(0);
        }

        let mut materials = self.materials.clone();

        let rows: BTreeMap<u32, u64> = self
            .parcels
            .values()
            .flat_map(Contents::rows_beside_materials)
            .map(|row| (row.numbered.number, row.pictures))
            .collect();

        for (number, material) in (0..).zip(&mut materials) {
            redirected(material, rows.get(&number).copied(), |slot| {
                slots.get(&slot).copied()
            });
        }

        self.writes_down(materials)?;

        for (had, moved) in &slots {
            self.streams.moves(*had, *moved);
        }

        for ((id, index, _), copied) in given.into_iter().zip(copied) {
            if let Some(parcel) = self.parcels.get_mut(&id)
                && let Some(copied) = copied
            {
                parcel.textures[index] = copied;
            }
        }

        Ok(freed)
    }

    pub fn heap_free(&self) -> u64 {
        self.heap.free_bytes()
    }

    pub(crate) const fn device(&self) -> &Device {
        &self.device
    }

    pub(crate) const fn bottoms(&self) -> &Bottoms {
        &self.bottoms
    }

    pub(crate) const fn joint(&self) -> Option<&Joint> {
        self.codes.joint()
    }

    pub(crate) fn holes(&self) -> Option<&Holes> {
        self.codes.holes()
    }

    pub(crate) fn most_textures(&self) -> u32 {
        self.device.most_textures()
    }

    pub(crate) fn seconds_shown(&self) -> Option<f32> {
        self.codes
            .joint()
            .map(|_| self.seconds.rem_euclid(SECONDS_ARE_WRAPPED_AT) as f32)
    }

    pub(crate) fn stock(&self) -> Stock {
        Stock {
            numbers: Arc::clone(&self.numbers),
            changes: self.changes,
            redressed: self.redressed,
        }
    }

    pub(crate) fn is_cut(&self, material: u32) -> bool {
        self.materials.get(material as usize).is_some_and(is_cut)
    }

    pub(crate) fn is_waved(&self, material: u32) -> bool {
        self.materials.get(material as usize).is_some_and(is_waved)
    }

    pub(crate) fn is_a_pane(&self, material: u32) -> bool {
        self.materials.get(material as usize).is_some_and(is_a_pane)
    }

    pub(crate) fn shows_what_is_uncommon(&self) -> Uncommon {
        self.parcels
            .values()
            .map(Contents::shows_what_is_uncommon)
            .fold(Uncommon::default(), Uncommon::and)
    }

    pub(crate) fn lets_light_through(&self, material: u32) -> bool {
        self.materials
            .get(material as usize)
            .is_some_and(|material| material.transmission > 0.0)
    }

    pub(crate) fn bed(&self, BedId(index): BedId) -> Result<&Bed> {
        self.beds
            .get(index as usize)
            .and_then(Option::as_ref)
            .ok_or(Error::NotOfThisWorld { index })
    }

    pub fn has_the_table(&self, table: TableId) -> bool {
        self.tables.contains_key(&table)
    }

    pub fn stands_in_for(&mut self, awaited: TableId, meanwhile: TableId) {
        let meanwhile = self.stand_ins.get(&meanwhile).copied().unwrap_or(meanwhile);

        if awaited != meanwhile {
            self.stand_ins.insert(awaited, meanwhile);
        }
    }

    pub fn nothing_stands_in_for(&mut self, given_up: TableId) {
        self.stand_ins.remove(&given_up);
    }

    pub(crate) fn grading_table(&self, table: TableId) -> Option<&Laid> {
        let (_, laid) = self.tables.get(&table).or_else(|| {
            self.stand_ins
                .get(&table)
                .and_then(|meanwhile| self.tables.get(meanwhile))
        })?;

        Some(laid)
    }

    pub(crate) fn mesh(&self, MeshId(index): MeshId) -> Result<&Mesh> {
        self.meshes
            .get(index as usize)
            .and_then(Option::as_deref)
            .ok_or(Error::NotOfThisWorld { index })
    }
}

const fn textures_of(material: &mut shaders::Material) -> [&mut u32; 7] {
    [
        &mut material.colour_texture,
        &mut material.surface_texture,
        &mut material.glow_texture,
        &mut material.relief_texture,
        &mut material.strength_texture,
        &mut material.reflected_texture,
        &mut material.occlusion_texture,
    ]
}

fn redirected(
    material: &mut shaders::Material,
    pictures_of_a_row: Option<u64>,
    to: impl Fn(u32) -> Option<u32>,
) -> bool {
    let turned = |word: u32| {
        (word != NO_TEXTURE)
            .then(|| to(word & BITS_OF_THE_SLOT))
            .flatten()
            .map(|now| word & BITS_OF_THE_SAMPLING | now)
            .filter(|now| *now != word)
    };
    let mut is_changed = false;

    if let Some(pictures) = pictures_of_a_row {
        let mut words = words_of(material);

        for (_, word) in (0..)
            .zip(&mut words)
            .filter(|(at, _)| pictures & (1_u64 << at) != 0)
        {
            if let Some(now) = turned(*word) {
                *word = now;
                is_changed = true;
            }
        }

        if is_changed {
            *material = row_of(&words);
        }

        return is_changed;
    }

    for word in textures_of(material) {
        if let Some(now) = turned(*word) {
            *word = now;
            is_changed = true;
        }
    }

    is_changed
}

fn put_at<T>(into: &mut Vec<T>, number: u32, what: T, nothing: impl Fn() -> T) {
    let index = number as usize;

    while into.len() <= index {
        into.push(nothing());
    }

    into[index] = what;
}

#[cfg(test)]
mod tests {
    use super::runs_that_differ;
    use crate::shaders::Material;

    #[test]
    fn only_the_materials_that_changed_or_came_are_written_in_runs() {
        let named = |names: &[u32]| -> Vec<Material> {
            names
                .iter()
                .map(|name| Material {
                    flags: *name,
                    ..Material::ZEROED
                })
                .collect()
        };
        let before = named(&[1, 2, 3, 4, 5]);

        assert_eq!(runs_that_differ(&before, &before), []);
        assert_eq!(
            runs_that_differ(&named(&[1, 9, 9, 4, 9, 6]), &before),
            [1..3, 4..6]
        );
        assert!(
            runs_that_differ(&before, &[])
                .into_iter()
                .flatten()
                .eq(0..5)
        );
    }
}
