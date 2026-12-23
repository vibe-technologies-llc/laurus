use std::{collections::HashMap, sync::Arc};

use glam::{Vec2, Vec3, Vec4};
use laurus_color::ColoursIn;
use laurus_core::{Coding, Corner, Grid, span};
use rayon::prelude::*;

use crate::{
    terrain::{
        Covering, Heights, Lay, MOST_LAID_OVER,
        beside::{Beside, Sides, Touched},
        heights::over_the_two_triangles,
        holes::{Holes, Pierced, Sample, Spot},
        paged::Area,
        relief::{Cell, Relief},
        road::Road,
    },
    texture::{Texture, in_blocks},
};

pub const QUADS_ACROSS_A_TILE: u32 = 64;
const FINEST_TEXELS_A_QUAD: u32 = 4;
const TEXELS_AROUND: u32 = 4;
const LEVELS_OF_A_TEXTURE: u32 = 3;
const WHOLLY_BORNE: f32 = 0.999;
const SKIRT_PAST_THE_ERROR: f32 = 2.0;
const SKIRT_IN_SPACINGS: f32 = 0.02;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct TileId {
    pub level: u32,
    pub x: u32,
    pub z: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Measured {
    off_by: f32,
    lowest: f32,
    highest: f32,
}

#[derive(Clone)]
struct Row {
    wide: u32,
    deep: u32,
    tiles: Vec<Measured>,
    errors: Errors,
}

#[derive(Clone)]
struct Errors {
    blocks_wide: u32,
    blocks: Vec<f32>,
}

pub struct Ground {
    heights: Arc<Heights>,
    lay: Lay,
    relief: Arc<Relief>,
    rows: Arc<[Row]>,
    beside: Beside,
    roads: Arc<[Road]>,
    holes: Option<Holes>,
    pub(super) bears: Option<Arc<Heights>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub grid: Grid,
    pub corners: Vec<u8>,
    pub indices: Vec<u32>,
    pub leans: Texture,
    pub shares: [Texture; 2],
    pub texels_a_metre: f32,
}

impl TileId {
    const fn across(self) -> u32 {
        QUADS_ACROSS_A_TILE << self.level
    }

    const fn from(self) -> [u32; 2] {
        [self.x * self.across(), self.z * self.across()]
    }
}

impl Measured {
    const NOTHING: Self = Self {
        off_by: 0.0,
        lowest: f32::INFINITY,
        highest: f32::NEG_INFINITY,
    };

    const fn with(self, other: Self) -> Self {
        Self {
            off_by: self.off_by.max(other.off_by),
            lowest: self.lowest.min(other.lowest),
            highest: self.highest.max(other.highest),
        }
    }
}

const fn samples_of_a_block(heights: &Heights, x: u32, z: u32) -> Area {
    let [last_x, last_z] = [heights.wide() - 1, heights.deep() - 1];
    let least = [x * QUADS_ACROSS_A_TILE, z * QUADS_ACROSS_A_TILE];
    let most = [
        least[0] + QUADS_ACROSS_A_TILE,
        least[1] + QUADS_ACROSS_A_TILE,
    ];

    Area {
        least,
        most: [
            if most[0] < last_x { most[0] } else { last_x },
            if most[1] < last_z { most[1] } else { last_z },
        ],
    }
}

fn worst_in_a_block(heights: &Heights, step: u32, block: Area) -> f32 {
    let [last_x, last_z] = [heights.wide() - 1, heights.deep() - 1];
    let [from_x, from_z] = block.least;
    let [to_x, to_z] = block.most;

    let mut off_by: f32 = 0.0;

    for z in from_z..=to_z {
        let top = (z / step * step).min(last_z);
        let bottom = (top + step).min(last_z);

        let down = (z - top) as f32 / (bottom - top).max(1) as f32;

        for left in (from_x / step * step..to_x).step_by(step as usize) {
            let right = (left + step).min(last_x);
            let corners = [
                [heights.at(left, top), heights.at(right, top)],
                [heights.at(left, bottom), heights.at(right, bottom)],
            ];

            for x in left.max(from_x)..=right.min(to_x) {
                let along = (x - left) as f32 / (right - left) as f32;
                let drawn = over_the_two_triangles(corners, along, down);

                off_by = off_by.max((heights.at(x, z) - drawn).abs());
            }
        }
    }

    off_by
}

impl Errors {
    fn of(heights: &Heights, level: u32, before: Option<(&Self, Area)>) -> Self {
        let [blocks_wide, blocks_deep] =
            [heights.wide(), heights.deep()].map(|side| (side - 1).div_ceil(QUADS_ACROSS_A_TILE));
        let step = 1 << level;

        let blocks = (0..blocks_wide * blocks_deep)
            .into_par_iter()
            .map_init(
                || span("measure blocks of ground"),
                |_, block| {
                    let samples =
                        samples_of_a_block(heights, block % blocks_wide, block / blocks_wide);

                    match before {
                        Some((before, changed)) if !changed.wider_by(step).touches(samples) => {
                            before.blocks[block as usize]
                        }

                        _ if level == 0 => 0.0,
                        _ => worst_in_a_block(heights, step, samples),
                    }
                },
            )
            .collect();

        Self {
            blocks_wide,
            blocks,
        }
    }

    fn worst_in(&self, tile: TileId) -> f32 {
        let across = 1 << tile.level;
        let blocks_deep = self.blocks.len() as u32 / self.blocks_wide;

        Area {
            least: [tile.x * across, tile.z * across],
            most: [(tile.x + 1) * across - 1, (tile.z + 1) * across - 1],
        }
        .within(self.blocks_wide, blocks_deep)
        .all()
        .map(|(x, z)| self.blocks[(z * self.blocks_wide + x) as usize])
        .fold(0.0, f32::max)
    }
}

fn reaches_of(heights: &Heights, block: Area) -> Measured {
    block
        .all()
        .map(|(x, z)| heights.at(x, z))
        .fold(Measured::NOTHING, |measured, height| {
            measured.with(Measured {
                off_by: 0.0,
                lowest: height,
                highest: height,
            })
        })
}

impl Row {
    fn of(
        heights: &Heights,
        level: u32,
        finer: Option<&Self>,
        before: Option<(&Self, Area)>,
    ) -> Self {
        let across = QUADS_ACROSS_A_TILE << level;
        let [wide, deep] = [heights.wide(), heights.deep()].map(|side| (side - 1).div_ceil(across));
        let errors = Errors::of(
            heights,
            level,
            before.map(|(before, changed)| (&before.errors, changed)),
        );

        let tiles = (0..wide * deep)
            .into_par_iter()
            .map_init(
                || span("measure tiles of ground"),
                |_, tile| {
                    let id = TileId {
                        level,
                        x: tile % wide,
                        z: tile / wide,
                    };

                    let Some(finer) = finer else {
                        let samples = samples_of_a_block(heights, id.x, id.z);

                        return match before {
                            Some((before, changed)) if !changed.touches(samples) => {
                                before.tiles[tile as usize]
                            }

                            _ => reaches_of(heights, samples),
                        };
                    };

                    [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .into_iter()
                        .filter_map(|(right, down)| finer.tile(id.x * 2 + right, id.z * 2 + down))
                        .fold(Measured::NOTHING, Measured::with)
                        .with(Measured {
                            off_by: errors.worst_in(id),
                            ..Measured::NOTHING
                        })
                },
            )
            .collect();

        Self {
            wide,
            deep,
            tiles,
            errors,
        }
    }

    fn tile(&self, x: u32, z: u32) -> Option<Measured> {
        (x < self.wide && z < self.deep)
            .then(|| self.tiles[z as usize * self.wide as usize + x as usize])
    }
}

fn blocks(size: u32, levels: &[Vec<[u8; 4]>]) -> Texture {
    Texture {
        coding: Coding::TwoChannelBlocks,
        width: size,
        height: size,
        laid: None,
        colours: ColoursIn::Bt709,
        levels: (0..)
            .zip(levels)
            .map(|(level, pixels)| {
                in_blocks(
                    Coding::TwoChannelBlocks,
                    size >> level,
                    size >> level,
                    pixels,
                )
            })
            .collect(),
    }
}

fn pierced_otherwise_in(one: Option<&Arc<Heights>>, other: Option<&Arc<Heights>>) -> Option<Area> {
    match (one, other) {
        (None, None) => None,
        (Some(one), None) | (None, Some(one)) => one.is_not_black_in(),
        (Some(one), Some(other)) => one.differs_in(other),
    }
}

fn between([from, to]: [Corner; 2], share: f32) -> Corner {
    let along = |from: Vec3, to: Vec3| from.lerp(to, share);
    let [normal, tangent] = [
        along(from.normal.into(), to.normal.into()),
        along(
            Vec4::from(from.tangent).truncate(),
            Vec4::from(to.tangent).truncate(),
        ),
    ];

    Corner {
        position: along(from.position.into(), to.position.into()).to_array(),
        normal: normal.normalize_or(Vec3::Y).to_array(),
        tangent: tangent
            .normalize_or(Vec3::X)
            .extend(from.tangent[3])
            .to_array(),
        at: Vec2::from(from.at).lerp(to.at.into(), share).to_array(),
    }
}

fn stepped(part: f32) -> u8 {
    (part.clamp(0.0, 1.0) * 255.0).round() as u8
}

impl Ground {
    pub fn of(heights: Arc<Heights>, lay: Lay, coverings: &[Covering]) -> Self {
        Self::among(heights, lay, coverings, Beside::default())
    }

    pub fn among(heights: Arc<Heights>, lay: Lay, coverings: &[Covering], beside: Beside) -> Self {
        let quads = [heights.wide() - 1, heights.deep() - 1];
        let levels = (0_u32..)
            .find(|level| {
                quads
                    .iter()
                    .all(|quads| *quads <= QUADS_ACROSS_A_TILE << level)
            })
            .unwrap_or_default();

        let mut rows: Vec<Row> = Vec::new();

        for level in 0..=levels {
            rows.push(Row::of(&heights, level, rows.last(), None));
        }

        Self {
            relief: Arc::new(Relief::of(Arc::clone(&heights), lay, coverings)),
            heights,
            lay,
            rows: rows.into(),
            beside,
            roads: Arc::default(),
            holes: None,
            bears: None,
        }
    }

    #[must_use]
    pub fn crossed_by(mut self, roads: Arc<[Road]>) -> Self {
        self.roads = roads;

        self
    }

    pub const fn roads(&self) -> &Arc<[Road]> {
        &self.roads
    }

    #[must_use]
    pub fn pierced_by(mut self, picture: Option<Arc<Heights>>) -> (Self, Option<Area>) {
        let levels = self.rows.len() as u32;
        let picture = picture.filter(|picture| picture.is_as_large_as(&self.heights));
        let changed = pierced_otherwise_in(picture.as_ref(), self.holes());

        if let Some(changed) = changed {
            self.holes = match (picture, &self.holes) {
                (None, _) => None,
                (Some(picture), None) => Holes::of(picture, levels),
                (Some(picture), Some(before)) => before.changed_to(picture, changed),
            };
        }

        (self, changed)
    }

    pub fn holes(&self) -> Option<&Arc<Heights>> {
        self.holes.as_ref().map(Holes::picture)
    }

    pub fn pierced(&self) -> Option<Pierced> {
        self.holes.as_ref().map(|holes| holes.pierce(&self.heights))
    }

    pub fn is_all_open(&self, tile: TileId) -> bool {
        self.holes
            .as_ref()
            .is_some_and(|holes| holes.takes_all_of(tile))
    }

    pub fn grows_otherwise_in(&self, before: &Self) -> Option<Area> {
        let kept_off = |ground: &Self| {
            ground
                .roads
                .iter()
                .filter_map(|road| road.keeps_off_in(&self.lay, &self.heights))
                .reduce(Area::with)
        };
        let roads = (self.roads != before.roads)
            .then(|| Area::of_both(kept_off(self), kept_off(before)))
            .flatten();

        let whole = Area::whole(self.heights.wide(), self.heights.deep());
        let bears = match (&self.bears, &before.bears) {
            (Some(bears), Some(before)) => bears.differs_in(before),
            (None, None) => None,
            _ => Some(whole),
        };

        let pierced = pierced_otherwise_in(self.holes(), before.holes());

        [
            self.heights.differs_in(&before.heights),
            roads,
            bears,
            pierced,
        ]
        .into_iter()
        .fold(None, Area::of_both)
    }

    #[must_use]
    pub fn changed_to(
        &self,
        heights: Arc<Heights>,
        coverings: &[Covering],
        beside: Beside,
    ) -> (Self, Touched) {
        if !heights.is_as_large_as(&self.heights) {
            let whole = Area::whole(heights.wide(), heights.deep());
            let ground = Self::among(heights, self.lay, coverings, beside);

            return (ground, Touched::new(Some(whole), Sides::default()));
        }

        let risen = heights.differs_in(&self.heights);
        let within = Area::of_both(risen, self.relief.is_covered_otherwise_in(coverings));

        let rows = match risen {
            None => Arc::clone(&self.rows),

            Some(risen) => {
                let mut rows: Vec<Row> = Vec::with_capacity(self.rows.len());

                for (level, before) in (0..).zip(self.rows.iter()) {
                    rows.push(Row::of(&heights, level, rows.last(), Some((before, risen))));
                }

                rows.into()
            }
        };
        let relief = match within {
            None => Arc::clone(&self.relief),

            Some(_) => Arc::new(
                self.relief
                    .changed_in(Arc::clone(&heights), coverings, within),
            ),
        };
        let touched = Touched::new(within, beside.differs_from(&self.beside));

        let ground = Self {
            heights: Arc::clone(relief.heights()),
            relief,
            lay: self.lay,
            rows,
            beside,
            roads: Arc::clone(&self.roads),
            holes: self.holes.clone(),
            bears: self.bears.clone(),
        };

        (ground, touched)
    }

    pub const fn relief(&self) -> &Arc<Relief> {
        &self.relief
    }

    pub const fn beside(&self) -> &Beside {
        &self.beside
    }

    pub fn is_cut_as_before(&self, before: &Self, touched: &Touched, tile: TileId) -> bool {
        let [x, z] = tile.from();
        let around = (1 << tile.level).max(TEXELS_AROUND) + 1;
        let quads = [self.heights.wide() - 1, self.heights.deep() - 1];

        let read = Area {
            least: [x, z],
            most: [x + tile.across(), z + tile.across()],
        };

        !touched.reaches(quads, read, around)
            && self.hangs_by(tile).to_bits() == before.hangs_by(tile).to_bits()
    }

    pub const fn heights(&self) -> &Arc<Heights> {
        &self.heights
    }

    pub fn coverings(&self) -> &[Covering] {
        self.relief.coverings()
    }

    pub const fn lay(&self) -> Lay {
        self.lay
    }

    pub fn whole(&self) -> TileId {
        TileId {
            level: self.rows.len() as u32 - 1,
            x: 0,
            z: 0,
        }
    }

    pub fn parts_of(&self, of: TileId) -> impl Iterator<Item = TileId> {
        let finer = of.level.checked_sub(1);
        let row = finer.map(|level| &self.rows[level as usize]);

        finer.zip(row).into_iter().flat_map(move |(level, row)| {
            [(0, 0), (1, 0), (0, 1), (1, 1)]
                .map(|(right, down)| TileId {
                    level,
                    x: of.x * 2 + right,
                    z: of.z * 2 + down,
                })
                .into_iter()
                .filter(|tile| tile.x < row.wide && tile.z < row.deep)
        })
    }

    fn measured(&self, tile: TileId) -> Measured {
        self.rows
            .get(tile.level as usize)
            .and_then(|row| row.tile(tile.x, tile.z))
            .unwrap_or(Measured::NOTHING)
    }

    pub fn off_by(&self, tile: TileId) -> f32 {
        let its_rims = self.holes.as_ref().map_or(0.0, |holes| {
            holes.samples_off_by(tile) * self.lay.spacing(&self.heights)
        });

        self.stands_off_by(tile).max(its_rims)
    }

    fn stands_off_by(&self, tile: TileId) -> f32 {
        self.measured(tile).off_by * self.lay.rises
    }

    fn hangs_by(&self, tile: TileId) -> f32 {
        let off_by = self.stands_off_by(tile).max(self.stands_off_by(TileId {
            level: tile.level + 1,
            x: tile.x / 2,
            z: tile.z / 2,
        }));
        let quad = self.lay.spacing(&self.heights) * (1_u32 << tile.level) as f32;

        off_by * SKIRT_PAST_THE_ERROR + quad * SKIRT_IN_SPACINGS
    }

    pub fn metres_of_a_texel(&self, tile: TileId) -> f32 {
        self.lay.spacing(&self.heights) * (1_u32 << Self::coarseness(tile)) as f32
    }

    pub fn is_as_fine_as_it_is_known(tile: TileId) -> bool {
        Self::coarseness(tile) == 0
    }

    const fn coarseness(tile: TileId) -> u32 {
        tile.level.saturating_sub(FINEST_TEXELS_A_QUAD.ilog2())
    }

    pub fn around(&self, tile: TileId) -> [Vec3; 2] {
        let Measured {
            lowest, highest, ..
        } = self.measured(tile);
        let [x, z] = tile.from();

        let [end_x, end_z] = [x, z].map(|from| from + tile.across());

        [
            self.lay
                .place(&self.heights, x, z)
                .with_y(lowest * self.lay.rises),
            self.lay
                .place(&self.heights, end_x, end_z)
                .with_y(highest * self.lay.rises),
        ]
    }

    pub fn height_at(&self, x: f32, z: f32) -> Option<f32> {
        let height = self.height_as_if_whole(x, z)?;

        (!self.is_open_at(x, z)).then_some(height)
    }

    pub fn height_as_if_whole(&self, x: f32, z: f32) -> Option<f32> {
        self.lay.height_at(&self.heights, x, z)
    }

    fn is_open_at(&self, x: f32, z: f32) -> bool {
        self.holes.as_ref().is_some_and(|holes| {
            let half = self.size() * 0.5;
            let spacing = self.lay.spacing(&self.heights);

            holes.is_open_between((x + half.x) / spacing, (z + half.z) / spacing)
        })
    }

    pub fn size(&self) -> Vec3 {
        self.lay.size(&self.heights)
    }

    pub fn facing_at(&self, x: f32, z: f32) -> Option<Vec3> {
        let half = self.size() * 0.5;
        let spacing = self.lay.spacing(&self.heights);

        (x.abs() <= half.x && z.abs() <= half.z).then(|| {
            let [x, z] = [x + half.x, z + half.z].map(|along| (along / spacing).round() as u32);

            self.lean(
                x.min(self.heights.wide() - 1),
                z.min(self.heights.deep() - 1),
                1,
            )
            .normalize_or(Vec3::Y)
        })
    }

    pub fn lets_stand(&self, covering: &Covering, at: Vec2, height: f32, normal: Vec3) -> f32 {
        let half = self.size() * 0.5;
        let from_the_corner = at + Vec2::new(half.x, half.z);

        let across_it = from_the_corner / (Vec2::new(half.x, half.z) * 2.0);
        let degrees = normal.y.clamp(-1.0, 1.0).acos().to_degrees();

        if !self.bears_at(across_it) {
            return 0.0;
        }

        covering.lies(&self.lay, (from_the_corner, across_it), height, degrees)
    }

    fn bears_at(&self, across_it: Vec2) -> bool {
        self.bears.as_ref().is_none_or(|bears| {
            let along = |share: f32, samples: u32| share * (samples - 1) as f32;

            bears.between(
                along(across_it.x, bears.wide()),
                along(across_it.y, bears.deep()),
            ) > WHOLLY_BORNE
        })
    }

    fn lean(&self, x: u32, z: u32, step: u32) -> Vec3 {
        let heights = &self.heights;
        let lasts = [heights.wide() - 1, heights.deep() - 1];
        let is_at_an_edge = [x, z]
            .iter()
            .zip(lasts)
            .any(|(at, last)| *at == 0 || *at == last);
        let step = if is_at_an_edge { 1 } else { step };

        let spacing = self.lay.spacing(heights);
        let at = [x, z].map(i64::from);

        let toward = |axis: usize, by: i64| {
            let mut there = at;

            there[axis] += by;

            heights.beyond(&self.beside, there).map_or_else(
                || {
                    let held = there[axis].clamp(0, i64::from(lasts[axis]));
                    let mut there = at;

                    there[axis] = held;

                    let [x, z] = there.map(|at| at as u32);

                    (heights.at(x, z), (held - at[axis]).unsigned_abs() as u32)
                },
                |height| (height, step),
            )
        };
        let fall = |axis: usize| {
            let (from, before) = toward(axis, -i64::from(step));
            let (to, after) = toward(axis, i64::from(step));

            (from - to) * self.lay.rises / ((before + after).max(1) as f32 * spacing)
        };

        Vec3::new(fall(0), 1.0, fall(1)).normalize_or(Vec3::Y)
    }

    pub(super) fn stands(&self, x: u32, z: u32, step: u32) -> (Vec3, Vec3) {
        (self.lay.place(&self.heights, x, z), self.lean(x, z, step))
    }

    pub(super) fn cell(&self, level: usize, at: [i64; 2]) -> Cell {
        self.beside.cell(&self.relief, level, at)
    }

    pub fn cut(&self, tile: TileId) -> Option<Tile> {
        let heights = &self.heights;
        let step = 1 << tile.level;
        let [from_x, from_z] = tile.from();

        let quads = |from: u32, samples: u32| {
            (samples - 1)
                .saturating_sub(from)
                .div_ceil(step)
                .min(QUADS_ACROSS_A_TILE)
        };
        let [wide, deep] = [quads(from_x, heights.wide()), quads(from_z, heights.deep())];

        if wide == 0 || deep == 0 || self.is_all_open(tile) {
            return None;
        }

        let finest = 1 << tile.level.min(FINEST_TEXELS_A_QUAD.ilog2());
        let size = QUADS_ACROSS_A_TILE * finest + TEXELS_AROUND * 2;
        let spacing = self.lay.spacing(heights);

        let texels_a_metre = finest as f32 / (step as f32 * spacing * size as f32);
        let sample = |right: u32, down: u32| {
            [
                (from_x + right * step).min(heights.wide() - 1),
                (from_z + down * step).min(heights.deep() - 1),
            ]
        };
        let corner_at = |[x, z]: Sample, sunk: f32| {
            let (place, normal) = self.stands(x, z, step);
            let along = Vec3::X - normal * normal.x;
            let within = |from: u32, at: u32| {
                (TEXELS_AROUND as f32 + (at - from) as f32 * finest as f32 / step as f32)
                    / size as f32
            };

            Corner {
                position: (place - Vec3::Y * sunk).to_array(),
                normal: normal.to_array(),
                tangent: along.normalize_or(Vec3::X).extend(1.0).to_array(),
                at: [within(from_x, x), within(from_z, z)],
            }
        };

        let corner = |right: u32, down: u32, sunk: f32| corner_at(sample(right, down), sunk);
        let skirt = self.hangs_by(tile);

        let mut corners: Vec<Corner> = (0..=deep)
            .flat_map(|down| (0..=wide).map(move |right| (right, down)))
            .map(|(right, down)| corner(right, down, 0.0))
            .collect();
        let number = |[right, down]: [u32; 2]| down * (wide + 1) + right;

        let quads = (0..deep).flat_map(|down| (0..wide).map(move |right| [right, down]));
        let triangles = quads.flat_map(|[right, down]| {
            let [aside, below, across] =
                [[right + 1, down], [right, down + 1], [right + 1, down + 1]];

            [[[right, down], below, aside], [below, across, aside]]
        });

        let holes = self.holes.as_ref();
        let is_open = |[right, down]: [u32; 2]| {
            holes.is_some_and(|holes| holes.is_open_at(sample(right, down)))
        };
        let on_the_rim = |[solid, open]: [Sample; 2], sunk: f32| {
            let share = holes.map_or(0.0, |holes| holes.share_at_the_rim(solid, open));

            between([solid, open].map(|at| corner_at(at, sunk)), share)
        };

        let mut rims: HashMap<[Sample; 2], u32> = HashMap::new();

        let mut indices: Vec<u32> = match holes {
            None => triangles
                .flat_map(|triangle| triangle.map(number))
                .collect(),

            Some(holes) => {
                let mut left = Vec::new();

                for triangle in triangles {
                    let triangle = triangle.map(|[right, down]| sample(right, down));

                    holes.left_of(triangle, |spots| {
                        left.extend(spots.map(|spot| {
                            match spot {
                                Spot::Sample([x, z]) => number(
                                    [(x, from_x), (z, from_z)]
                                        .map(|(at, from)| (at - from).div_ceil(step)),
                                ),

                                Spot::Rim { solid, open } => {
                                    *rims.entry([solid, open]).or_insert_with(|| {
                                        corners.push(on_the_rim([solid, open], 0.0));
                                        corners.len() as u32 - 1
                                    })
                                }
                            }
                        }));
                    });
                }

                left
            }
        };

        let around: [Vec<(u32, u32)>; 4] = [
            (0..=wide).map(|right| (right, 0)).collect(),
            (0..=wide).rev().map(|right| (right, deep)).collect(),
            (0..=deep).rev().map(|down| (0, down)).collect(),
            (0..=deep).map(|down| (wide, down)).collect(),
        ];

        for edge in around {
            let first = corners.len() as u32;

            corners.extend(
                edge.iter()
                    .map(|(right, down)| corner(*right, *down, skirt)),
            );

            for (at, pair) in (first..).zip(edge.windows(2)) {
                let ends = [pair[0], pair[1]].map(|(right, down)| [right, down]);

                let mut above = ends.map(number);
                let mut below = [at, at + 1];

                let opens = match ends.map(is_open) {
                    [false, false] => None,
                    [true, true] => continue,
                    [false, true] => Some(1),
                    [true, false] => Some(0),
                };

                if let Some(opens) = opens {
                    let across = [1 - opens, opens].map(|end| {
                        let [right, down] = ends[end];

                        sample(right, down)
                    });

                    let Some(rim) = rims.get(&across) else {
                        continue;
                    };

                    above[opens] = *rim;
                    below[opens] = corners.len() as u32;
                    corners.push(on_the_rim(across, skirt));
                }

                let [[one, other], [under_one, under_other]] = [above, below];

                indices.extend([one, other, under_one, other, under_other, under_one]);
            }
        }

        let grid = Grid::around(corners.iter().map(|corner| corner.position))?;
        let [leans, first, second] = self.dressed(tile, size);

        Some(Tile {
            grid,
            corners: corners
                .iter()
                .flat_map(|corner| grid.packed(corner))
                .collect(),
            indices,
            leans,
            shares: [first, second],
            texels_a_metre,
        })
    }

    fn dressed(&self, tile: TileId, size: u32) -> [Texture; 3] {
        let coarseness = Self::coarseness(tile);
        let from = tile.from();

        let cells: Vec<Vec<Cell>> = (0..LEVELS_OF_A_TEXTURE)
            .map(|level| {
                let around = TEXELS_AROUND >> level;
                let [x, z] = from.map(|from| i64::from(from >> (coarseness + level)));

                (0..size >> level)
                    .flat_map(|down| (0..size >> level).map(move |right| (right, down)))
                    .map(|(right, down)| {
                        self.cell(
                            (coarseness + level) as usize,
                            [
                                x + i64::from(right) - i64::from(around),
                                z + i64::from(down) - i64::from(around),
                            ],
                        )
                    })
                    .collect()
            })
            .collect();
        let written = |pixel: fn(&Cell) -> [u8; 4]| {
            let levels: Vec<Vec<[u8; 4]>> = cells
                .iter()
                .map(|cells| cells.iter().map(pixel).collect())
                .collect();

            blocks(size, &levels)
        };

        const { assert!(MOST_LAID_OVER == 4) };

        [
            written(|cell| {
                let [x, z] = cell.normal.map(|part| stepped(part * 0.5 + 0.5));

                [x, z, 0, 255]
            }),
            written(|cell| [stepped(cell.shares[0]), stepped(cell.shares[1]), 0, 255]),
            written(|cell| [stepped(cell.shares[2]), stepped(cell.shares[3]), 0, 255]),
        ]
    }
}
