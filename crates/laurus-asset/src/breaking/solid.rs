use std::{
    collections::{BTreeMap, HashMap},
    iter::repeat_n,
};

use glam::{DAffine3, DMat3, DVec2, DVec3, Vec3, Vec4};
use laurus_core::{BYTES_OF_A_CORNER, Corner, Grid, Through};
use rayon::prelude::*;

use super::Uncut;
use crate::model::{Follows, Model, Placing};

const TIMES_ROUNDING_THAT_IS_ONE_PLACE: f64 = 4.0;
const LEAST_THAT_TELLS_TWO_PLACES_APART: f64 = 1e-6;
const MOST_METRES_ACROSS: f64 = 1e4;
const POINTS_TRIED_AT_ONCE: usize = 1024;
const MOST_TIMES_POINTS_ARE_TRIED: usize = 16;
const TRIED_FOR_EACH_SITE: usize = 8;

pub struct Side {
    pub placing: usize,
    pub corners_of_the_mesh: [u32; 3],
    pub is_of_a_solid: bool,
    corners: [u32; 3],
}

struct Stands {
    placed: DAffine3,
    faces: DMat3,
    turns_over: bool,
}

pub struct Solid {
    pub sides: Vec<Side>,
    places: Vec<DVec3>,
    stands: Vec<Stands>,
    reach: [DVec3; 2],
}

struct Welding {
    apart: f64,
    places: Vec<DVec3>,
    cells: HashMap<[i64; 3], Vec<u32>>,
}

struct Chance(u64);

struct Group(Vec<u32>);

#[derive(Clone, Copy, Debug)]
pub struct Sown {
    pub sites: usize,
    pub seed: u64,
    pub reach: [DVec3; 2],
    pub through: Option<Through>,
}

impl Chance {
    const fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);

        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);

        mixed ^ (mixed >> 31)
    }

    fn share(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn three(&mut self) -> DVec3 {
        DVec3::new(self.share(), self.share(), self.share())
    }
}

impl Group {
    fn of(&mut self, one: u32) -> u32 {
        let mut root = one;

        while self.0[root as usize] != root {
            let above = self.0[self.0[root as usize] as usize];

            self.0[root as usize] = above;
            root = above;
        }

        root
    }

    fn joins(&mut self, one: u32, other: u32) {
        let [one, other] = [self.of(one), self.of(other)];

        self.0[one.max(other) as usize] = one.min(other);
    }
}

impl Welding {
    fn cell(&self, at: DVec3) -> [i64; 3] {
        (at / self.apart).floor().to_array().map(|step| step as i64)
    }

    fn place(&mut self, at: DVec3) -> u32 {
        let [x, y, z] = self.cell(at);

        let known = (-1..=1)
            .flat_map(|right| (-1..=1).flat_map(move |up| (-1..=1).map(move |on| [right, up, on])))
            .filter_map(|[right, up, on]| self.cells.get(&[x + right, y + up, z + on]))
            .flatten()
            .find(|known| self.places[**known as usize].distance(at) <= self.apart);

        if let Some(known) = known {
            return *known;
        }

        let new = self.places.len() as u32;

        self.places.push(at);
        self.cells.entry([x, y, z]).or_default().push(new);

        new
    }
}

impl Stands {
    fn of(placing: &Placing) -> Self {
        let rows = placing.rows.map(|row| Vec4::from(row).as_dvec4());
        let column = |column: usize| DVec3::from(rows.map(|row| row[column]));
        let placed = DAffine3::from_cols(column(0), column(1), column(2), column(3));
        let turned = placed.matrix3;

        Self {
            placed,
            faces: turned.inverse().transpose(),
            turns_over: turned.determinant() < 0.0,
        }
    }

    fn stretches(&self) -> f64 {
        let turned = self.placed.matrix3;

        [turned.x_axis, turned.y_axis, turned.z_axis]
            .into_iter()
            .map(|axis| axis.length())
            .fold(0.0, f64::max)
    }

    fn worn(&self, corner: Corner) -> Corner {
        let [x, y, z, handed] = corner.tangent;
        let turned = |of: DVec3| of.normalize_or_zero().as_vec3().to_array();

        let along = Vec3::from(turned(
            self.placed.transform_vector3(Vec3::new(x, y, z).as_dvec3()),
        ));

        Corner {
            normal: turned(self.faces * Vec3::from(corner.normal).as_dvec3()),
            tangent: along
                .extend(if self.turns_over { -handed } else { handed })
                .to_array(),
            ..corner
        }
    }
}

fn places_in(corners: &[u8], grid: &Grid) -> Vec<DVec3> {
    corners
        .as_chunks::<BYTES_OF_A_CORNER>()
        .0
        .iter()
        .map(|corner| Vec3::from(grid.unpacked(corner).position).as_dvec3())
        .collect()
}

fn reach_of(places: impl Iterator<Item = DVec3>) -> [DVec3; 2] {
    places.fold(
        [DVec3::INFINITY, DVec3::NEG_INFINITY],
        |[least, most], at| [least.min(at), most.max(at)],
    )
}

fn edges_of(triangles: &[[u32; 3]]) -> Vec<[u32; 2]> {
    let mut balances: BTreeMap<[u32; 2], i32> = BTreeMap::new();

    for corners in triangles {
        for corner in 0..3 {
            let [from, to] = [corners[corner], corners[(corner + 1) % 3]];

            *balances.entry([from.min(to), from.max(to)]).or_default() +=
                if from < to { 1 } else { -1 };
        }
    }

    balances
        .into_iter()
        .flat_map(|([low, high], balance)| {
            let edge = if balance > 0 {
                [low, high]
            } else {
                [high, low]
            };

            repeat_n(edge, balance.unsigned_abs() as usize)
        })
        .collect()
}

fn points_within(
    chance: &mut Chance,
    [least, most]: [DVec3; 2],
    wanted: usize,
    holds: impl Fn(DVec3) -> bool + Sync,
) -> Vec<DVec3> {
    let mut within = Vec::new();

    for _ in 0..MOST_TIMES_POINTS_ARE_TRIED {
        let tried: Vec<DVec3> = (0..POINTS_TRIED_AT_ONCE)
            .map(|_| least + (most - least) * chance.three())
            .collect();
        let held: Vec<bool> = tried.par_iter().map(|at| holds(*at)).collect();

        within.extend(
            tried
                .into_iter()
                .zip(held)
                .filter_map(|(at, is_held)| is_held.then_some(at)),
        );

        if within.len() >= wanted {
            break;
        }
    }

    within
}

pub fn goes_around(sides: impl Iterator<Item = ([DVec3; 3], i32)>, at: DVec3) -> bool {
    let flat = |of: DVec3| [of.x - at.x, of.z - at.z];
    let area = |[a, b]: [f64; 2], [c, d]: [f64; 2]| a * d - b * c;
    let mut times = 0;

    for (places, counts) in sides {
        let [a, b, c] = places.map(flat);

        let shares = [area(b, c), area(c, a), area(a, b)];

        let turns = if shares.iter().all(|share| *share > 0.0) {
            counts
        } else if shares.iter().all(|share| *share < 0.0) {
            -counts
        } else {
            continue;
        };

        let whole: f64 = shares.iter().sum();
        let height: f64 = shares
            .iter()
            .zip(places)
            .map(|(share, place)| share / whole * place.y)
            .sum();

        if height > at.y {
            times += turns;
        }
    }

    times != 0
}

impl Solid {
    pub fn of(model: &Model) -> Result<Self, Uncut> {
        let is_posed = model
            .placings
            .iter()
            .any(|placing| placing.follows != Follows::Nothing);
        let has_shapes = model.meshes.iter().any(|mesh| !mesh.morphs.is_empty());

        if is_posed || has_shapes {
            return Err(Uncut::IsPosed);
        }

        let stands: Vec<Stands> = model.placings.iter().map(Stands::of).collect();
        let rounding = model
            .placings
            .iter()
            .zip(&stands)
            .map(|(placing, stands)| {
                let grid = &model.meshes[placing.mesh as usize].grid;

                f64::from(grid.moves_a_place_at_most()) * stands.stretches()
                    + stands.placed.translation.abs().max_element() * f64::from(f32::EPSILON)
            })
            .fold(0.0, f64::max);

        let reach = model
            .placings
            .iter()
            .zip(&stands)
            .flat_map(|(placing, stands)| {
                let grid = &model.meshes[placing.mesh as usize].grid;
                let centre = Vec3::from(grid.centre).as_dvec3();
                let half = f64::from(grid.half);

                [-half, half].map(|by| {
                    let to_the_corner = stands.placed.matrix3.abs() * DVec3::splat(by);

                    stands.placed.transform_point3(centre) + to_the_corner
                })
            })
            .fold(
                [DVec3::INFINITY, DVec3::NEG_INFINITY],
                |[least, most], at| [least.min(at), most.max(at)],
            );
        let metres = reach[0].distance(reach[1]);

        if model.placings.is_empty() {
            return Err(Uncut::HasNoInside);
        }

        if metres.is_nan() || metres > MOST_METRES_ACROSS {
            return Err(Uncut::TooLarge { metres });
        }

        let mut welding = Welding {
            apart: (rounding * TIMES_ROUNDING_THAT_IS_ONE_PLACE)
                .max(LEAST_THAT_TELLS_TWO_PLACES_APART),
            places: Vec::new(),
            cells: HashMap::new(),
        };
        let mut sides = Vec::new();

        for (number, (placing, stands)) in model.placings.iter().zip(&stands).enumerate() {
            let mesh = &model.meshes[placing.mesh as usize];
            let welded: Vec<u32> = places_in(&mesh.corners, &mesh.grid)
                .into_iter()
                .map(|at| welding.place(stands.placed.transform_point3(at)))
                .collect();

            for triangle in mesh.indices.as_chunks::<3>().0 {
                let mut of_the_mesh = *triangle;

                if stands.turns_over {
                    of_the_mesh.swap(1, 2);
                }

                let corners @ [a, b, c] = of_the_mesh.map(|corner| welded[corner as usize]);

                if a != b && b != c && c != a {
                    sides.push(Side {
                        placing: number,
                        corners_of_the_mesh: of_the_mesh,
                        is_of_a_solid: false,
                        corners,
                    });
                }
            }
        }

        Self::closed(sides, welding.places, stands)
    }

    pub fn drawn_out(
        corners: &[DVec2],
        triangles: &[[u32; 3]],
        metres_deep: f64,
    ) -> Result<Self, Uncut> {
        let is_finite = corners.iter().all(|corner| corner.is_finite());
        let metres = reach_of(corners.iter().map(|corner| corner.extend(0.0)));
        let metres = metres[0].distance(metres[1]).max(metres_deep);

        if !is_finite || metres > MOST_METRES_ACROSS {
            return Err(Uncut::TooLarge { metres });
        }

        let count = corners.len() as u32;
        let places = [0.5, -0.5]
            .into_iter()
            .flat_map(|side| {
                corners
                    .iter()
                    .map(move |corner| corner.extend(side * metres_deep))
            })
            .collect();

        let fronts = || triangles.iter().copied();
        let backs = triangles
            .iter()
            .map(|[a, b, c]| [a + count, c + count, b + count]);
        let around = edges_of(triangles)
            .into_iter()
            .flat_map(|[from, to]| [[from, from + count, to + count], [from, to + count, to]]);

        let sides = fronts()
            .chain(backs)
            .chain(around)
            .map(|corners| Side {
                placing: 0,
                corners_of_the_mesh: corners,
                is_of_a_solid: false,
                corners,
            })
            .collect();

        Self::closed(sides, places, Vec::new())
    }

    fn closed(sides: Vec<Side>, places: Vec<DVec3>, stands: Vec<Stands>) -> Result<Self, Uncut> {
        let mut solid = Self {
            reach: reach_of(places.iter().copied()),
            sides,
            places,
            stands,
        };

        solid.finds_what_is_closed()?;

        Ok(solid)
    }

    fn finds_what_is_closed(&mut self) -> Result<(), Uncut> {
        let mut edges: HashMap<[u32; 2], (i32, u32)> = HashMap::new();
        let mut groups = Group((0..self.sides.len() as u32).collect());

        for (number, side) in (0..).zip(&self.sides) {
            for corner in 0..3 {
                let [from, to] = [side.corners[corner], side.corners[(corner + 1) % 3]];

                let (balance, first) = edges
                    .entry([from.min(to), from.max(to)])
                    .or_insert((0, number));

                *balance += if from < to { 1 } else { -1 };
                groups.joins(*first, number);
            }
        }

        let mut is_open = vec![false; self.sides.len()];
        let mut open_edges = 0;

        for (balance, first) in edges.into_values() {
            if balance != 0 {
                is_open[groups.of(first) as usize] = true;
                open_edges += 1;
            }
        }

        for (number, side) in (0..).zip(&mut self.sides) {
            side.is_of_a_solid = !is_open[groups.of(number) as usize];
        }

        if self.sides.is_empty() {
            return Err(Uncut::HasNoInside);
        }

        if self.sides.iter().any(|side| side.is_of_a_solid) {
            Ok(())
        } else {
            Err(Uncut::NotClosed { open_edges })
        }
    }

    pub fn places_of(&self, side: &Side) -> [DVec3; 3] {
        side.corners.map(|corner| self.places[corner as usize])
    }

    pub fn middle(&self) -> DVec3 {
        self.reach[0].midpoint(self.reach[1])
    }

    pub fn across(&self) -> f64 {
        self.reach[0].distance(self.reach[1])
    }

    pub fn worn_by(&self, model: &Model, side: &Side) -> [Corner; 3] {
        let mesh = &model.meshes[model.placings[side.placing].mesh as usize];
        let (corners, _) = mesh.corners.as_chunks::<BYTES_OF_A_CORNER>();

        side.corners_of_the_mesh.map(|corner| {
            self.stands[side.placing].worn(mesh.grid.unpacked(&corners[corner as usize]))
        })
    }

    pub fn holds(&self, at: DVec3) -> bool {
        let sides = self
            .sides
            .iter()
            .filter(|side| side.is_of_a_solid)
            .map(|side| (self.places_of(side), 1));

        goes_around(sides, at)
    }

    fn laid_across(&self, through: Option<Through>, at: DVec3) -> DVec3 {
        through.map_or(at, |through| {
            let way = through.way();

            at - way * (at - self.middle()).dot(way)
        })
    }

    pub const fn reach(&self) -> [DVec3; 2] {
        self.reach
    }

    pub fn sites(
        &self,
        Sown {
            sites: pieces,
            seed,
            reach,
            through,
        }: Sown,
        holds: impl Fn(DVec3) -> bool + Sync,
    ) -> Result<Vec<DVec3>, Uncut> {
        let mut chance = Chance(seed);

        let mut points = points_within(&mut chance, reach, pieces * TRIED_FOR_EACH_SITE, holds)
            .into_iter()
            .map(|at| self.laid_across(through, at));

        let mut sites: Vec<DVec3> = points.next().into_iter().collect();

        while sites.len() < pieces {
            let away = |at: &DVec3| {
                sites
                    .iter()
                    .map(|site| site.distance_squared(*at))
                    .fold(f64::INFINITY, f64::min)
            };
            let farthest = points
                .by_ref()
                .take(TRIED_FOR_EACH_SITE - 1)
                .max_by(|one, other| away(one).total_cmp(&away(other)));

            let Some(farthest) = farthest else {
                break;
            };

            sites.push(farthest);
        }

        if sites.len() < 2 {
            return Err(Uncut::HasNoInside);
        }

        Ok(sites)
    }
}
