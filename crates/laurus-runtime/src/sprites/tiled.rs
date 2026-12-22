use glam::{DVec2, DVec3, Vec3};
use laurus_asset::Laid;
use laurus_core::{Corner, Grid};
use laurus_scene::{Standing, Tiles};

pub const TILES_A_CHUNK: u32 = 16;
pub const LEAST_TEXELS_ACROSS_A_TILE: u32 = 4;
const TWO_TRIANGLES: [u32; 6] = [0, 1, 2, 0, 2, 3];
const MOST_CHUNKS_WITHOUT_A_SIGHT: u32 = 64;
const TEXELS_INSET_WHEN_SMOOTH: f32 = 0.5;
const COARSEST_TEXELS_INSET_WHEN_NEAREST: f32 = 1.0 / 64.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub middle: DVec2,
    pub half: DVec2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Chunks {
    pub from: [u32; 2],
    pub to: [u32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tileset {
    Whole {
        wide: u32,
        high: u32,
        pixels: u32,
        inset: f32,
    },
    Laid(Laid),
}

pub struct Cut {
    pub grid: Grid,
    pub corners: Vec<u8>,
    pub indices: Vec<u32>,
    pub past_the_set: Vec<u32>,
}

impl Seen {
    #[must_use]
    pub fn grown_by(&self, share: f64) -> Self {
        Self {
            middle: self.middle,
            half: self.half * (1.0 + 2.0 * share),
        }
    }

    fn corners(&self) -> [DVec3; 4] {
        [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
            .map(|[x, y]| (self.middle + self.half * DVec2::new(x, y)).extend(0.0))
    }
}

pub fn chunks_of(tiles: &Tiles) -> [u32; 2] {
    [tiles.wide(), tiles.high()].map(|side| (side as u32).div_ceil(TILES_A_CHUNK))
}

impl Chunks {
    pub fn all_of(tiles: &Tiles) -> Self {
        let [wide, high] = chunks_of(tiles);

        Self {
            from: [0, 0],
            to: [
                wide.min(MOST_CHUNKS_WITHOUT_A_SIGHT),
                high.min(MOST_CHUNKS_WITHOUT_A_SIGHT),
            ],
        }
    }

    pub fn seen_in(tiles: &Tiles, metres: f32, standing: &Standing, seen: &Seen) -> Self {
        let [wide, high] = chunks_of(tiles);
        let back = standing.turned.inverse().as_dmat3();
        let metres_a_chunk = f64::from(metres) * f64::from(TILES_A_CHUNK);

        let within = seen.corners().map(|corner| {
            let local = back * (corner - standing.at);

            DVec2::new(local.x, -local.y) / metres_a_chunk
        });
        let least = within.iter().copied().fold(DVec2::INFINITY, DVec2::min);
        let most = within.iter().copied().fold(DVec2::NEG_INFINITY, DVec2::max);

        let clamped = |at: f64, most: u32| at.clamp(0.0, f64::from(most)) as u32;

        Self {
            from: [
                clamped(least.x.floor(), wide),
                clamped(least.y.floor(), high),
            ],
            to: [clamped(most.x.ceil(), wide), clamped(most.y.ceil(), high)],
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.from[0] >= self.to[0] || self.from[1] >= self.to[1]
    }

    pub const fn holds(&self, other: &Self) -> bool {
        other.is_empty()
            || (self.from[0] <= other.from[0]
                && self.from[1] <= other.from[1]
                && self.to[0] >= other.to[0]
                && self.to[1] >= other.to[1])
    }

    pub const fn has(&self, [across, down]: [u32; 2]) -> bool {
        across >= self.from[0] && across < self.to[0] && down >= self.from[1] && down < self.to[1]
    }

    pub fn each(&self) -> impl Iterator<Item = [u32; 2]> + use<> {
        let [from, to] = [self.from, self.to];

        (from[1]..to[1]).flat_map(move |down| (from[0]..to[0]).map(move |across| [across, down]))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Windows(Vec<Chunks>);

impl Windows {
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(Chunks::is_empty)
    }

    pub fn holds(&self, other: &Self) -> bool {
        other
            .0
            .iter()
            .all(|wanted| wanted.is_empty() || self.0.iter().any(|window| window.holds(wanted)))
    }

    pub fn has(&self, chunk: [u32; 2]) -> bool {
        self.0.iter().any(|window| window.has(chunk))
    }

    pub fn each(&self) -> impl Iterator<Item = [u32; 2]> + use<'_> {
        self.0.iter().enumerate().flat_map(|(number, window)| {
            let before = &self.0[..number];

            window
                .each()
                .filter(move |chunk| !before.iter().any(|before| before.has(*chunk)))
        })
    }
}

impl FromIterator<Chunks> for Windows {
    fn from_iter<I: IntoIterator<Item = Chunks>>(windows: I) -> Self {
        Self(windows.into_iter().collect())
    }
}

pub fn chunk_at(metres: f32, [across, down]: [u32; 2]) -> Vec3 {
    let side = metres * TILES_A_CHUNK as f32;

    Vec3::new(across as f32 * side, -(down as f32) * side, 0.0)
}

pub fn levels_keeping_tiles_apart(
    [across, down]: [u32; 2],
    [wide, high]: [u32; 2],
    levels: usize,
) -> usize {
    let keeps_apart = |level: usize| {
        let step = 1_u32.checked_shl(level as u32).unwrap_or(0);

        step != 0
            && [across, down, wide, high]
                .iter()
                .all(|side| side.is_multiple_of(step))
            && across.min(down) / step >= LEAST_TEXELS_ACROSS_A_TILE
    };

    1 + (1..levels).take_while(|level| keeps_apart(*level)).count()
}

pub fn texels_inset(nearest: bool, levels: usize) -> f32 {
    if nearest {
        2.0_f32.powi(levels.saturating_sub(1) as i32) * COARSEST_TEXELS_INSET_WHEN_NEAREST
    } else {
        TEXELS_INSET_WHEN_SMOOTH
    }
}

impl Tileset {
    pub fn smooth(wide: u32, high: u32, pixels: u32) -> Self {
        Self::Whole {
            wide,
            high,
            pixels,
            inset: texels_inset(false, 1),
        }
    }

    pub fn nearest(wide: u32, high: u32, pixels: u32, levels: usize) -> Self {
        Self::Whole {
            wide,
            high,
            pixels,
            inset: texels_inset(true, levels),
        }
    }

    fn corners_of(&self, tile: u32) -> Option<[[f32; 2]; 2]> {
        let (wide, high, pixels, inset) = match *self {
            Self::Laid(laid) => return laid.corners_of(tile),

            Self::Whole {
                wide,
                high,
                pixels,
                inset,
            } => (wide, high, pixels.max(1), inset),
        };

        let [across, down] = [wide / pixels, high / pixels];

        if tile >= across.saturating_mul(down) {
            return None;
        }

        let [column, row] = [tile % across, tile / across];
        let [wide, high] = [wide, high].map(|side| side as f32);

        let from = [
            (column * pixels) as f32 + inset,
            (row * pixels) as f32 + inset,
        ];
        let to = [
            ((column + 1) * pixels) as f32 - inset,
            ((row + 1) * pixels) as f32 - inset,
        ];

        Some([
            [from[0] / wide, from[1] / high],
            [to[0] / wide, to[1] / high],
        ])
    }
}

pub fn cut(tiles: &Tiles, metres: f32, tileset: Tileset, [across, down]: [u32; 2]) -> Option<Cut> {
    let half = metres * TILES_A_CHUNK as f32 * 0.5;
    let grid = Grid {
        centre: [half, -half, 0.0],
        half,
    };
    let first = [across, down].map(|chunk| (chunk * TILES_A_CHUNK) as usize);

    let mut cut = Cut {
        grid,
        corners: Vec::new(),
        indices: Vec::new(),
        past_the_set: Vec::new(),
    };

    for row in 0..TILES_A_CHUNK as usize {
        for column in 0..TILES_A_CHUNK as usize {
            let Some(tile) = tiles.at(first[0] + column, first[1] + row) else {
                continue;
            };
            let Some([from, to]) = tileset.corners_of(tile) else {
                cut.past_the_set.push(tile);

                continue;
            };
            let [left, top] = [column as f32 * metres, -(row as f32) * metres];
            let first_corner = (cut.corners.len() / laurus_core::BYTES_OF_A_CORNER) as u32;

            let corners = [
                ([left, top], [from[0], from[1]]),
                ([left + metres, top], [to[0], from[1]]),
                ([left + metres, top - metres], [to[0], to[1]]),
                ([left, top - metres], [from[0], to[1]]),
            ];

            for ([x, y], at) in corners {
                cut.corners.extend(grid.packed(&Corner {
                    position: [x, y, 0.0],
                    normal: Vec3::Z.to_array(),
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    at,
                }));
            }

            cut.indices
                .extend(TWO_TRIANGLES.map(|corner| first_corner + corner));
        }
    }

    (!cut.indices.is_empty()).then_some(cut)
}

pub fn quad(flips: [bool; 2], [from, to]: [[f32; 2]; 2]) -> (Grid, Vec<u8>) {
    let grid = Grid {
        centre: [0.0; 3],
        half: 0.5,
    };
    let [across, up] = flips;
    let [left, right] = if across {
        [to[0], from[0]]
    } else {
        [from[0], to[0]]
    };
    let [top, bottom] = if up {
        [to[1], from[1]]
    } else {
        [from[1], to[1]]
    };

    let tangent = [
        if across { -1.0 } else { 1.0 },
        0.0,
        0.0,
        if across == up { 1.0 } else { -1.0 },
    ];

    let corners = [
        ([-0.5, 0.5], [left, top]),
        ([0.5, 0.5], [right, top]),
        ([0.5, -0.5], [right, bottom]),
        ([-0.5, -0.5], [left, bottom]),
    ]
    .into_iter()
    .flat_map(|([x, y], at)| {
        grid.packed(&Corner {
            position: [x, y, 0.0],
            normal: Vec3::Z.to_array(),
            tangent,
            at,
        })
    })
    .collect();

    (grid, corners)
}

pub const fn two_triangles() -> &'static [u32] {
    &TWO_TRIANGLES
}
