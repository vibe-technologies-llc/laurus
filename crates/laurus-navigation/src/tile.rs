use std::{collections::BTreeSet, fmt};

use glam::{DVec2, DVec3};
use rerecast::{
    Aabb3d, AreaType, BuildContoursFlags, CompactHeightfield, Heightfield, HeightfieldBuilder,
    PolygonNavmesh, RegionId, TriMesh,
};

use crate::{
    error::{Error, Result},
    filling::{Shape, slices},
    footing::{Footing, Underfoot},
    ladders::ladder_of,
    ledges::{Columns, past_the_ledges_of},
    link::Sought,
    mesh::Join,
    profile::seen_from_the_side,
    seen::Seen,
    stride::{Cells, METRES_OF_A_TILE, Stride},
    upright::stood_upright,
};

const MOST_RISES_OF_A_TILE: f64 = 60_000.0;
const RISES_BELOW_THE_LOWEST: f64 = 2.0;
const NEVER_WALKED_FOR_BEING_LEVEL: u16 = 0;

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct TileAt {
    pub x: i32,
    pub z: i32,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Edge {
    West,
    South,
    East,
    North,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Wall,
    Within(u32),
    Border(Edge),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Polygon {
    pub corners: Vec<u32>,
    pub sides: Vec<Side>,
    pub middle: DVec3,
    pub least: DVec3,
    pub most: DVec3,
    pub footing: Footing,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tile {
    pub(crate) at: TileAt,
    pub(crate) corners: Vec<DVec3>,
    pub(crate) polygons: Vec<Polygon>,
    pub(crate) links: Vec<Sought>,
    pub(crate) forks: Vec<(u32, Join)>,
}

impl fmt::Display for TileAt {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "({}, {})", self.x, self.z)
    }
}

impl Edge {
    pub const ALL: [Self; 4] = [Self::West, Self::South, Self::East, Self::North];

    fn numbered(number: u16) -> Self {
        match number & 3 {
            0 => Self::West,
            1 => Self::South,
            2 => Self::East,
            _ => Self::North,
        }
    }

    pub const fn opposite(self) -> Self {
        match self {
            Self::West => Self::East,
            Self::South => Self::North,
            Self::East => Self::West,
            Self::North => Self::South,
        }
    }

    pub(crate) const fn runs_along_z(self) -> bool {
        matches!(self, Self::West | Self::East)
    }
}

impl TileAt {
    pub fn of(at: DVec3) -> Self {
        Self {
            x: (at.x / METRES_OF_A_TILE).floor() as i32,
            z: (at.z / METRES_OF_A_TILE).floor() as i32,
        }
    }

    pub fn least(self) -> DVec2 {
        DVec2::new(f64::from(self.x), f64::from(self.z)) * METRES_OF_A_TILE
    }

    pub fn beyond(self, edge: Edge) -> Self {
        match edge {
            Edge::West => Self {
                x: self.x - 1,
                ..self
            },
            Edge::East => Self {
                x: self.x + 1,
                ..self
            },
            Edge::South => Self {
                z: self.z + 1,
                ..self
            },
            Edge::North => Self {
                z: self.z - 1,
                ..self
            },
        }
    }

    pub fn within(at: DVec3, reach: f64) -> Vec<Self> {
        let [least, most] = [at - reach, at + reach].map(Self::of);

        (least.x..=most.x)
            .flat_map(|x| (least.z..=most.z).map(move |z| Self { x, z }))
            .filter(|tile| tile.distance_to(at) <= reach)
            .collect()
    }

    pub fn distance_to(self, at: DVec3) -> f64 {
        let least = self.least();
        let most = least + METRES_OF_A_TILE;
        let flat = DVec2::new(at.x, at.z);

        flat.distance(flat.clamp(least, most))
    }
}

fn reach_of(shapes: &[Shape]) -> [f64; 2] {
    shapes
        .iter()
        .flat_map(|shape| shape.triangles.iter().flatten())
        .fold(
            [f64::INFINITY, f64::NEG_INFINITY],
            |[least, most], corner| [least.min(corner.y), most.max(corner.y)],
        )
}

fn walkable(stride: &Stride, corners: [DVec3; 3]) -> AreaType {
    if stride.is_flat_enough(corners) {
        AreaType::DEFAULT_WALKABLE
    } else {
        AreaType::NOT_WALKABLE
    }
}

fn laid_out<'a>(
    stride: &Stride,
    origin: DVec3,
    shapes: impl Iterator<Item = &'a Shape>,
    frame: [f64; 2],
) -> TriMesh {
    let across = stride.cells().across;
    let [least, most] = frame;

    let mut triangles: Vec<([DVec3; 3], AreaType)> = Vec::new();

    for shape in shapes {
        let local = Shape {
            triangles: shape
                .triangles
                .iter()
                .map(|corners| corners.map(|corner| corner - origin))
                .collect(),
            is_filled: shape.is_filled,
            ..Shape::default()
        };

        triangles.extend(
            slices(&local, across, least, most)
                .into_iter()
                .map(|corners| (corners, AreaType::NOT_WALKABLE)),
        );
        triangles.extend(local.triangles.into_iter().map(|corners| {
            let area = if shape.is_loose {
                AreaType::NOT_WALKABLE
            } else {
                walkable(stride, corners)
            };

            (corners, area)
        }));
    }

    TriMesh {
        vertices: triangles
            .iter()
            .flat_map(|(corners, _)| corners)
            .map(|corner| corner.as_vec3().to_array().into())
            .collect(),
        indices: (0..triangles.len() as u32)
            .map(|index| [index * 3, index * 3 + 1, index * 3 + 2].into())
            .collect(),
        area_types: triangles.iter().map(|(_, area)| *area).collect(),
    }
}

fn side_of(neighbour: u16) -> Side {
    if neighbour == PolygonNavmesh::NO_CONNECTION {
        Side::Wall
    } else if neighbour & RegionId::BORDER_REGION.bits() != 0 {
        Side::Border(Edge::numbered(neighbour))
    } else {
        Side::Within(u32::from(neighbour))
    }
}

fn area_of(footing: Footing) -> AreaType {
    match footing.number() {
        0 => AreaType::DEFAULT_WALKABLE,
        number => AreaType::from(number as u8),
    }
}

fn footing_of(area: AreaType) -> Footing {
    if area == AreaType::DEFAULT_WALKABLE {
        Footing::PLAIN
    } else {
        Footing::numbered(usize::from(area.0)).unwrap_or(Footing::PLAIN)
    }
}

fn parted_by_kind(compact: &mut CompactHeightfield, origin: DVec3, underfoot: Underfoot<'_>) {
    let across = f64::from(compact.cell_size);
    let rise = f64::from(compact.cell_height);
    let corner = origin
        + DVec3::new(
            f64::from(compact.aabb.min.x),
            f64::from(compact.aabb.min.y),
            f64::from(compact.aabb.min.z),
        );
    let wide = usize::from(compact.width);

    for (index, cell) in compact.cells.iter().enumerate() {
        let [x, z] = [index % wide, index / wide].map(|along| (along as f64 + 0.5) * across);

        for span in cell.index_range() {
            if !compact.areas[span].is_walkable() {
                continue;
            }

            let up = f64::from(compact.spans[span].y) * rise;

            compact.areas[span] = area_of(underfoot(corner + DVec3::new(x, up, z)));
        }
    }
}

impl Tile {
    pub fn built(at: TileAt, stride: &Stride, shapes: &[Shape]) -> Result<Self> {
        Self::built_over(at, stride, shapes, None)
    }

    pub fn built_over(
        at: TileAt,
        stride: &Stride,
        shapes: &[Shape],
        underfoot: Option<Underfoot<'_>>,
    ) -> Result<Self> {
        let [lowest, highest] = reach_of(shapes);

        if shapes.iter().all(|shape| shape.triangles.is_empty()) && stride.seen != Seen::FromAbove {
            return Ok(Self {
                at,
                ..Self::default()
            });
        }

        let is_somewhere = shapes
            .iter()
            .flat_map(|shape| shape.triangles.iter().flatten())
            .all(|corner| corner.y.is_finite());

        if !is_somewhere {
            return Err(Error::NotFinite { at });
        }

        match stride.seen {
            Seen::InDepth => Self::laid_in_cells(at, stride, shapes, [lowest, highest], underfoot),
            Seen::FromTheSide => Ok(seen_from_the_side(at, stride, shapes, underfoot)),

            Seen::FromAbove => {
                let shapes = stood_upright(at, stride, shapes);
                let stride = Stride {
                    leaves_the_ground: false,
                    ..*stride
                };

                Self::laid_in_cells(at, &stride, &shapes, reach_of(&shapes), underfoot)
            }
        }
    }

    fn laid_in_cells(
        at: TileAt,
        stride: &Stride,
        shapes: &[Shape],
        [lowest, highest]: [f64; 2],
        underfoot: Option<Underfoot<'_>>,
    ) -> Result<Self> {
        let empty = Self {
            at,
            ..Self::default()
        };

        let cells = stride.cells();
        let corner = at.least();

        let origin = DVec3::new(
            corner.x,
            lowest - RISES_BELOW_THE_LOWEST * cells.rise,
            corner.y,
        );
        let rises = ((highest - origin.y) / cells.rise + RISES_BELOW_THE_LOWEST)
            .ceil()
            .min(MOST_RISES_OF_A_TILE);
        let border = f64::from(cells.border) * cells.across;
        let across = f64::from(cells.in_a_tile) * cells.across;

        let framed = Aabb3d {
            min: [-border as f32, 0.0, -border as f32].into(),
            max: [
                (across + border) as f32,
                (rises * cells.rise) as f32,
                (across + border) as f32,
            ]
            .into(),
        };
        let [still, loose] = [false, true].map(|is_loose| {
            let of_a_kind = shapes.iter().filter(|shape| shape.is_loose == is_loose);

            laid_out(stride, origin, of_a_kind, [-border, across + border])
        });

        let climbed = shapes
            .iter()
            .flat_map(|shape| ladder_of(shape, at, stride))
            .collect();

        let laid = polygons_of(
            at,
            &cells,
            framed,
            [&still, &loose],
            stride.leaves_the_ground,
            |compact| {
                if let Some(underfoot) = underfoot {
                    parted_by_kind(compact, origin, underfoot);
                }
            },
        )?;
        let Some((polygons, columns)) = laid else {
            return Ok(Self {
                links: climbed,
                ..empty
            });
        };

        let mut tile = Self {
            links: climbed,
            ..Self::from_polygons(at, &cells, origin, &polygons)
        };

        if let Some(columns) = columns {
            let ledges = past_the_ledges_of(&tile, &columns, &cells, origin);

            tile.links.extend(ledges);
        }

        Ok(tile)
    }

    fn from_polygons(at: TileAt, cells: &Cells, origin: DVec3, built: &PolygonNavmesh) -> Self {
        let corners: Vec<DVec3> = built
            .vertices
            .iter()
            .map(|corner| {
                origin
                    + DVec3::new(
                        f64::from(corner.x) * cells.across,
                        f64::from(built.aabb.min.y) + f64::from(corner.y) * cells.rise,
                        f64::from(corner.z) * cells.across,
                    )
            })
            .collect();
        let corners_of_one = usize::from(built.max_vertices_per_polygon);

        let polygons = built
            .polygons
            .chunks_exact(corners_of_one)
            .zip(built.polygon_neighbors.chunks_exact(corners_of_one))
            .zip(&built.areas)
            .map(|((around, neighbours), area)| {
                let count = around
                    .iter()
                    .position(|corner| *corner == PolygonNavmesh::NO_INDEX)
                    .unwrap_or(corners_of_one);
                let ring: Vec<u32> = around[..count].iter().map(|at| u32::from(*at)).collect();
                let points = ring.iter().map(|corner| corners[*corner as usize]);

                let middle = points.clone().sum::<DVec3>() / count.max(1) as f64;
                let least = points.clone().fold(DVec3::INFINITY, DVec3::min);
                let most = points.fold(DVec3::NEG_INFINITY, DVec3::max);

                Polygon {
                    sides: neighbours[..count]
                        .iter()
                        .map(|side| side_of(*side))
                        .collect(),
                    corners: ring,
                    middle,
                    least,
                    most,
                    footing: footing_of(*area),
                }
            })
            .collect();

        Self {
            at,
            corners,
            polygons,
            links: Vec::new(),
            forks: Vec::new(),
        }
    }

    pub const fn at(&self) -> TileAt {
        self.at
    }

    pub fn is_empty(&self) -> bool {
        self.polygons.is_empty()
    }

    pub fn polygons(&self) -> usize {
        self.polygons.len()
    }

    pub fn footings(&self) -> impl Iterator<Item = Footing> + '_ {
        self.polygons.iter().map(|polygon| polygon.footing)
    }

    pub(crate) fn footings_but_plain(&self) -> BTreeSet<Footing> {
        self.footings()
            .filter(|footing| *footing != Footing::PLAIN)
            .collect()
    }

    pub fn outlines(&self) -> impl Iterator<Item = Vec<DVec3>> + '_ {
        self.polygons.iter().map(|polygon| {
            polygon
                .corners
                .iter()
                .map(|corner| self.corners[*corner as usize])
                .collect()
        })
    }

    pub(crate) fn corner(&self, polygon: u32, index: usize) -> DVec3 {
        let polygon = &self.polygons[polygon as usize];

        self.corners[polygon.corners[index % polygon.corners.len()] as usize]
    }

    pub(crate) fn side(&self, polygon: u32, index: usize) -> [DVec3; 2] {
        [self.corner(polygon, index), self.corner(polygon, index + 1)]
    }

    pub(crate) fn height_within(&self, polygon: u32, at: DVec2) -> Option<f64> {
        let ring = &self.polygons[polygon as usize].corners;
        let flat = |corner: u32| {
            let corner = self.corners[corner as usize];

            (DVec2::new(corner.x, corner.z), corner.y)
        };

        let (first, first_height) = flat(ring[0]);

        ring.windows(2).skip(1).find_map(|pair| {
            let (one, one_height) = flat(pair[0]);
            let (other, other_height) = flat(pair[1]);

            let [u, v, w] = barycentric(at, [first, one, other])?;

            (u >= -1e-9 && v >= -1e-9 && w >= -1e-9)
                .then_some(u * first_height + v * one_height + w * other_height)
        })
    }

    pub(crate) fn nearest_within(&self, polygon: u32, at: DVec2) -> DVec3 {
        if let Some(height) = self.height_within(polygon, at) {
            return DVec3::new(at.x, height, at.y);
        }

        let count = self.polygons[polygon as usize].corners.len();

        (0..count)
            .map(|index| {
                let [one, other] = self.side(polygon, index);

                let (from, to) = (DVec2::new(one.x, one.z), DVec2::new(other.x, other.z));

                let along = to - from;
                let share = ((at - from).dot(along) / along.length_squared().max(f64::EPSILON))
                    .clamp(0.0, 1.0);

                one.lerp(other, share)
            })
            .min_by(|one, other| {
                let apart = |point: &DVec3| DVec2::new(point.x, point.z).distance_squared(at);

                apart(one).total_cmp(&apart(other))
            })
            .unwrap_or(self.polygons[polygon as usize].middle)
    }
}

fn barycentric(at: DVec2, [a, b, c]: [DVec2; 3]) -> Option<[f64; 3]> {
    let (ab, ac, ap) = (b - a, c - a, at - a);

    let whole = ab.perp_dot(ac);

    if whole.abs() < f64::EPSILON {
        return None;
    }

    let v = ap.perp_dot(ac) / whole;
    let w = ab.perp_dot(ap) / whole;

    Some([1.0 - v - w, v, w])
}

fn laid_in_cells(at: TileAt, heights: &mut Heightfield, mesh: &TriMesh, climb: u16) -> Result<()> {
    heights.rasterize_triangles(mesh, climb).map_err(|failed| {
        tracing::warn!(%at, %failed, "a triangle could not be laid in cells");

        Error::LaidInCells { at }
    })
}

fn polygons_of(
    at: TileAt,
    cells: &Cells,
    framed: Aabb3d,
    [still, loose]: [&TriMesh; 2],
    leaves_the_ground: bool,
    parted: impl FnOnce(&mut CompactHeightfield),
) -> Result<Option<(PolygonNavmesh, Option<Columns>)>> {
    let mut heights = HeightfieldBuilder {
        aabb: framed,
        cell_size: cells.across as f32,
        cell_height: cells.rise as f32,
    }
    .build()
    .map_err(|source| Error::Framed { at, source })?;

    let nothing = heights.clone();

    laid_in_cells(at, &mut heights, still, cells.climb)?;
    heights.filter_low_hanging_walkable_obstacles(cells.climb);
    laid_in_cells(at, &mut heights, loose, NEVER_WALKED_FOR_BEING_LEVEL)?;

    let columns = if leaves_the_ground {
        let mut loose_alone = nothing;

        laid_in_cells(at, &mut loose_alone, loose, NEVER_WALKED_FOR_BEING_LEVEL)?;

        Some(Columns::of(&heights, &loose_alone))
    } else {
        None
    };

    heights.filter_ledge_spans(cells.height, cells.climb);
    heights.filter_walkable_low_height_spans(cells.height);

    let mut compact = heights
        .into_compact(cells.height, cells.climb)
        .map_err(|failed| {
            tracing::warn!(%at, %failed, "the cells could not be packed");

            Error::Packed { at }
        })?;

    compact.erode_walkable_area(cells.radius);
    parted(&mut compact);
    compact.build_distance_field();
    compact
        .build_regions(cells.border, cells.least_region, cells.merged_region)
        .map_err(|failed| {
            tracing::warn!(%at, %failed, "the cells could not be parted into regions");

            Error::Parted { at }
        })?;

    let contours = compact.build_contours(
        cells.wanders,
        cells.longest_edge,
        BuildContoursFlags::default(),
    );

    if contours.contours.is_empty() {
        return Ok(None);
    }

    contours
        .into_polygon_mesh(cells.corners)
        .map(|polygons| Some((polygons, columns)))
        .map_err(|source| Error::Polygons { at, source })
}
