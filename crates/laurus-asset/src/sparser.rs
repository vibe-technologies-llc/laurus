mod loose;

use std::collections::{HashMap, HashSet, hash_map::Entry};

use glam::{Mat3, Vec3, Vec4};
use laurus_core::{BYTES_OF_A_CORNER, Beside, Corner, Grid, Hierarchy};

use crate::{
    model::{Follows, Mesh, Model},
    sparser::loose::Loose,
};

const FEWEST_PIECES: usize = 8;
const MOST_WIDENED: f32 = 4096.0;
const AS_GOOD_AS_ASKED: f32 = 1.25;
const STEPS_TO_THE_LONGEST_AXIS: u32 = 12;
const HALVINGS: u32 = 48;
const REACHES_ACROSS: f32 = 0.2;
const IS_FLAT: f32 = 0.3;
const FEWEST_TRIANGLES: usize = 24;
const CELLS_ACROSS: [u32; 2] = [2, 512];

pub struct Joined {
    of: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
struct Piece {
    triangles: Vec<[u32; 3]>,
    area: f32,
    toward: Vec3,
    middle: Vec3,
}

struct Axes {
    middle: Vec3,
    longest: Vec3,
    aside: Option<Vec3>,
    length: f32,
    width: f32,
}

impl Joined {
    pub fn root(&mut self, mut one: u32) -> u32 {
        while self.of[one as usize] != one {
            let above = self.of[one as usize];

            self.of[one as usize] = self.of[above as usize];
            one = above;
        }

        one
    }

    fn join(&mut self, one: u32, other: u32) {
        let [one, other] = [self.root(one), self.root(other)];

        self.of[one.max(other) as usize] = one.min(other);
    }
}

fn corners_of(mesh: &Mesh) -> Vec<Corner> {
    mesh.corners
        .as_chunks::<BYTES_OF_A_CORNER>()
        .0
        .iter()
        .map(|corner| mesh.grid.unpacked(corner))
        .collect()
}

fn packed(corners: &[Corner], loose: &Loose, indices: Vec<u32>, material: u32) -> Option<Mesh> {
    let grid = Grid::around(corners.iter().map(|corner| corner.position))?;

    let mesh = Mesh {
        grid,
        corners: corners
            .iter()
            .flat_map(|corner| grid.packed(corner))
            .collect(),
        indices,
        material,
        holds: Vec::new(),
        besides: loose.packed(),
        clumps: Vec::new(),
        hierarchy: Hierarchy::default(),
        morphs: Vec::new(),
    };

    Some(mesh.in_one_clump())
}

fn pieces_of(corners: &[Corner], indices: &[u32]) -> Vec<Piece> {
    let mut first_at = HashMap::new();

    let welded: Vec<u32> = (0..)
        .zip(corners)
        .map(|(index, corner)| {
            *first_at
                .entry(corner.position.map(f32::to_bits))
                .or_insert(index)
        })
        .collect();
    let (triangles, _) = indices.as_chunks::<3>();

    let of_places: Vec<[u32; 3]> = triangles
        .iter()
        .map(|triangle| triangle.map(|corner| welded[corner as usize]))
        .collect();
    let mut joined = joined_by_their_triangles(corners.len(), &of_places);

    let mut numbers = HashMap::new();
    let mut pieces: Vec<Piece> = Vec::new();

    for triangle in triangles {
        let root = joined.root(welded[triangle[0] as usize]);
        let number = *numbers.entry(root).or_insert_with(|| {
            pieces.push(Piece::default());

            pieces.len() - 1
        });

        let [a, b, c] = triangle.map(|corner| Vec3::from(corners[corner as usize].position));

        let crossed = (b - a).cross(c - a) * 0.5;
        let piece = &mut pieces[number];

        piece.triangles.push(*triangle);
        piece.area += crossed.length();
        piece.toward += crossed;
        piece.middle += (a + b + c) / 3.0 * crossed.length();
    }

    for piece in &mut pieces {
        if piece.area > 0.0 {
            piece.middle /= piece.area;
        }
    }

    pieces
}

fn kept_with(pieces: &[Piece], share: f32) -> Vec<f32> {
    let all: usize = pieces.iter().map(|piece| piece.triangles.len()).sum();
    let wanted = all as f32 * share.clamp(0.0, 1.0);
    let chance = |by: f32, piece: &Piece| (piece.area * by).clamp(1.0 / MOST_WIDENED, 1.0);
    let expected = |by: f32| -> f32 {
        pieces
            .iter()
            .map(|piece| chance(by, piece) * piece.triangles.len() as f32)
            .sum()
    };
    let smallest = pieces
        .iter()
        .map(|piece| piece.area)
        .filter(|area| *area > 0.0)
        .fold(f32::INFINITY, f32::min);

    let [mut least, mut most] = [0.0, 1.0 / smallest.max(f32::MIN_POSITIVE)];

    for _ in 0..HALVINGS {
        let middle = (least + most) * 0.5;

        if expected(middle) > wanted {
            most = middle;
        } else {
            least = middle;
        }
    }

    pieces.iter().map(|piece| chance(least, piece)).collect()
}

fn order_of(number: usize) -> u64 {
    let mut mixed = (number as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x5bd1_e995;

    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);

    mixed ^ (mixed >> 31)
}

fn chosen(chances: &[f32]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..chances.len()).collect();

    order.sort_by_key(|number| order_of(*number));

    let mut together = 0.5_f64;

    let mut chosen: Vec<usize> = order
        .into_iter()
        .filter(|number| {
            let before = together.floor();

            together += f64::from(chances[*number]);

            chances[*number] >= 1.0 || together.floor() > before
        })
        .collect();

    chosen.sort_unstable();

    chosen
}

impl Axes {
    fn of(piece: &Piece, corners: &[Corner]) -> Self {
        let places = || {
            piece
                .triangles
                .iter()
                .flatten()
                .map(|corner| Vec3::from(corners[*corner as usize].position) - piece.middle)
        };
        let spread = places().fold(Mat3::ZERO, |spread, place| {
            spread + Mat3::from_cols(place * place.x, place * place.y, place * place.z)
        });
        let widest = [0, 1, 2]
            .map(|column| spread.col(column))
            .into_iter()
            .max_by(|one, other| one.length_squared().total_cmp(&other.length_squared()))
            .unwrap_or(Vec3::Y);

        let longest = (0..STEPS_TO_THE_LONGEST_AXIS)
            .fold(widest.normalize_or(Vec3::Y), |along, _| {
                (spread * along).normalize_or(along)
            });
        let across = |axis: Vec3| {
            let reach = places().fold([0.0_f32; 2], |reach, place| {
                let along = place.dot(axis);

                [reach[0].min(along), reach[1].max(along)]
            });

            reach[1] - reach[0]
        };
        let aside = (piece.toward.length() > piece.area * IS_FLAT)
            .then(|| piece.toward.cross(longest).try_normalize())
            .flatten();

        Self {
            middle: piece.middle,
            longest,
            aside,
            length: across(longest),
            width: across(aside.unwrap_or_else(|| longest.any_orthonormal_vector())),
        }
    }

    fn widened(&self, by: f32, reach: f32) -> impl Fn(Vec3) -> Vec3 + use<> {
        let may_grow = reach * REACHES_ACROSS / self.length.max(f32::MIN_POSITIVE);
        let longer = by.sqrt().min(may_grow).max(1.0);

        let wider =
            (by / longer).min((self.length * longer / self.width.max(f32::MIN_POSITIVE)).max(1.0));
        let Self {
            middle,
            longest,
            aside,
            ..
        } = *self;

        move |place| {
            let from = place - middle;
            let along = longest * from.dot(longest);

            let across = match aside {
                Some(aside) => aside * from.dot(aside) * (wider - 1.0),
                None => (from - along) * (wider.sqrt() - 1.0),
            };

            place + along * (longer - 1.0) + across
        }
    }
}

type Cell = [u32; 3];

#[derive(Default)]
struct Merged {
    position: Vec3,
    normal: Vec3,
    tangent: Vec3,
    handed: f32,
    at: [f32; 2],
    count: f32,
}

impl Merged {
    fn adds(&mut self, corner: &Corner) {
        let [x, y, z, handed] = corner.tangent;

        self.normal += Vec3::from(corner.normal);
        self.tangent += Vec3::new(x, y, z);
        self.handed += handed;
        self.at = [self.at[0] + corner.at[0], self.at[1] + corner.at[1]];
        self.count += 1.0;
    }

    fn corner(&self, position: Vec3) -> Corner {
        let normal = self.normal.normalize_or(Vec3::Y);
        let along = self
            .tangent
            .reject_from(normal)
            .normalize_or(normal.any_orthonormal_vector());

        Corner {
            position: position.to_array(),
            normal: normal.to_array(),
            tangent: along.extend(1.0_f32.copysign(self.handed)).to_array(),
            at: self.at.map(|at| at / self.count),
        }
    }
}

pub fn joined_by_their_triangles(corners: usize, triangles: &[[u32; 3]]) -> Joined {
    let mut joined = Joined {
        of: (0..corners as u32).collect(),
    };

    for [a, b, c] in triangles {
        joined.join(*a, *b);
        joined.join(*b, *c);
    }

    joined
}

fn gathered(
    corners: &[Corner],
    loose: &Loose,
    indices: &[u32],
    grid: Grid,
    cells: u32,
) -> (Vec<Corner>, Loose, Vec<u32>) {
    let (triangles, _) = indices.as_chunks::<3>();
    let mut sheets = joined_by_their_triangles(corners.len(), triangles);
    let least = Vec3::from(grid.centre) - grid.half;
    let across = grid.half * 2.0 / cells as f32;

    let cell_of = |corner: u32| -> Cell {
        let place = (Vec3::from(corners[corner as usize].position) - least) / across;

        place
            .to_array()
            .map(|along| (along.max(0.0) as u32).min(cells - 1))
    };
    let faces = |corner: u32| {
        let normal = Vec3::from(corners[corner as usize].normal);
        let longest = normal.abs().max_position();

        (longest, normal[longest] < 0.0)
    };

    let mut places: HashMap<Cell, (Vec3, f32)> = HashMap::new();

    for (corner, number) in corners.iter().zip(0..) {
        let (sum, count) = places.entry(cell_of(number)).or_default();

        *sum += Vec3::from(corner.position);
        *count += 1.0;
    }

    let mut numbers = HashMap::new();
    let mut merged: Vec<Merged> = Vec::new();
    let mut mingled = loose.another();

    let becomes: Vec<u32> = (0..corners.len() as u32)
        .map(|corner| {
            let cell = cell_of(corner);
            let key = (cell, sheets.root(corner), faces(corner));

            let number = match numbers.entry(key) {
                Entry::Occupied(known) => *known.get(),

                Entry::Vacant(new) => {
                    let (sum, count) = places[&cell];

                    merged.push(Merged {
                        position: sum / count,
                        ..Merged::default()
                    });
                    mingled.takes_nothing_yet();

                    *new.insert(merged.len() as u32 - 1)
                }
            };

            merged[number as usize].adds(&corners[corner as usize]);
            mingled.adds(number as usize, loose, corner as usize);

            number
        })
        .collect();

    for (number, merged) in merged.iter().enumerate() {
        mingled.shares_among(number, merged.count);
    }

    let mut laid = HashSet::new();

    let indices = triangles
        .iter()
        .filter(|triangle| {
            let mut cells = triangle.map(cell_of);

            let is_flat = cells[0] == cells[1] || cells[1] == cells[2] || cells[0] == cells[2];
            let least = (0..3).min_by_key(|corner| cells[*corner]).unwrap_or(0);

            cells.rotate_left(least);

            !is_flat && laid.insert(cells)
        })
        .flatten()
        .map(|corner| becomes[*corner as usize])
        .collect();

    (
        merged
            .iter()
            .map(|merged| merged.corner(merged.position))
            .collect(),
        mingled,
        indices,
    )
}

fn without_the_unused(
    corners: &[Corner],
    loose: &Loose,
    indices: &mut [u32],
) -> (Vec<Corner>, Loose) {
    let mut again = HashMap::new();
    let mut kept = Vec::new();
    let mut kept_loose = loose.another();

    for index in indices {
        *index = *again.entry(*index).or_insert_with(|| {
            kept.push(corners[*index as usize]);
            kept_loose.takes_as_it_is(loose, *index as usize);

            kept.len() as u32 - 1
        });
    }

    (kept, kept_loose)
}

impl Mesh {
    pub fn lighter(&self, share: f32) -> Option<Self> {
        let Some(sparser) = self.sparser(share) else {
            return self.coarser(share);
        };
        let wanted = self.triangles() as f32 * share;

        let left = wanted / sparser.triangles().max(1) as f32;

        if left * AS_GOOD_AS_ASKED < 1.0
            && let Some(coarser) = sparser.coarser(left)
        {
            return Some(coarser);
        }

        Some(sparser)
    }

    pub fn coarser(&self, share: f32) -> Option<Self> {
        let corners = corners_of(self);
        let loose = Loose::of(self, corners.len());
        let wanted = ((self.triangles() as f32 * share) as usize).max(FEWEST_TRIANGLES);

        if wanted >= self.triangles() {
            return None;
        }

        let [mut fewest, mut most] = CELLS_ACROSS;

        while most - fewest > 1 {
            let cells = fewest.midpoint(most);
            let (_, _, indices) = gathered(&corners, &loose, &self.indices, self.grid, cells);

            if indices.len() / 3 > wanted {
                most = cells;
            } else {
                fewest = cells;
            }
        }

        let (corners, loose, mut indices) =
            gathered(&corners, &loose, &self.indices, self.grid, fewest);

        let (corners, loose) = without_the_unused(&corners, &loose, &mut indices);

        packed(&corners, &loose, indices, self.material)
    }

    pub fn sparser(&self, share: f32) -> Option<Self> {
        let corners = corners_of(self);
        let pieces = pieces_of(&corners, &self.indices);

        if pieces.len() < FEWEST_PIECES || share >= 1.0 {
            return None;
        }

        let chances = kept_with(&pieces, share);
        let reach = self.grid.half * 2.0;
        let loose = Loose::of(self, corners.len());
        let mut kept = Vec::new();
        let mut kept_loose = loose.another();
        let mut indices = Vec::new();

        for number in chosen(&chances) {
            let piece = &pieces[number];
            let widened = Axes::of(piece, &corners).widened(1.0 / chances[number], reach);
            let mut again = HashMap::new();

            for corner in piece.triangles.iter().flatten() {
                indices.push(*again.entry(*corner).or_insert_with(|| {
                    kept_loose.takes_as_it_is(&loose, *corner as usize);

                    let corner = corners[*corner as usize];

                    kept.push(Corner {
                        position: widened(Vec3::from(corner.position)).to_array(),
                        ..corner
                    });

                    kept.len() as u32 - 1
                }));
            }
        }

        packed(&kept, &kept_loose, indices, self.material)
    }

    pub const fn triangles(&self) -> usize {
        self.indices.len() / 3
    }
}

fn all_beside<'a>(meshes: impl Iterator<Item = &'a Mesh>) -> Beside {
    meshes.fold(Beside::NOTHING, |all, mesh| Beside {
        is_tinted: all.is_tinted || mesh.besides.what.is_tinted,
        sets: all.sets.max(mesh.besides.what.sets),
    })
}

impl Model {
    pub fn as_one_thing(&self) -> Vec<Mesh> {
        (0..self.materials.len() as u32)
            .filter_map(|material| {
                let placed = || {
                    self.placings
                        .iter()
                        .filter(|placing| !matches!(placing.follows, Follows::Skin(_)))
                        .map(|placing| (placing, &self.meshes[placing.mesh as usize]))
                        .filter(|(_, mesh)| mesh.material == material)
                };

                let mut corners = Vec::new();
                let mut loose = Loose::empty(all_beside(placed().map(|(_, mesh)| mesh)));
                let mut indices = Vec::new();

                let at_rest = self.rig.weights_at_rest();

                for (placing, mesh) in placed() {
                    let weights = placing
                        .morphs
                        .and_then(|first| at_rest.get(first as usize..))
                        .unwrap_or_default();
                    let column = |column: usize| Vec3::from(placing.rows.map(|row| row[column]));
                    let turned = Mat3::from_cols(column(0), column(1), column(2));
                    let is_mirrored = turned.determinant() < 0.0;
                    let facing = turned.inverse().transpose();
                    let first = corners.len() as u32;

                    corners.extend(mesh.weighed(weights).into_iter().zip(0..).map(
                        |(corner, number)| {
                            loose.takes(mesh, number, corner.at);

                            let [x, y, z, handed] = corner.tangent;

                            let along = turned * Vec3::new(x, y, z);

                            Corner {
                                position: (turned * Vec3::from(corner.position) + column(3))
                                    .to_array(),
                                normal: (facing * Vec3::from(corner.normal))
                                    .normalize_or(Vec3::Y)
                                    .to_array(),
                                tangent: Vec4::from((
                                    along.normalize_or(Vec3::X),
                                    if is_mirrored { -handed } else { handed },
                                ))
                                .to_array(),
                                at: corner.at,
                            }
                        },
                    ));
                    indices.extend(
                        mesh.indices
                            .as_chunks::<3>()
                            .0
                            .iter()
                            .flat_map(|[a, b, c]| {
                                let turned_round = if is_mirrored { [a, c, b] } else { [a, b, c] };

                                turned_round.map(|corner| corner + first)
                            }),
                    );
                }

                packed(&corners, &loose, indices, material)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
