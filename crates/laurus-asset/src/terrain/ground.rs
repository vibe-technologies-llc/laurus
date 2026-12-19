use std::sync::Arc;

use glam::{Vec2, Vec3};
use laurus_core::{Coding, Corner, Grid};
use rayon::prelude::*;

use crate::{
    terrain::{
        Covering, Heights, Lay, MOST_LAID_OVER,
        heights::over_the_two_triangles,
        relief::{Cell, Relief},
    },
    texture::{Texture, in_blocks},
};

pub const QUADS_ACROSS_A_TILE: u32 = 64;
const FINEST_TEXELS_A_QUAD: u32 = 4;
const TEXELS_AROUND: u32 = 4;
const LEVELS_OF_A_TEXTURE: u32 = 3;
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

struct Row {
    wide: u32,
    deep: u32,
    tiles: Vec<Measured>,
}

pub struct Ground {
    heights: Arc<Heights>,
    lay: Lay,
    relief: Relief,
    rows: Vec<Row>,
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

fn measured(heights: &Heights, level: u32, x: u32, z: u32, finer: Option<&Row>) -> Measured {
    let step = 1 << level;
    let [last_x, last_z] = [heights.wide() - 1, heights.deep() - 1];
    let id = TileId { level, x, z };
    let [from_x, from_z] = id.from();

    let [to_x, to_z] = [
        (from_x + id.across()).min(last_x),
        (from_z + id.across()).min(last_z),
    ];
    let below = finer.map(|finer| {
        [(0, 0), (1, 0), (0, 1), (1, 1)]
            .into_iter()
            .filter_map(|(right, down)| finer.tile(x * 2 + right, z * 2 + down))
            .fold(Measured::NOTHING, Measured::with)
    });

    if level == 0 {
        return (from_z..=to_z)
            .flat_map(|z| (from_x..=to_x).map(move |x| heights.at(x, z)))
            .fold(Measured::NOTHING, |measured, height| {
                measured.with(Measured {
                    off_by: 0.0,
                    lowest: height,
                    highest: height,
                })
            });
    }

    let mut off_by: f32 = 0.0;

    for z in from_z..=to_z {
        let top = (z / step * step).min(last_z);
        let bottom = (top + step).min(last_z);

        let down = (z - top) as f32 / (bottom - top).max(1) as f32;

        for left in (from_x..to_x).step_by(step as usize) {
            let right = (left + step).min(last_x);
            let corners = [
                [heights.at(left, top), heights.at(right, top)],
                [heights.at(left, bottom), heights.at(right, bottom)],
            ];

            for x in left..=right {
                let along = (x - left) as f32 / (right - left) as f32;
                let drawn = over_the_two_triangles(corners, along, down);

                off_by = off_by.max((heights.at(x, z) - drawn).abs());
            }
        }
    }

    below.unwrap_or(Measured::NOTHING).with(Measured {
        off_by,
        ..Measured::NOTHING
    })
}

impl Row {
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

fn stepped(part: f32) -> u8 {
    (part.clamp(0.0, 1.0) * 255.0).round() as u8
}

impl Ground {
    pub fn of(heights: Arc<Heights>, lay: Lay, coverings: &[Covering]) -> Self {
        let quads = [heights.wide() - 1, heights.deep() - 1];
        let mut rows: Vec<Row> = Vec::new();

        for level in 0.. {
            let across = QUADS_ACROSS_A_TILE << level;
            let [wide, deep] = quads.map(|quads| quads.div_ceil(across));

            let tiles = (0..wide * deep)
                .into_par_iter()
                .map(|tile| measured(&heights, level, tile % wide, tile / wide, rows.last()))
                .collect();

            rows.push(Row { wide, deep, tiles });

            if wide == 1 && deep == 1 {
                break;
            }
        }

        Self {
            relief: Relief::of(Arc::clone(&heights), lay, coverings),
            heights,
            lay,
            rows,
        }
    }

    pub fn covered_by(&self, coverings: &[Covering]) -> Self {
        Self::of(Arc::clone(&self.heights), self.lay, coverings)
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
        self.measured(tile).off_by * self.lay.rises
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
        self.lay.height_at(&self.heights, x, z)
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

        covering.lies(&self.lay, (from_the_corner, across_it), height, degrees)
    }

    fn lean(&self, x: u32, z: u32, step: u32) -> Vec3 {
        let heights = &self.heights;
        let [left, right] = [x.saturating_sub(step), (x + step).min(heights.wide() - 1)];
        let [near, far] = [z.saturating_sub(step), (z + step).min(heights.deep() - 1)];
        let spacing = self.lay.spacing(heights);
        let fall = |from: f32, to: f32, samples: u32| {
            (from - to) * self.lay.rises / (samples.max(1) as f32 * spacing)
        };

        Vec3::new(
            fall(heights.at(left, z), heights.at(right, z), right - left),
            1.0,
            fall(heights.at(x, near), heights.at(x, far), far - near),
        )
        .normalize_or(Vec3::Y)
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

        if wide == 0 || deep == 0 {
            return None;
        }

        let finest = 1 << tile.level.min(FINEST_TEXELS_A_QUAD.ilog2());
        let size = QUADS_ACROSS_A_TILE * finest + TEXELS_AROUND * 2;
        let spacing = self.lay.spacing(heights);

        let texels_a_metre = finest as f32 / (step as f32 * spacing * size as f32);
        let sample = |right: u32, down: u32| {
            (
                (from_x + right * step).min(heights.wide() - 1),
                (from_z + down * step).min(heights.deep() - 1),
            )
        };
        let corner = |right: u32, down: u32, sunk: f32| {
            let (x, z) = sample(right, down);

            let normal = self.lean(x, z, step);
            let along = Vec3::X - normal * normal.x;
            let within = |from: u32, at: u32| {
                (TEXELS_AROUND as f32 + (at - from) as f32 * finest as f32 / step as f32)
                    / size as f32
            };

            Corner {
                position: (self.lay.place(heights, x, z) - Vec3::Y * sunk).to_array(),
                normal: normal.to_array(),
                tangent: along.normalize_or(Vec3::X).extend(1.0).to_array(),
                at: [within(from_x, x), within(from_z, z)],
            }
        };
        let off_by = self.off_by(tile).max(self.off_by(TileId {
            level: tile.level + 1,
            x: tile.x / 2,
            z: tile.z / 2,
        }));
        let skirt = off_by * SKIRT_PAST_THE_ERROR + spacing * step as f32 * SKIRT_IN_SPACINGS;

        let mut corners: Vec<Corner> = (0..=deep)
            .flat_map(|down| (0..=wide).map(move |right| (right, down)))
            .map(|(right, down)| corner(right, down, 0.0))
            .collect();
        let mut indices: Vec<u32> = (0..deep)
            .flat_map(|down| (0..wide).map(move |right| down * (wide + 1) + right))
            .flat_map(|near| {
                let [aside, below, across] = [near + 1, near + wide + 1, near + wide + 2];

                [near, below, aside, below, across, aside]
            })
            .collect();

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
                let [one, other] =
                    [pair[0], pair[1]].map(|(right, down)| down * (wide + 1) + right);

                indices.extend([one, other, at, other, at + 1, at]);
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
                let [x, z] = from.map(|from| from >> (coarseness + level));

                (0..size >> level)
                    .flat_map(|down| (0..size >> level).map(move |right| (right, down)))
                    .map(|(right, down)| {
                        self.relief.cell(
                            (coarseness + level) as usize,
                            (x + right).saturating_sub(around),
                            (z + down).saturating_sub(around),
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
