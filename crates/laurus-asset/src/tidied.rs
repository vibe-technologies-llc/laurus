mod clumped;
mod leaning;
pub mod moves;
pub mod ordered;

use std::{
    collections::{HashMap, HashSet},
    iter::Sum,
    ops::Add,
    path::Path,
};

use glam::Vec3;
use laurus_core::{
    BYTES_OF_A_CORNER, BYTES_OF_A_HOLD, Besides, Corner, Grid, Hierarchy, Morph, packed_spot,
    unpacked_spot,
};
use rayon::prelude::*;

use crate::{
    model::{Clump, Coat, Cut, Material, Mesh, Textured},
    tidied::{
        moves::{Moves, OfAMorph, Shifted, Spread},
        ordered::{Renumbered, misses},
    },
};

const ANY_WAY: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const THE_CORNERS_OWN_SET: u8 = 0;
const BYTES_OF_AN_INDEX: usize = 4;
const STEPS_OF_A_REPEAT: f32 = 65_536.0;
const STEPS_ARE_WIDER_FROM: f32 = 256.0;

type PackedCorner = [u8; BYTES_OF_A_CORNER];
type PackedHold = [u8; BYTES_OF_A_HOLD];
pub type Place = [i16; 3];

pub struct Rough {
    pub places: Vec<[f32; 3]>,
    pub normals: Option<Vec<Vec3>>,
    pub tangents: Option<Vec<[f32; 4]>>,
    pub at: Vec<[f32; 2]>,
    pub holds: Vec<PackedHold>,
    pub besides: Besides<Vec<u8>>,
    pub morphs: Vec<Moves>,
    pub indices: Vec<u32>,
    pub spots: Spots,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub before: u64,
    pub after: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tidied {
    pub corners: Change,
    pub triangles: Change,
    pub bytes: Change,
    pub misses: Change,
    pub collapsed: u64,
    pub doubled: u64,
    pub clumps: u64,
    pub clusters: u64,
    pub at_the_coarsest: u64,
    pub given_normals: u64,
    pub given_tangents: u64,
    pub found_solid: u64,
    pub moved_at_most: f32,
    pub slid_at_most: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spots {
    Exactly,
    InFineSteps,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Layers {
    AllSeen,
    FirstSeenWherePicturesAgree,
    FirstSeen,
}

#[derive(Clone, Copy, Hash, PartialEq, Eq, PartialOrd, Ord)]
struct Stood<'a> {
    place: Place,
    at: [u32; 2],
    hold: Option<PackedHold>,
    beside: &'a [u8],
    shifts: &'a [OfAMorph],
}

struct Welded {
    grid: Grid,
    corners: Vec<PackedCorner>,
    holds: Vec<PackedHold>,
    besides: Besides<Vec<u8>>,
    morphs: Vec<Morph>,
    shifts: Shifted,
    triangles: Vec<[u32; 3]>,
}

impl Add for Change {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            before: self.before + other.before,
            after: self.after + other.after,
        }
    }
}

impl Add for Tidied {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            corners: self.corners + other.corners,
            triangles: self.triangles + other.triangles,
            bytes: self.bytes + other.bytes,
            misses: self.misses + other.misses,
            collapsed: self.collapsed + other.collapsed,
            doubled: self.doubled + other.doubled,
            clumps: self.clumps + other.clumps,
            clusters: self.clusters + other.clusters,
            at_the_coarsest: self.at_the_coarsest + other.at_the_coarsest,
            given_normals: self.given_normals + other.given_normals,
            given_tangents: self.given_tangents + other.given_tangents,
            found_solid: self.found_solid + other.found_solid,
            moved_at_most: self.moved_at_most.max(other.moved_at_most),
            slid_at_most: self.slid_at_most.max(other.slid_at_most),
        }
    }
}

impl Tidied {
    pub fn is_told_of(&self, model: &Path) {
        tracing::info!(
            model = %model.display(),
            corners = ?self.corners,
            triangles = ?self.triangles,
            bytes = ?self.bytes,
            misses = ?self.misses,
            collapsed = self.collapsed,
            doubled = self.doubled,
            clumps = self.clumps,
            clusters = self.clusters,
            at_the_coarsest = self.at_the_coarsest,
            given_normals = self.given_normals,
            given_tangents = self.given_tangents,
            found_solid = self.found_solid,
            moved_at_most = self.moved_at_most,
            slid_at_most = self.slid_at_most,
            "cooked a model's meshes"
        );
    }
}

impl Sum for Tidied {
    fn sum<I: Iterator<Item = Self>>(all: I) -> Self {
        all.fold(Self::default(), Add::add)
    }
}

impl Layers {
    pub const fn of(material: &Material) -> Self {
        if material.transmission > 0.0 {
            return Self::AllSeen;
        }

        match material.cut {
            Cut::Nothing => Self::FirstSeen,
            Cut::Below(_) => Self::FirstSeenWherePicturesAgree,
            Cut::ByChance => Self::AllSeen,
        }
    }
}

pub const fn reads_relief_by(material: &Material) -> u8 {
    match material {
        Material {
            relief: Textured {
                texture: Some(_), ..
            },
            ..
        } => material.sets.relief,

        Material {
            grain: Some(grain), ..
        } if grain.strength.texture.is_some() => grain.set,

        Material {
            coat:
                Some(Coat {
                    relief:
                        Textured {
                            texture: Some(_), ..
                        },
                    relief_set,
                    ..
                }),
            ..
        } => *relief_set,

        _ => THE_CORNERS_OWN_SET,
    }
}

fn in_fine_steps(along: f32) -> f32 {
    if along.abs() < STEPS_ARE_WIDER_FROM {
        (along * STEPS_OF_A_REPEAT).round() / STEPS_OF_A_REPEAT
    } else {
        along
    }
}

pub fn laid_out(
    grid: Grid,
    corners: Vec<PackedCorner>,
    besides: Besides<Vec<u8>>,
    indices: &[u32],
    material: u32,
) -> Option<Mesh> {
    Welded::of_loose_corners(grid, corners, besides, indices).laid_out(material)
}

pub fn place_of(corner: &PackedCorner) -> Place {
    [0, 2, 4].map(|at| i16::from_le_bytes([corner[at], corner[at + 1]]))
}

const fn bytes_in(corners: usize, holds: usize, indices: usize) -> u64 {
    (corners * BYTES_OF_A_CORNER + holds * BYTES_OF_A_HOLD + indices * BYTES_OF_AN_INDEX) as u64
}

impl Rough {
    fn with_every_triangle_on_its_own(self) -> Self {
        fn unshared<T: Copy>(of: &[T], indices: &[u32]) -> Vec<T> {
            indices
                .iter()
                .filter_map(|index| of.get(*index as usize).copied())
                .collect()
        }

        let of = &self.indices;

        Self {
            places: unshared(&self.places, of),
            normals: self.normals.map(|normals| unshared(&normals, of)),
            tangents: self.tangents.map(|tangents| unshared(&tangents, of)),
            at: unshared(&self.at, of),
            holds: unshared(&self.holds, of),
            besides: Besides {
                what: self.besides.what,
                bytes: of
                    .iter()
                    .flat_map(|index| self.besides.of_corner(*index as usize))
                    .copied()
                    .collect(),
            },
            morphs: self
                .morphs
                .par_iter()
                .map(|moves| moves.unshared(self.places.len(), of))
                .collect(),
            indices: (0..of.len() as u32).collect(),
            spots: self.spots,
        }
    }

    fn with_normals(self) -> Self {
        if self.normals.is_some() {
            return self;
        }

        let apart = self.with_every_triangle_on_its_own();
        let normals = leaning::flat_normals(&apart.places);

        let morphs = apart
            .morphs
            .par_iter()
            .map(|moves| moves.with_flat_normals(&apart.places, &normals))
            .collect();

        Self {
            morphs,
            normals: Some(normals),
            tangents: None,
            ..apart
        }
    }

    fn spots_of(&self, set: u8) -> Vec<[f32; 2]> {
        self.at
            .iter()
            .enumerate()
            .map(|(corner, own)| self.besides.spot(corner, set).unwrap_or(*own))
            .collect()
    }

    fn lies_on_a_picture(&self) -> bool {
        self.at.first().is_some_and(|first| {
            self.at
                .iter()
                .any(|at| (at[0] - first[0]).abs() + (at[1] - first[1]).abs() > 0.0)
        })
    }

    fn with_the_tangents_relief_is_read_by(self, set: u8) -> Self {
        if self.tangents.is_some() || set == THE_CORNERS_OWN_SET && !self.lies_on_a_picture() {
            return self;
        }

        let apart = self.with_every_triangle_on_its_own();
        let spread = Spread {
            places: &apart.places,
            normals: apart.normals.as_deref().unwrap_or_default(),
            at: &apart.spots_of(set),
        };

        let tangents = leaning::tangents(spread.places, spread.normals, spread.at);
        let morphs = apart
            .morphs
            .par_iter()
            .map(|moves| moves.with_tangents(&spread, &tangents))
            .collect();

        Self {
            morphs,
            tangents: Some(tangents),
            ..apart
        }
    }

    fn with_spots_as_they_are_kept(mut self) -> (Self, f32) {
        if self.spots == Spots::Exactly {
            return (self, 0.0);
        }

        let mut slid = 0.0_f32;

        let mut in_steps = |spot: &mut [f32; 2]| {
            let was = *spot;

            *spot = was.map(in_fine_steps);

            for (was, is) in was.into_iter().zip(*spot) {
                slid = slid.max((was - is).abs());
            }
        };

        self.at.iter_mut().for_each(&mut in_steps);

        let what = self.besides.what;
        let each = what.bytes_a_corner().max(1);

        for corner in self.besides.bytes.chunks_exact_mut(each) {
            for within in (1..=what.sets).filter_map(|set| what.spot_within(set)) {
                if let Some(kept) = corner[within].first_chunk_mut() {
                    let mut spot = unpacked_spot(kept);

                    in_steps(&mut spot);
                    *kept = packed_spot(spot);
                }
            }
        }

        (self, slid)
    }

    fn welded(&self) -> Option<Welded> {
        let grid = Grid::around(
            self.indices
                .iter()
                .map(|index| self.places[*index as usize]),
        )?;
        let packed = |index: usize| {
            grid.packed(&Corner {
                position: self.places[index],
                normal: self
                    .normals
                    .as_ref()
                    .map_or(Vec3::Y, |normals| normals[index])
                    .to_array(),
                tangent: self
                    .tangents
                    .as_ref()
                    .map_or(ANY_WAY, |tangents| tangents[index]),
                at: self.at[index],
            })
        };

        let morphs: Vec<Morph> = self
            .morphs
            .par_iter()
            .map(|moves| {
                moves.as_a_morph(
                    self.normals.as_deref().unwrap_or_default(),
                    self.tangents.as_deref(),
                )
            })
            .collect();
        let shifted = Shifted::each_corner_of(self.places.len(), &morphs);

        let mut first_alike = HashMap::new();
        let mut corners = Vec::new();
        let mut holds = Vec::new();
        let mut beside = Vec::new();
        let mut shifts = Shifted::default();
        let mut becomes = vec![None; self.places.len()];

        let triangles = self
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|triangle| {
                triangle.map(|index| {
                    let index = index as usize;

                    *becomes[index].get_or_insert_with(|| {
                        let corner = packed(index);
                        let hold = self.holds.get(index).copied();

                        let stands_beside = self.besides.of_corner(index);
                        let shifted_by = shifted.of_corner(index);

                        let key = (corner, hold, stands_beside, shifted_by);

                        *first_alike.entry(key).or_insert_with(|| {
                            corners.push(corner);
                            holds.extend(hold);
                            beside.extend_from_slice(stands_beside);
                            shifts.takes(shifted_by);

                            corners.len() as u32 - 1
                        })
                    })
                })
            })
            .collect();

        Some(Welded {
            grid,
            corners,
            holds,
            besides: Besides {
                what: self.besides.what,
                bytes: beside,
            },
            morphs,
            shifts,
            triangles,
        })
    }

    pub fn tidied(self, material: &Material, number: u32) -> (Option<Mesh>, Tidied) {
        let given = Tidied {
            corners: Change {
                before: self.places.len() as u64,
                after: 0,
            },
            triangles: Change {
                before: (self.indices.len() / 3) as u64,
                after: 0,
            },
            bytes: Change {
                before: bytes_in(self.places.len(), self.holds.len(), self.indices.len())
                    + self.besides.bytes.len() as u64
                    + self.morphs.iter().map(Moves::bytes).sum::<usize>() as u64,
                after: 0,
            },
            misses: Change {
                before: misses(&self.indices, self.places.len()),
                after: 0,
            },
            given_normals: u64::from(self.normals.is_none()),
            given_tangents: u64::from(self.tangents.is_none() && self.lies_on_a_picture()),
            ..Tidied::default()
        };

        let (kept, slid_at_most) = self
            .with_normals()
            .with_the_tangents_relief_is_read_by(reads_relief_by(material))
            .with_spots_as_they_are_kept();
        let given = Tidied {
            slid_at_most,
            ..given
        };

        let Some(mut welded) = kept.welded() else {
            return (None, given);
        };

        let collapsed = welded.drops_what_collapsed();
        let doubled = welded.drops_what_lies_under_another(Layers::of(material));
        let moved_at_most = welded.grid.moves_a_place_at_most();

        let dropped = Tidied {
            collapsed,
            doubled,
            moved_at_most,
            ..given
        };
        let Some(mesh) = welded.laid_out(number) else {
            return (None, dropped);
        };

        let report = Tidied {
            corners: Change {
                after: (mesh.corners.len() / BYTES_OF_A_CORNER) as u64,
                ..given.corners
            },
            triangles: Change {
                after: mesh.triangles() as u64,
                ..given.triangles
            },
            bytes: Change {
                after: (mesh.corners.len()
                    + mesh.holds.len()
                    + mesh.besides.bytes.len()
                    + mesh.morphs.iter().map(Morph::bytes).sum::<usize>()
                    + mesh.indices.len() * BYTES_OF_AN_INDEX) as u64,
                ..given.bytes
            },
            misses: Change {
                after: misses(&mesh.indices, mesh.corners.len() / BYTES_OF_A_CORNER),
                ..given.misses
            },
            clumps: mesh.clumps.len() as u64,
            ..dropped
        };

        (Some(mesh), report)
    }
}

impl Welded {
    fn of_loose_corners(
        grid: Grid,
        corners: Vec<PackedCorner>,
        besides: Besides<Vec<u8>>,
        indices: &[u32],
    ) -> Self {
        let mut shifts = Shifted::default();

        for _ in &corners {
            shifts.takes(&[]);
        }

        Self {
            grid,
            corners,
            holds: Vec::new(),
            besides,
            morphs: Vec::new(),
            shifts,
            triangles: indices.as_chunks().0.to_vec(),
        }
    }

    fn drops(&mut self, mut goes: impl FnMut(&[PackedCorner], &[u32; 3]) -> bool) -> u64 {
        let before = self.triangles.len();
        let corners = &self.corners;

        self.triangles.retain(|triangle| !goes(corners, triangle));

        (before - self.triangles.len()) as u64
    }

    fn drops_what_collapsed(&mut self) -> u64 {
        let shifts = self.shifts.clone();

        self.drops(|corners, triangle| {
            let [a, b, c] = triangle.map(|corner| corner as usize);
            let is_one = |one: usize, other: usize| {
                place_of(&corners[one]) == place_of(&corners[other])
                    && shifts.go_together(one, other)
            };

            is_one(a, b) || is_one(b, c) || is_one(c, a)
        })
    }

    fn drops_what_lies_under_another(&mut self, layers: Layers) -> u64 {
        if layers == Layers::AllSeen {
            return 0;
        }

        let holds = self.holds.clone();
        let besides = self.besides.clone();
        let shifts = self.shifts.clone();
        let mut covered = HashSet::with_capacity(self.triangles.len());

        self.drops(|corners, triangle| {
            let mut stood = triangle.map(|corner| {
                let packed = &corners[corner as usize];
                let word = |at: usize| {
                    u32::from_le_bytes([packed[at], packed[at + 1], packed[at + 2], packed[at + 3]])
                };

                Stood {
                    place: place_of(packed),
                    at: if layers == Layers::FirstSeen {
                        [0; 2]
                    } else {
                        [word(12), word(16)]
                    },
                    hold: holds.get(corner as usize).copied(),
                    beside: if layers == Layers::FirstSeen {
                        &[]
                    } else {
                        besides.of_corner(corner as usize)
                    },
                    shifts: shifts.of_corner(corner as usize),
                }
            });

            stood.sort_unstable();

            !covered.insert(stood)
        })
    }

    fn laid_out(self, material: u32) -> Option<Mesh> {
        if self.triangles.is_empty() {
            return None;
        }

        let Self {
            grid,
            corners,
            holds,
            besides,
            mut morphs,
            shifts,
            triangles,
        } = self;

        let places: Vec<Place> = corners.iter().map(place_of).collect();

        let clumps = if holds.is_empty() && shifts.is_empty() {
            clumped::clumped(&places, triangles)
        } else {
            vec![triangles]
        };
        let mut renumbered = Renumbered::among(corners.len());

        let mut mesh = Mesh {
            grid,
            corners: Vec::with_capacity(corners.len() * BYTES_OF_A_CORNER),
            indices: Vec::new(),
            material,
            holds: Vec::with_capacity(holds.len() * BYTES_OF_A_HOLD),
            besides: Besides {
                what: besides.what,
                bytes: Vec::with_capacity(besides.bytes.len()),
            },
            clumps: Vec::with_capacity(clumps.len()),
            hierarchy: Hierarchy::default(),
            pages: Vec::new(),
            morphs: Vec::new(),
        };

        if shifts.is_empty() {
            morphs.clear();
        }

        for morph in &mut morphs {
            morph.corners.clear();
            morph.shifts.clear();
        }

        for clump in clumps {
            let first = (mesh.corners.len() / BYTES_OF_A_CORNER) as u32;

            renumbered.forgets();

            let own: Vec<[u32; 3]> = clump
                .iter()
                .map(|triangle| triangle.map(|corner| renumbered.of(corner)))
                .collect();
            let met = renumbered.met().to_vec();

            let ordered = ordered::for_the_cache(&own, met.len());

            renumbered.forgets();
            mesh.indices.extend(
                ordered
                    .iter()
                    .flatten()
                    .map(|corner| first + renumbered.of(met[*corner as usize])),
            );

            for (own, corner) in (first..).zip(renumbered.met()) {
                mesh.corners.extend(corners[*corner as usize]);
                mesh.holds
                    .extend(holds.get(*corner as usize).into_iter().flatten());
                mesh.besides
                    .bytes
                    .extend_from_slice(besides.of_corner(*corner as usize));

                for (number, shift) in shifts.of_corner(*corner as usize) {
                    let morph = &mut morphs[*number as usize];

                    morph.corners.push(own);
                    morph.shifts.push(*shift);
                }
            }

            mesh.clumps.push(Clump {
                corners: renumbered.met().len() as u32,
                indices: (clump.len() * 3) as u32,
            });
        }

        mesh.morphs = morphs;

        Some(mesh)
    }
}

#[cfg(test)]
mod tests;
