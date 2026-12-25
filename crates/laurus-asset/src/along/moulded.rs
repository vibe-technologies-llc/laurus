use std::{collections::BTreeSet, ops::Range, sync::Arc};

use glam::{DVec2, DVec3, Vec2};
use laurus_core::{
    BYTES_OF_A_CORNER, Beside, Besides, Corner, Grid, MOST_SETS_BESIDE, packed_spot, packed_tint,
};

use crate::{
    along::{
        drawn::{Draws, Part, Strip, beside, tangent},
        runs::whole_units,
        track::{Station, Track},
    },
    model::{BYTES_OF_A_NAME, Cut, Follows, Material, Mesh, Model},
};

const MOULDED_AS: u32 = 1;
const LONGEST_PART: f64 = 32.0;
const SHORTEST_LENGTH: f64 = 0.01;
const LEAST_EXTENT: f64 = 1e-4;
const SHARE_OF_A_LENGTH_SNAPPED_TO_AN_END: f64 = 1e-4;
pub const MOST_TRIANGLES_OF_A_MOULDED_PART: usize = 1 << 18;
pub const MOST_TRIANGLES_MOULDED: usize = 1 << 23;
const MOST_LENGTHS: u64 = 1 << 16;
const WIDTH_OF_A_TINT: usize = 4;
const WIDTH_OF_A_SPOT: usize = 2;
const WIDTH_BESIDE: usize = WIDTH_OF_A_TINT + MOST_SETS_BESIDE as usize * WIDTH_OF_A_SPOT;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unmoulded {
    #[error("the model has no triangles to bend")]
    NoTriangles,
    #[error("the model has no length to lay along a curve")]
    NoLength,
    #[error("the model has {triangles} triangles, and one laid along a curve may have {most}")]
    TooHeavy { triangles: usize, most: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LeftBehind {
    Skins,
    Morphs,
    Motion,
    Lamps,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Vertex {
    at: DVec3,
    normal: DVec3,
    tangent: DVec3,
    handed: f32,
    spot: DVec2,
    beside: [f64; WIDTH_BESIDE],
}

#[derive(Clone, Debug, PartialEq)]
struct Shape {
    material: u32,
    what: Beside,
    vertices: Vec<Vertex>,
    triangles: Vec<[u32; 3]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stock {
    shapes: Vec<Shape>,
    materials: Vec<Material>,
    least: DVec3,
    most: DVec3,
    triangles: usize,
    digest: [u8; BYTES_OF_A_NAME],
    left_behind: BTreeSet<LeftBehind>,
}

#[derive(Clone, Debug, PartialEq)]
struct Stretched {
    stations: Range<usize>,
    gone: Vec<f64>,
    lengths: u64,
}

#[derive(Clone, Debug, PartialEq)]
struct Piece {
    middle: DVec3,
    stretch: usize,
    lengths: Range<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lies {
    pub aside: f64,
    pub long: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct Moulded {
    track: Track,
    stock: Arc<Stock>,
    lies: Lies,
    long: f64,
    half: f32,
    stretches: Vec<Stretched>,
    pieces: Vec<Piece>,
    left_out: u64,
    pub parts: Vec<Part>,
}

#[derive(Clone)]
pub struct Abreast {
    drawn: Arc<dyn Draws>,
    moulded: Arc<Moulded>,
    parts: Vec<Part>,
}

fn turned_by(quarters: u8, at: DVec3) -> DVec3 {
    match quarters % 4 {
        0 => at,
        1 => DVec3::new(-at.z, at.y, at.x),
        2 => DVec3::new(-at.x, at.y, -at.z),
        _ => DVec3::new(at.z, at.y, -at.x),
    }
}

fn placed_in_rest(mesh: &Mesh, rows: [[f32; 4]; 3], quarters: u8) -> Shape {
    let rows = rows.map(|row| row.map(f64::from));
    let columns = [0, 1, 2].map(|column| DVec3::from(rows.map(|row| row[column])));
    let shift = DVec3::from(rows.map(|row| row[3]));

    let cofactors = [
        columns[1].cross(columns[2]),
        columns[2].cross(columns[0]),
        columns[0].cross(columns[1]),
    ];
    let is_mirrored = columns[0].dot(cofactors[0]) < 0.0;
    let handed = if is_mirrored { -1.0 } else { 1.0 };

    let linear = |of: DVec3| columns[0] * of.x + columns[1] * of.y + columns[2] * of.z;
    let upon = |of: DVec3| cofactors[0] * of.x + cofactors[1] * of.y + cofactors[2] * of.z;
    let along = |of: [f32; 3]| DVec3::from(of.map(f64::from));

    let (corners, _) = mesh.corners.as_chunks::<BYTES_OF_A_CORNER>();
    let besides = mesh.besides.as_slice();

    let vertices = corners
        .iter()
        .enumerate()
        .map(|(number, bytes)| {
            let corner = mesh.grid.unpacked(bytes);
            let [x, y, z, w] = corner.tangent;

            let mut held = [0.0; WIDTH_BESIDE];

            for (into, part) in held.iter_mut().zip(besides.tint(number)) {
                *into = f64::from(part);
            }

            for set in 1..=besides.what.sets {
                let spot = besides.spot(number, set).unwrap_or_default();
                let from = WIDTH_OF_A_TINT + usize::from(set - 1) * WIDTH_OF_A_SPOT;

                held[from..from + WIDTH_OF_A_SPOT].copy_from_slice(&spot.map(f64::from));
            }

            Vertex {
                at: turned_by(quarters, linear(along(corner.position)) + shift),
                normal: turned_by(quarters, upon(along(corner.normal)) * f64::from(handed))
                    .normalize_or(DVec3::Y),
                tangent: turned_by(quarters, linear(along([x, y, z]))).normalize_or(DVec3::X),
                handed: w * handed,
                spot: Vec2::from(corner.at).as_dvec2(),
                beside: held,
            }
        })
        .collect();

    let (triangles, _) = mesh.indices.as_chunks::<3>();

    Shape {
        material: mesh.material,
        what: besides.what,
        vertices,
        triangles: triangles
            .iter()
            .map(|[a, b, c]| {
                if is_mirrored {
                    [*a, *c, *b]
                } else {
                    [*a, *b, *c]
                }
            })
            .collect(),
    }
}

fn joined_by_what_they_wear(placed: Vec<Shape>) -> Vec<Shape> {
    let mut joined: Vec<Shape> = Vec::new();

    for shape in placed {
        let found = joined
            .iter_mut()
            .find(|one| one.material == shape.material && one.what == shape.what);

        match found {
            Some(one) => {
                let first = one.vertices.len() as u32;

                one.vertices.extend(shape.vertices);
                one.triangles.extend(
                    shape
                        .triangles
                        .iter()
                        .map(|triangle| triangle.map(|corner| first + corner)),
                );
            }

            None => joined.push(shape),
        }
    }

    joined
}

fn reach_of_the_shapes(shapes: &[Shape]) -> [DVec3; 2] {
    shapes
        .iter()
        .flat_map(|shape| {
            shape
                .triangles
                .as_flattened()
                .iter()
                .map(|corner| shape.vertices[*corner as usize].at)
        })
        .fold(
            [DVec3::INFINITY, DVec3::NEG_INFINITY],
            |[least, most], at| [least.min(at), most.max(at)],
        )
}

fn placeholder_of(material: &Material) -> Material {
    Material {
        cut: match material.cut {
            Cut::Nothing => Cut::Nothing,
            Cut::Below(alpha) => Cut::Below(alpha),
            Cut::ByChance => Cut::ByChance,
        },
        transmission: material.transmission,
        index: material.index,
        ..Material::PLAIN
    }
}

fn digest_of(shapes: &[Shape], materials: &[Material]) -> [u8; BYTES_OF_A_NAME] {
    let mut hasher = blake3::Hasher::new();

    for material in materials {
        let cut = match material.cut {
            Cut::Nothing => [0.0, 0.0],
            Cut::Below(alpha) => [1.0, alpha],
            Cut::ByChance => [2.0, 0.0],
        };

        for part in cut
            .into_iter()
            .chain([material.transmission, material.index])
        {
            hasher.update(&part.to_le_bytes());
        }
    }

    for shape in shapes {
        hasher.update(&shape.material.to_le_bytes());
        hasher.update(&shape.what.in_a_word().to_le_bytes());
        hasher.update(&(shape.vertices.len() as u64).to_le_bytes());

        for vertex in &shape.vertices {
            let parts = [vertex.at, vertex.normal, vertex.tangent];
            let held = parts
                .iter()
                .flat_map(|part| part.to_array())
                .chain([f64::from(vertex.handed), vertex.spot.x, vertex.spot.y])
                .chain(vertex.beside);

            for part in held {
                hasher.update(&part.to_le_bytes());
            }
        }

        for corner in shape.triangles.as_flattened() {
            hasher.update(&corner.to_le_bytes());
        }
    }

    *hasher.finalize().as_bytes()
}

impl Stock {
    pub fn of(model: &Model, quarters: u8) -> Result<Self, Unmoulded> {
        let placed: Vec<Shape> = model
            .placings
            .iter()
            .filter_map(|placing| {
                let mesh = model.meshes.get(placing.mesh as usize)?;
                let rows = match placing.follows {
                    Follows::Skin(_) => [
                        [1.0, 0.0, 0.0, 0.0],
                        [0.0, 1.0, 0.0, 0.0],
                        [0.0, 0.0, 1.0, 0.0],
                    ],
                    Follows::Nothing | Follows::Joint(_) => placing.rows,
                };

                Some(placed_in_rest(mesh, rows, quarters))
            })
            .collect();
        let mut shapes = joined_by_what_they_wear(placed);

        let triangles: usize = shapes.iter().map(|shape| shape.triangles.len()).sum();

        if triangles == 0 {
            return Err(Unmoulded::NoTriangles);
        }

        if triangles > MOST_TRIANGLES_OF_A_MOULDED_PART {
            return Err(Unmoulded::TooHeavy {
                triangles,
                most: MOST_TRIANGLES_OF_A_MOULDED_PART,
            });
        }

        let [mut least, mut most] = reach_of_the_shapes(&shapes);

        let extent = most.x - least.x;

        if !(least.is_finite() && most.is_finite() && extent > LEAST_EXTENT) {
            return Err(Unmoulded::NoLength);
        }

        let near = extent * SHARE_OF_A_LENGTH_SNAPPED_TO_AN_END;

        for vertex in shapes.iter_mut().flat_map(|shape| &mut shape.vertices) {
            if (vertex.at.x - least.x).abs() <= near {
                vertex.at.x = least.x;
            } else if (vertex.at.x - most.x).abs() <= near {
                vertex.at.x = most.x;
            }
        }

        [least, most] = reach_of_the_shapes(&shapes);

        let materials: Vec<Material> = model.materials.iter().map(placeholder_of).collect();

        let left_behind = [
            (!model.rig.skins.is_empty(), LeftBehind::Skins),
            (
                model.meshes.iter().any(|mesh| !mesh.morphs.is_empty()),
                LeftBehind::Morphs,
            ),
            (!model.rig.clips.is_empty(), LeftBehind::Motion),
            (!model.lamps.is_empty(), LeftBehind::Lamps),
        ]
        .into_iter()
        .filter_map(|(is_there, left)| is_there.then_some(left))
        .collect();

        Ok(Self {
            digest: digest_of(&shapes, &materials),
            shapes,
            materials,
            least,
            most,
            triangles,
            left_behind,
        })
    }

    pub fn left_behind(&self) -> &BTreeSet<LeftBehind> {
        &self.left_behind
    }

    pub const fn triangles(&self) -> usize {
        self.triangles
    }

    pub fn materials(&self) -> &[Material] {
        &self.materials
    }

    fn across(&self) -> f64 {
        DVec2::new(self.most.y - self.least.y, self.most.z - self.least.z).length()
    }

    fn reach_aside(&self, aside: f64) -> f64 {
        self.shapes
            .iter()
            .flat_map(|shape| &shape.vertices)
            .map(|vertex| DVec2::new(vertex.at.z + aside, vertex.at.y).length())
            .fold(0.0, f64::max)
    }
}

fn along_one(stock: &Stock, long: Option<f64>, x: f64) -> f64 {
    match long {
        Some(long) => (x - (stock.least.x + stock.most.x - long) / 2.0) / long,
        None => (x - stock.least.x) / (stock.most.x - stock.least.x),
    }
}

impl Stretched {
    fn metres(&self) -> f64 {
        self.gone[self.gone.len() - 1]
    }

    fn gone_at(&self, length: u64, along: f64) -> f64 {
        let lengths = length as f64 + along;
        let all = self.lengths as f64;

        if lengths == all {
            self.metres()
        } else {
            self.metres() * lengths / all
        }
    }

    fn segment(&self, gone: f64) -> (usize, f64) {
        let segments = self.gone.len() - 1;
        let at = self
            .gone
            .partition_point(|before| *before <= gone)
            .clamp(1, segments)
            - 1;
        let [from, to] = [self.gone[at], self.gone[at + 1]];

        let share = if gone == from || to <= from {
            0.0
        } else if gone == to {
            1.0
        } else {
            (gone - from) / (to - from)
        };

        (at, share)
    }
}

fn between<T: Copy>(one: T, other: T, share: f64, mixed: impl Fn(T, T, f64) -> T) -> T {
    if share == 0.0 {
        one
    } else if share == 1.0 {
        other
    } else {
        mixed(one, other, share)
    }
}

fn mixed_ways(one: DVec3, other: DVec3, share: f64) -> DVec3 {
    one.lerp(other, share)
}

fn comes_first(one: &Vertex, other: &Vertex) -> bool {
    one.at
        .x
        .total_cmp(&other.at.x)
        .then(one.at.y.total_cmp(&other.at.y))
        .then(one.at.z.total_cmp(&other.at.z))
        .is_le()
}

fn cut_between(one: &Vertex, other: &Vertex, plane: f64) -> Vertex {
    let [from, to] = if comes_first(one, other) {
        [one, other]
    } else {
        [other, one]
    };

    let share = (plane - from.at.x) / (to.at.x - from.at.x);

    let mut beside = from.beside;

    for (into, to) in beside.iter_mut().zip(to.beside) {
        *into += (to - *into) * share;
    }

    Vertex {
        at: from.at.lerp(to.at, share).with_x(plane),
        normal: from.normal.lerp(to.normal, share),
        tangent: from.tangent.lerp(to.tangent, share),
        handed: from.handed,
        spot: from.spot.lerp(to.spot, share),
        beside,
    }
}

fn clipped(corners: &[Vertex], plane: f64, keeps_above: bool) -> Vec<Vertex> {
    let side = |vertex: &Vertex| {
        let past = vertex.at.x - plane;

        if keeps_above { past } else { -past }
    };

    let mut kept = Vec::with_capacity(corners.len() + 1);

    for (number, corner) in corners.iter().enumerate() {
        let next = &corners[(number + 1) % corners.len()];
        let [here, there] = [side(corner), side(next)];

        if here >= 0.0 {
            kept.push(*corner);
        }

        if here * there < 0.0 {
            kept.push(cut_between(corner, next, plane));
        }
    }

    kept
}

fn cut_at(triangle: [Vertex; 3], planes: &[f64], into: &mut Vec<Vec<Vertex>>) {
    let alongs = triangle.map(|vertex| vertex.at.x);
    let least = alongs.into_iter().fold(f64::INFINITY, f64::min);
    let most = alongs.into_iter().fold(f64::NEG_INFINITY, f64::max);

    let first = planes.partition_point(|plane| *plane <= least);
    let last = planes.partition_point(|plane| *plane < most);

    let mut rest = triangle.to_vec();

    for plane in &planes[first..last.max(first)] {
        into.push(clipped(&rest, *plane, false));
        rest = clipped(&rest, *plane, true);
    }

    into.push(rest);
}

impl Moulded {
    pub fn of(track: Track, stock: Arc<Stock>, lies: Lies) -> Self {
        let extent = stock.most.x - stock.least.x;
        let long = lies
            .long
            .filter(|long| long.is_finite())
            .unwrap_or(extent)
            .max(SHORTEST_LENGTH);

        let reach = stock.reach_aside(lies.aside);
        let longest_step = track
            .stations
            .windows(2)
            .map(|pair| pair[0].at.distance(pair[1].at))
            .fold(0.0, f64::max);

        let half = (LONGEST_PART.max(long * 2.0) / 2.0
            + reach * 2.0
            + (extent - long).max(0.0)
            + longest_step)
            .log2()
            .ceil()
            .exp2() as f32;

        let stretches: Vec<Stretched> = track
            .stretches()
            .map(|stations| {
                let mut gone = vec![0.0];

                for pair in track.stations[stations.start..=stations.end].windows(2) {
                    gone.push(gone[gone.len() - 1] + pair[0].at.distance(pair[1].at));
                }

                let metres = gone[gone.len() - 1];

                Stretched {
                    stations,
                    gone,
                    lengths: whole_units(metres, long) as u64,
                }
            })
            .collect();

        let mut moulded = Self {
            track,
            stock,
            lies,
            long,
            half,
            stretches,
            pieces: Vec::new(),
            left_out: 0,
            parts: Vec::new(),
        };

        moulded.is_cut_into_parts();

        moulded
    }

    fn is_cut_into_parts(&mut self) {
        let triangles = self.stock.triangles;
        let mut room = ((MOST_TRIANGLES_MOULDED / triangles) as u64).min(MOST_LENGTHS);

        for number in 0..self.stretches.len() {
            let stretch = &self.stretches[number];
            let lengths = stretch.lengths.min(room);
            let each = stretch.metres() / stretch.lengths as f64;

            let a_part = ((LONGEST_PART / each.max(SHORTEST_LENGTH)).floor() as u64)
                .min((MOST_TRIANGLES_OF_A_MOULDED_PART / triangles) as u64)
                .max(1);

            self.left_out += stretch.lengths - lengths;
            room -= lengths;

            let mut from = 0;

            while from < lengths {
                let to = (from + a_part).min(lengths);

                self.takes(number, from..to);
                from = to;
            }
        }
    }

    fn step(&self) -> f64 {
        f64::from(self.half) / f64::from(i16::MAX)
    }

    fn stations_of(&self, stretch: &Stretched, lengths: &Range<u64>) -> Range<usize> {
        let along = |x: f64| along_one(&self.stock, self.lies.long, x);
        let from = stretch.gone_at(lengths.start, along(self.stock.least.x).min(0.0));
        let to = stretch.gone_at(lengths.end - 1, along(self.stock.most.x).max(1.0));

        let first = stretch.segment(from).0;
        let (last, share) = stretch.segment(to);

        let last = if share == 0.0 { last } else { last + 1 };

        first..last.max(first + 1).min(stretch.gone.len() - 1)
    }

    fn takes(&mut self, number: usize, lengths: Range<u64>) {
        let stretch = &self.stretches[number];
        let within = self.stations_of(stretch, &lengths);

        let stations = &self.track.stations[stretch.stations.start..=stretch.stations.end]
            [within.start..=within.end];

        let least = stations
            .iter()
            .fold(DVec3::INFINITY, |least, station| least.min(station.at));
        let most = stations
            .iter()
            .fold(DVec3::NEG_INFINITY, |most, station| most.max(station.at));

        let step = self.step();
        let middle = (least.midpoint(most) / step).round() * step;
        let beyond = self.stock.reach_aside(self.lies.aside)
            + (self.stock.most.x - self.stock.least.x - self.long).max(0.0)
            + step;
        let reach = (most - least) / 2.0 + beyond;

        let piece = Piece {
            middle,
            stretch: number,
            lengths,
        };
        let name = self.name_of(&piece);

        self.parts
            .push(Part::moulded(name, middle, reach, self.pieces.len()));
        self.pieces.push(piece);
    }

    fn name_of(&self, piece: &Piece) -> [u8; BYTES_OF_A_NAME] {
        let stretch = &self.stretches[piece.stretch];
        let mut hasher = blake3::Hasher::new();

        hasher.update(b"moulded along a curve");
        hasher.update(&MOULDED_AS.to_le_bytes());
        hasher.update(&self.stock.digest);
        hasher.update(&self.half.to_le_bytes());

        for part in [self.long, self.lies.aside, stretch.metres()] {
            hasher.update(&part.to_le_bytes());
        }

        for part in [stretch.lengths, piece.lengths.start, piece.lengths.end] {
            hasher.update(&part.to_le_bytes());
        }

        let reach = self.stock.reach_aside(self.lies.aside);

        for number in self.stations_of(stretch, &piece.lengths).start
            ..=self.stations_of(stretch, &piece.lengths).end
        {
            let station = &self.track.stations[stretch.stations.start + number];
            let bends = station
                .bends
                .filter(|bend| bend.room.min(bend.room_behind) < reach);
            let (inward, rooms) = bends.map_or((DVec3::ZERO, [reach; 2]), |bend| {
                (
                    bend.inward,
                    [bend.room, bend.room_behind].map(|room| room.min(reach)),
                )
            });

            hasher.update(&stretch.gone[number].to_le_bytes());

            for way in [
                station.at - piece.middle,
                station.leads,
                station.up,
                station.side,
                inward,
            ] {
                for part in way.to_array() {
                    hasher.update(&part.to_le_bytes());
                }
            }

            for room in rooms {
                hasher.update(&room.to_le_bytes());
            }
        }

        *hasher.finalize().as_bytes()
    }

    pub const fn left_out(&self) -> u64 {
        self.left_out
    }

    pub const fn track(&self) -> &Track {
        &self.track
    }

    pub fn across(&self) -> f64 {
        self.stock.across()
    }

    fn stations(&self, stretch: &Stretched, segment: usize) -> [&Station; 2] {
        let first = stretch.stations.start + segment;

        [&self.track.stations[first], &self.track.stations[first + 1]]
    }

    fn corner_at(
        &self,
        stretch: &Stretched,
        vertex: &Vertex,
        in_steps: impl Fn(DVec3) -> [f32; 3],
    ) -> Corner {
        let gone = vertex.at.x;
        let (segment, share) = stretch.segment(gone);
        let [from, to] = self.stations(stretch, segment);

        let section = Vec2::new((vertex.at.z + self.lies.aside) as f32, vertex.at.y as f32);
        let at = between(
            beside(from, section),
            beside(to, section),
            share,
            mixed_ways,
        );

        let leads = between(from.leads, to.leads, share, mixed_ways);
        let up = between(from.up, to.up, share, mixed_ways);
        let side = between(from.side, to.side, share, mixed_ways);
        let stretched = stretch.metres() / (stretch.lengths as f64 * self.long);

        let normal = (up.cross(side) * vertex.normal.x
            + side.cross(leads) * vertex.normal.y * stretched
            + leads.cross(up) * vertex.normal.z * stretched)
            .normalize_or(up.normalize_or(DVec3::Y))
            .as_vec3();
        let along =
            leads * vertex.tangent.x * stretched + up * vertex.tangent.y + side * vertex.tangent.z;

        let [x, y, z, _] = tangent(along.as_vec3(), normal);

        Corner {
            position: in_steps(at),
            normal: normal.to_array(),
            tangent: [x, y, z, vertex.handed],
            at: vertex.spot.as_vec2().to_array(),
        }
    }

    fn held_beside(what: Beside, vertex: &Vertex, into: &mut Vec<u8>) {
        if what.is_tinted {
            into.extend(packed_tint(
                [0, 1, 2, 3].map(|part| vertex.beside[part] as f32),
            ));
        }

        for set in 0..usize::from(what.sets) {
            let from = WIDTH_OF_A_TINT + set * WIDTH_OF_A_SPOT;

            into.extend(packed_spot([
                vertex.beside[from] as f32,
                vertex.beside[from + 1] as f32,
            ]));
        }
    }

    pub fn strips(&self, part: &Part) -> Vec<Strip> {
        let piece = &self.pieces[part.number()];
        let stretch = &self.stretches[piece.stretch];
        let step = self.step();
        let in_steps = |at: DVec3| {
            let origin = (part.middle / step).round();

            (((at / step).round() - origin) * step).as_vec3().to_array()
        };

        self.stock
            .shapes
            .iter()
            .map(|shape| {
                let mut strip = Strip {
                    grid: Grid {
                        centre: [0.0; 3],
                        half: self.half,
                    },
                    corners: Vec::new(),
                    indices: Vec::new(),
                    material: shape.material,
                    besides: Besides {
                        what: shape.what,
                        bytes: Vec::new(),
                    },
                };
                let mut polygons = Vec::new();

                for length in piece.lengths.clone() {
                    let carried: Vec<Vertex> = shape
                        .vertices
                        .iter()
                        .map(|vertex| {
                            let along = along_one(&self.stock, self.lies.long, vertex.at.x);

                            Vertex {
                                at: vertex.at.with_x(stretch.gone_at(length, along)),
                                ..*vertex
                            }
                        })
                        .collect();
                    let mut held: Vec<Option<u32>> = vec![None; carried.len()];

                    for triangle in &shape.triangles {
                        let of = triangle.map(|corner| carried[corner as usize]);
                        let planes = &stretch.gone[1..stretch.gone.len() - 1];

                        polygons.clear();
                        cut_at(of, planes, &mut polygons);

                        if let [whole] = polygons.as_slice()
                            && whole.as_slice() == of.as_slice()
                        {
                            let corners = triangle.map(|corner| {
                                *held[corner as usize].get_or_insert_with(|| {
                                    let vertex = &carried[corner as usize];

                                    strip
                                        .corners
                                        .push(self.corner_at(stretch, vertex, in_steps));
                                    Self::held_beside(shape.what, vertex, &mut strip.besides.bytes);

                                    strip.corners.len() as u32 - 1
                                })
                            });

                            strip.takes(corners);

                            continue;
                        }

                        for polygon in &polygons {
                            let first = strip.corners.len() as u32;

                            for vertex in polygon {
                                strip
                                    .corners
                                    .push(self.corner_at(stretch, vertex, in_steps));
                                Self::held_beside(shape.what, vertex, &mut strip.besides.bytes);
                            }

                            for nth in 2..polygon.len() as u32 {
                                strip.takes([first, first + nth - 1, first + nth]);
                            }
                        }
                    }
                }

                strip
            })
            .collect()
    }
}

impl Draws for Moulded {
    fn parts(&self) -> &[Part] {
        &self.parts
    }

    fn across(&self) -> f64 {
        Self::across(self)
    }

    fn strips(&self, part: &Part) -> Vec<Strip> {
        Self::strips(self, part)
    }

    fn materials(&self, _part: &Part) -> &[Material] {
        self.stock.materials()
    }
}

impl Abreast {
    pub fn of(drawn: Arc<dyn Draws>, moulded: Arc<Moulded>) -> Self {
        let parts = drawn
            .parts()
            .iter()
            .chain(&moulded.parts)
            .cloned()
            .collect();

        Self {
            drawn,
            moulded,
            parts,
        }
    }

    fn whose(&self, part: &Part) -> &dyn Draws {
        if part.is_moulded {
            &*self.moulded
        } else {
            &*self.drawn
        }
    }
}

impl Draws for Abreast {
    fn parts(&self) -> &[Part] {
        &self.parts
    }

    fn across(&self) -> f64 {
        self.drawn.across().max(self.moulded.across())
    }

    fn strips(&self, part: &Part) -> Vec<Strip> {
        self.whose(part).strips(part)
    }

    fn materials(&self, part: &Part) -> &[Material] {
        self.whose(part).materials(part)
    }
}

#[cfg(test)]
mod tests;
