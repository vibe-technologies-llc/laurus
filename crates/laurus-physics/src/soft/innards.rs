use std::{
    array,
    collections::{BTreeMap, VecDeque},
};

use glam::{Mat3, Vec3};
use laurus_core::Hold;
use rapier3d_f64::{parry::query::PointQuery, prelude::TriMesh};

use crate::form::vector;

pub const MOST_NODES_OF_A_SOFT_ONE: usize = 512;
pub const MOST_CORNERS_OF_A_SOFT_ONE: usize = 131_072;
pub const FINEST_LATTICE: u32 = 24;

const SHARE_OF_A_CELL_LEFT_AROUND_IT: f32 = 2e-3;
const SHARE_OF_A_CELL_A_FACE_MAY_GRAZE: f32 = 1e-3;
const SHARE_OF_ITS_REACH_IT_IS_THICK_AT_LEAST: f32 = 0.04;
const SHARE_OF_ITS_ROOM_A_CORNER_OF_THE_LATTICE_LEAVES: f32 = 0.15;
const SHARES_OF_THE_WAY_TO_THE_SURFACE: [f32; 4] = [1.0, 0.75, 0.5, 0.25];
const LEAST_LONG: f32 = 1e-6;
const FARTHEST_ANYTHING_OF_IT_IS: f32 = 1e6;
const EDGES_OF_A_TET: [[usize; 2]; 6] = [[0, 1], [0, 2], [0, 3], [1, 2], [1, 3], [2, 3]];
const FACES_OF_A_TET: [[usize; 3]; 4] = [[1, 2, 3], [0, 3, 2], [0, 1, 3], [0, 2, 1]];
const TETS_OF_AN_EVEN_CELL: [[usize; 4]; 5] = [
    [0, 3, 5, 6],
    [1, 0, 3, 5],
    [2, 0, 3, 6],
    [4, 0, 5, 6],
    [7, 3, 5, 6],
];
const TETS_OF_AN_ODD_CELL: [[usize; 4]; 5] = [
    [1, 2, 4, 7],
    [0, 1, 2, 4],
    [3, 1, 2, 7],
    [5, 1, 4, 7],
    [6, 2, 4, 7],
];
const BESIDE: [Cell; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

type Cell = [i32; 3];

#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum Hollow {
    #[error("it has no triangles")]
    HasNoTriangles,
    #[error("a corner of it stands nowhere, or too far off")]
    NotFinite,
    #[error("all of it is in one place")]
    HasNoSize,
    #[error(
        "it has {corners} corners and a soft one has {} at most",
        MOST_CORNERS_OF_A_SOFT_ONE
    )]
    TooManyCorners { corners: usize },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Edge {
    pub between: [u32; 2],
    pub length: f32,
    pub room: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Tet {
    pub nodes: [u32; 4],
    pub room: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Innards {
    pub(super) rest: Vec<Vec3>,
    pub(super) rooms: Vec<f32>,
    pub(super) tets: Vec<Tet>,
    pub(super) edges: Vec<Edge>,
    pub(super) skin: Vec<[u32; 3]>,
    pub(super) on_the_skin: Vec<u32>,
    pub(super) beside: Vec<Vec<u32>>,
    pub(super) middle: Vec3,
    pub(super) longest_edge: f32,
    holds: Vec<Hold>,
    fine: u32,
    asked: u32,
}

struct Grid {
    least: Vec3,
    cell: Vec3,
    across: Cell,
}

struct Lattice {
    rest: Vec<Vec3>,
    tets: Vec<[u32; 4]>,
    first_tet_of: BTreeMap<Cell, u32>,
}

fn next_to([x, y, z]: Cell, [by_x, by_y, by_z]: Cell) -> Cell {
    [x + by_x, y + by_y, z + by_z]
}

fn placed([x, y, z]: Cell) -> Vec3 {
    Vec3::new(x as f32, y as f32, z as f32)
}

fn room_of([a, b, c, d]: [Vec3; 4]) -> f32 {
    (b - a).cross(c - a).dot(d - a) / 6.0
}

fn reach_of(points: &[Vec3]) -> [Vec3; 2] {
    points
        .iter()
        .fold([Vec3::INFINITY, Vec3::NEG_INFINITY], |[least, most], at| {
            [least.min(*at), most.max(*at)]
        })
}

fn is_cut_by(half: Vec3, corners: [Vec3; 3]) -> bool {
    let [a, b, c] = corners;

    let sides = [b - a, c - b, a - c];

    let parts_them = |way: Vec3| {
        let along = corners.map(|corner| corner.dot(way));
        let reach = half.dot(way.abs());

        along[0].min(along[1]).min(along[2]) > reach
            || along[0].max(along[1]).max(along[2]) < -reach
    };
    let across = sides
        .into_iter()
        .flat_map(|side| Vec3::AXES.map(|axis| axis.cross(side)));

    !Vec3::AXES
        .into_iter()
        .chain([sides[0].cross(sides[1])])
        .chain(across)
        .any(parts_them)
}

impl Grid {
    fn about([least, most]: [Vec3; 2], fine: u32) -> Self {
        let longest = (most - least).max_element();
        let middle = (least + most) / 2.0;
        let reach = (most - least).max(Vec3::splat(
            longest * SHARE_OF_ITS_REACH_IT_IS_THICK_AT_LEAST,
        ));

        let cell = longest / fine as f32;
        let across = (reach / cell - SHARE_OF_A_CELL_LEFT_AROUND_IT)
            .ceil()
            .max(Vec3::ONE);
        let reach = reach + cell * SHARE_OF_A_CELL_LEFT_AROUND_IT * 2.0;

        Self {
            least: middle - reach / 2.0,
            cell: reach / across,
            across: across.to_array().map(|cells| cells as i32),
        }
    }

    fn cell_at(&self, at: Vec3) -> Cell {
        let within = ((at - self.least) / self.cell).floor().to_array();

        array::from_fn(|axis| (within[axis] as i32).clamp(0, self.across[axis] - 1))
    }

    fn has(&self, cell: Cell) -> bool {
        cell.iter()
            .zip(self.across)
            .all(|(at, across)| (0..across).contains(at))
    }

    fn count(&self) -> usize {
        self.across.iter().map(|cells| *cells as usize).product()
    }

    fn number(&self, [x, y, z]: Cell) -> usize {
        (x + self.across[0] * (y + self.across[1] * z)) as usize
    }

    fn cells(&self) -> impl Iterator<Item = Cell> + use<> {
        let [wide, high, deep] = self.across;

        (0..deep).flat_map(move |z| (0..high).flat_map(move |y| (0..wide).map(move |x| [x, y, z])))
    }

    fn cut_by_the_surface(&self, points: &[Vec3], triangles: &[[u32; 3]]) -> Vec<bool> {
        let half = self.cell * (0.5 - SHARE_OF_A_CELL_A_FACE_MAY_GRAZE);
        let mut cut = vec![false; self.count()];

        for corners in triangles {
            let corners = corners.map(|corner| points[corner as usize]);
            let [least, most] = reach_of(&corners).map(|end| self.cell_at(end));

            for z in least[2]..=most[2] {
                for y in least[1]..=most[1] {
                    for x in least[0]..=most[0] {
                        let cell = [x, y, z];
                        let number = self.number(cell);
                        let middle = self.least + (placed(cell) + 0.5) * self.cell;

                        cut[number] =
                            cut[number] || is_cut_by(half, corners.map(|corner| corner - middle));
                    }
                }
            }
        }

        cut
    }

    fn filled(&self, cut: &[bool]) -> Vec<bool> {
        let is_at_the_border = |cell: &Cell| {
            cell.iter()
                .zip(self.across)
                .any(|(at, across)| *at == 0 || *at == across - 1)
        };
        let mut outside = vec![false; cut.len()];
        let mut to_see: Vec<Cell> = self
            .cells()
            .filter(is_at_the_border)
            .filter(|cell| !cut[self.number(*cell)])
            .collect();

        for cell in &to_see {
            outside[self.number(*cell)] = true;
        }

        while let Some(cell) = to_see.pop() {
            for next in BESIDE.map(|way| next_to(cell, way)) {
                if self.has(next) && !cut[self.number(next)] && !outside[self.number(next)] {
                    outside[self.number(next)] = true;
                    to_see.push(next);
                }
            }
        }

        outside.into_iter().map(|is_outside| !is_outside).collect()
    }

    fn joined_up(&self, kept: &mut [bool]) {
        let Some(first) = self.cells().find(|cell| kept[self.number(*cell)]) else {
            return;
        };

        loop {
            let mut came_from: Vec<Option<Cell>> = vec![None; kept.len()];
            let mut reached = vec![false; kept.len()];
            let mut to_see = VecDeque::from([first]);
            let mut together = vec![first];

            reached[self.number(first)] = true;

            while let Some(cell) = to_see.pop_front() {
                for next in BESIDE.map(|way| next_to(cell, way)) {
                    if self.has(next) && kept[self.number(next)] && !reached[self.number(next)] {
                        reached[self.number(next)] = true;
                        together.push(next);
                        to_see.push_back(next);
                    }
                }
            }

            let mut to_see = VecDeque::from(together);
            let mut meets = None;

            while let Some(cell) = to_see.pop_front() {
                for next in BESIDE.map(|way| next_to(cell, way)) {
                    if self.has(next) && !reached[self.number(next)] {
                        reached[self.number(next)] = true;
                        came_from[self.number(next)] = Some(cell);
                        to_see.push_back(next);

                        if kept[self.number(next)] {
                            meets = Some(next);
                        }
                    }

                    if meets.is_some() {
                        break;
                    }
                }

                if meets.is_some() {
                    break;
                }
            }

            let Some(mut cell) = meets else {
                return;
            };

            while let Some(before) = came_from[self.number(cell)] {
                kept[self.number(before)] = true;
                cell = before;
            }
        }
    }

    fn laid_out(&self, kept: &[bool]) -> Lattice {
        let mut numbers: BTreeMap<Cell, u32> = BTreeMap::new();
        let mut lattice = Lattice {
            rest: Vec::new(),
            tets: Vec::new(),
            first_tet_of: BTreeMap::new(),
        };

        for cell in self.cells().filter(|cell| kept[self.number(*cell)]) {
            let corners: [u32; 8] = array::from_fn(|corner| {
                let along = |axis: i32| corner as i32 >> axis & 1;
                let at = next_to(cell, [0, 1, 2].map(along));

                *numbers.entry(at).or_insert_with(|| {
                    lattice.rest.push(self.least + placed(at) * self.cell);
                    lattice.rest.len() as u32 - 1
                })
            });
            let tets = if cell.iter().sum::<i32>() % 2 == 0 {
                TETS_OF_AN_EVEN_CELL
            } else {
                TETS_OF_AN_ODD_CELL
            };

            lattice.first_tet_of.insert(cell, lattice.tets.len() as u32);

            for tet in tets {
                let [a, b, c, d] = tet.map(|corner| corners[corner]);

                let stands = [a, b, c, d].map(|node| lattice.rest[node as usize]);

                lattice.tets.push(if room_of(stands) > 0.0 {
                    [a, b, c, d]
                } else {
                    [a, c, b, d]
                });
            }
        }

        lattice
    }
}

impl Lattice {
    fn stands(&self, tet: [u32; 4]) -> [Vec3; 4] {
        tet.map(|node| self.rest[node as usize])
    }

    fn skin(&self) -> Vec<[u32; 3]> {
        let mut faces: BTreeMap<[u32; 3], ([u32; 3], u32)> = BTreeMap::new();

        for tet in &self.tets {
            for face in FACES_OF_A_TET {
                let face = face.map(|corner| tet[corner]);
                let mut sorted = face;

                sorted.sort_unstable();
                faces.entry(sorted).or_insert((face, 0)).1 += 1;
            }
        }

        faces
            .into_values()
            .filter(|(_, times)| *times == 1)
            .map(|(face, _)| face)
            .collect()
    }

    fn drawn_to(&mut self, surface: &TriMesh, on_the_skin: &[u32]) {
        let whole: Vec<f32> = self
            .tets
            .iter()
            .map(|tet| room_of(self.stands(*tet)))
            .collect();
        let mut of_the_node: Vec<Vec<u32>> = vec![Vec::new(); self.rest.len()];

        for (tet, number) in self.tets.iter().zip(0..) {
            for node in tet {
                of_the_node[*node as usize].push(number);
            }
        }

        for node in on_the_skin.iter().map(|node| *node as usize) {
            let stood = self.rest[node];
            let on = surface.project_local_point(vector(stood.as_dvec3()), false);
            let on = Vec3::from_array(on.point.to_array().map(|part| part as f32));

            for share in SHARES_OF_THE_WAY_TO_THE_SURFACE {
                self.rest[node] = stood.lerp(on, share);

                let leaves_room = of_the_node[node].iter().all(|tet| {
                    let tet = *tet as usize;

                    room_of(self.stands(self.tets[tet]))
                        >= whole[tet] * SHARE_OF_ITS_ROOM_A_CORNER_OF_THE_LATTICE_LEAVES
                });

                if leaves_room {
                    break;
                }

                self.rest[node] = stood;
            }
        }
    }

    fn shares_in(&self, tet: [u32; 4], at: Vec3) -> [f32; 4] {
        let [a, b, c, d] = self.stands(tet);

        let within = Mat3::from_cols(b - a, c - a, d - a).inverse() * (at - a);

        [1.0 - within.element_sum(), within.x, within.y, within.z]
    }

    fn holds(&self, grid: &Grid, at: Vec3) -> Hold {
        let cell = grid.cell_at(at);
        let around = (-1..=1).flat_map(|z| {
            (-1..=1).flat_map(move |y| (-1..=1).map(move |x| next_to(cell, [x, y, z])))
        });
        let near = around
            .filter_map(|cell| self.first_tet_of.get(&cell))
            .flat_map(|first| *first..*first + TETS_OF_AN_EVEN_CELL.len() as u32);

        near.map(|tet| {
            let tet = self.tets[tet as usize];

            (tet, self.shares_in(tet, at))
        })
        .max_by(|(_, one), (_, other)| {
            let least = |shares: &[f32; 4]| shares.iter().copied().fold(f32::INFINITY, f32::min);

            least(one).total_cmp(&least(other))
        })
        .map_or(Hold::FIRST, |(tet, shares)| {
            Hold::strongest(tet.map(|node| node as u16).into_iter().zip(shares))
        })
    }
}

impl Innards {
    pub fn of(points: &[[f32; 3]], triangles: &[[u32; 3]], fine: u32) -> Result<Self, Hollow> {
        let is_somewhere =
            |part: &f32| part.is_finite() && part.abs() <= FARTHEST_ANYTHING_OF_IT_IS;

        if points.len() > MOST_CORNERS_OF_A_SOFT_ONE {
            return Err(Hollow::TooManyCorners {
                corners: points.len(),
            });
        }

        if !points.as_flattened().iter().all(is_somewhere) {
            return Err(Hollow::NotFinite);
        }

        let points: Vec<Vec3> = points.iter().copied().map(Vec3::from).collect();
        let triangles: Vec<[u32; 3]> = triangles
            .iter()
            .copied()
            .filter(|corners| {
                corners
                    .iter()
                    .all(|corner| (*corner as usize) < points.len())
            })
            .collect();

        if triangles.is_empty() {
            return Err(Hollow::HasNoTriangles);
        }

        let worn: Vec<Vec3> = triangles
            .as_flattened()
            .iter()
            .map(|corner| points[*corner as usize])
            .collect();
        let reach = reach_of(&worn);

        if (reach[1] - reach[0]).max_element() < LEAST_LONG {
            return Err(Hollow::HasNoSize);
        }

        let asked = fine.clamp(1, FINEST_LATTICE);
        let mut fine = asked;

        let (grid, mut lattice) = loop {
            let grid = Grid::about(reach, fine);
            let mut kept = grid.filled(&grid.cut_by_the_surface(&points, &triangles));

            grid.joined_up(&mut kept);

            let lattice = grid.laid_out(&kept);

            if lattice.rest.len() <= MOST_NODES_OF_A_SOFT_ONE || fine == 1 {
                break (grid, lattice);
            }

            fine -= 1;
        };

        let skin = lattice.skin();
        let mut on_the_skin: Vec<u32> = skin.as_flattened().to_vec();

        on_the_skin.sort_unstable();
        on_the_skin.dedup();

        let surface = TriMesh::new(
            points.iter().map(|at| vector(at.as_dvec3())).collect(),
            triangles,
        );

        if let Ok(surface) = surface {
            lattice.drawn_to(&surface, &on_the_skin);
        }

        let holds = points.iter().map(|at| lattice.holds(&grid, *at)).collect();

        Ok(Self::held_together(
            lattice,
            (skin, on_the_skin),
            holds,
            [fine, asked],
        ))
    }

    fn held_together(
        lattice: Lattice,
        (skin, on_the_skin): (Vec<[u32; 3]>, Vec<u32>),
        holds: Vec<Hold>,
        [fine, asked]: [u32; 2],
    ) -> Self {
        let mut rooms = vec![0.0; lattice.rest.len()];
        let mut edges: BTreeMap<[u32; 2], f32> = BTreeMap::new();
        let mut beside = vec![Vec::new(); lattice.rest.len()];

        let tets: Vec<Tet> = lattice
            .tets
            .iter()
            .map(|nodes| Tet {
                nodes: *nodes,
                room: room_of(lattice.stands(*nodes)),
            })
            .collect();

        for tet in &tets {
            for node in tet.nodes {
                rooms[node as usize] += tet.room / 4.0;
            }

            for ends in EDGES_OF_A_TET {
                let mut ends = ends.map(|end| tet.nodes[end]);

                ends.sort_unstable();
                *edges.entry(ends).or_default() += tet.room / 6.0;
            }
        }

        for [one, other] in edges.keys() {
            beside[*one as usize].push(*other);
            beside[*other as usize].push(*one);
        }

        let edges: Vec<Edge> = edges
            .into_iter()
            .map(|(between, room)| {
                let [one, other] = between.map(|end| lattice.rest[end as usize]);

                Edge {
                    between,
                    length: one.distance(other),
                    room,
                }
            })
            .collect();
        let whole: f32 = rooms.iter().sum();
        let middle = lattice
            .rest
            .iter()
            .zip(&rooms)
            .map(|(at, room)| *at * *room)
            .sum::<Vec3>()
            / whole;

        Self {
            middle,
            longest_edge: edges.iter().map(|edge| edge.length).fold(0.0, f32::max),
            rest: lattice.rest,
            rooms,
            tets,
            edges,
            skin,
            on_the_skin,
            beside,
            holds,
            fine,
            asked,
        }
    }

    pub fn holds(&self) -> &[Hold] {
        &self.holds
    }

    pub fn nodes(&self) -> usize {
        self.rest.len()
    }

    pub fn at_rest(&self) -> &[Vec3] {
        &self.rest
    }

    pub fn room(&self) -> f32 {
        self.rooms.iter().sum()
    }

    pub fn is_coarser_than_asked(&self) -> bool {
        self.fine < self.asked
    }
}
