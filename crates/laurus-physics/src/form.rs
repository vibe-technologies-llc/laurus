use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    mem,
    sync::Arc,
};

use bevy_ecs::{component::Component, resource::Resource};
use glam::{DMat3, DQuat, DVec2, DVec3, Mat3, Vec3};
use laurus_core::{Filled, Further, Through, span};
use laurus_scene::Dress;
use rapier3d_f64::{
    parry::{
        shape::{HeightField, HeightFieldCellStatus},
        utils::Array2,
    },
    prelude::{Pose, Rotation, SharedShape, Vector},
};
use rayon::prelude::*;

use crate::{
    barriers::Barrier,
    breaking::Shard,
    felt::hull_felt_around,
    plane::{area_of, prism, silhouette},
    soft::Innards,
};

const LEAST_FELT: f64 = 0.02;
const LEAST_SHARE_FELT: f64 = 0.02;
const PARTS_OF_ONE_KEPT_APART: f64 = 4096.0;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cast {
    Mesh,
    Hull,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Piece {
    pub points: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
    pub placed: Vec<(Mat3, Vec3)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gaps {
    pub cells: Vec<[u32; 2]>,
    pub corners: Vec<DVec3>,
    pub triangles: Vec<[u32; 3]>,
}

#[derive(Clone)]
pub struct Form {
    pub(crate) parts: Vec<(Pose, SharedShape)>,
    pub(crate) share: f64,
}

#[derive(Clone, Default, Component)]
#[component(summary_tick)]
pub struct LaidForm(pub Option<Form>);

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cuts {
    pub pieces: u32,
    pub seed: u32,
    pub through: Option<Through>,
    pub further: Option<Further>,
}

#[derive(Default, Resource)]
pub struct Forms {
    cast: HashMap<(String, Cast), Form>,
    chips: HashMap<(Dress, Cuts), Vec<Form>>,
    cast_anew: HashSet<String>,
    barriers: HashMap<String, Arc<Barrier>>,
    innards: HashMap<(Dress, u32), Option<Arc<Innards>>>,
    changes_of_the_barriers: u64,
}

pub fn vector(of: DVec3) -> Vector {
    Vector::from_array(of.to_array())
}

pub fn pose(at: DVec3, turned: DQuat) -> Pose {
    Pose::from_parts(vector(at), Rotation::from_array(turned.to_array()))
}

struct Drawn {
    turned: DQuat,
    stretched: DMat3,
}

impl Drawn {
    fn from(matrix: Mat3) -> Self {
        let matrix = matrix.as_dmat3();
        let x = matrix.x_axis.normalize_or(DVec3::X);

        let y = matrix
            .y_axis
            .reject_from_normalized(x)
            .normalize_or(x.any_orthonormal_vector());
        let turned = DMat3::from_cols(x, y, x.cross(y));

        Self {
            turned: DQuat::from_mat3(&turned).normalize(),
            stretched: turned.transpose() * matrix,
        }
    }

    fn kept_apart_by(&self) -> [i64; 9] {
        self.stretched
            .to_cols_array()
            .map(|part| (part * PARTS_OF_ONE_KEPT_APART).round() as i64)
    }
}

fn without_what_is_too_small_to_feel(
    points: &[Vector],
    triangles: &[[u32; 3]],
) -> (Vec<Vector>, Vec<[u32; 3]>) {
    let (least, most) = points.iter().fold(
        (Vector::INFINITY, Vector::NEG_INFINITY),
        |(least, most), point| (least.min(*point), most.max(*point)),
    );

    let felt = ((most - least).max_element() * LEAST_SHARE_FELT).min(LEAST_FELT);

    if felt <= 0.0 {
        return (Vec::new(), Vec::new());
    }

    let mut kept: Vec<Vector> = Vec::new();
    let mut cells: HashMap<[i64; 3], u32> = HashMap::new();

    let stands_for: Vec<u32> = points
        .iter()
        .map(|point| {
            let cell = ((*point - least) / felt)
                .to_array()
                .map(|step| step.round() as i64);

            *cells.entry(cell).or_insert_with(|| {
                kept.push(*point);
                kept.len() as u32 - 1
            })
        })
        .collect();

    let mut seen: HashSet<[u32; 3]> = HashSet::new();

    let triangles = triangles
        .iter()
        .map(|corners| corners.map(|corner| stands_for[corner as usize]))
        .filter(|[a, b, c]| a != b && b != c && c != a)
        .filter(|corners| {
            let mut sorted = *corners;

            sorted.sort_unstable();
            seen.insert(sorted)
        })
        .collect();

    (kept, triangles)
}

impl Cast {
    fn shape(self, points: Vec<Vector>, triangles: &[[u32; 3]]) -> Option<SharedShape> {
        match self {
            Self::Hull => SharedShape::convex_hull(&points),

            Self::Mesh => {
                let (points, triangles) = without_what_is_too_small_to_feel(&points, triangles);

                SharedShape::trimesh(points, triangles).ok()
            }
        }
    }
}

impl Piece {
    fn cast(&self, cast: Cast, scale: f64) -> Vec<(Pose, SharedShape)> {
        let mut stretches: BTreeMap<[i64; 9], (DMat3, Vec<Pose>)> = BTreeMap::new();

        for (matrix, at) in &self.placed {
            let drawn = Drawn::from(*matrix);

            stretches
                .entry(drawn.kept_apart_by())
                .or_insert_with(|| (drawn.stretched * scale, Vec::new()))
                .1
                .push(pose(at.as_dvec3() * scale, drawn.turned));
        }

        stretches
            .into_values()
            .filter_map(|(stretched, poses)| {
                let points = self
                    .points
                    .iter()
                    .map(|point| vector(stretched * Vec3::from(*point).as_dvec3()))
                    .collect();

                Some((cast.shape(points, &self.triangles)?, poses))
            })
            .flat_map(|(shape, poses)| poses.into_iter().map(move |pose| (pose, shape.clone())))
            .collect()
    }
}

fn cast_filled(with: Filled) -> Option<(Pose, SharedShape)> {
    match with {
        Filled::Box([least, most]) => {
            let half = (most - least) / 2.0;

            Some((
                pose((least + most) / 2.0, DQuat::IDENTITY),
                SharedShape::cuboid(half.x, half.y, half.z),
            ))
        }

        Filled::Wedge(corners) => {
            SharedShape::convex_hull(&corners.map(vector)).map(|hull| (Pose::IDENTITY, hull))
        }
    }
}

impl Default for Form {
    fn default() -> Self {
        Self::of(Vec::new())
    }
}

impl Form {
    const fn of(parts: Vec<(Pose, SharedShape)>) -> Self {
        Self { parts, share: 1.0 }
    }

    pub fn cast(cast: Cast, pieces: &[Piece]) -> Self {
        Self {
            share: 1.0,
            parts: pieces
                .par_iter()
                .map_init(
                    || span("cast solid shapes"),
                    |_, piece| piece.cast(cast, 1.0),
                )
                .flatten_iter()
                .collect(),
        }
    }

    pub fn filled(with: impl IntoIterator<Item = Filled>) -> Self {
        Self::of(with.into_iter().filter_map(cast_filled).collect())
    }

    pub fn of_a_piece(points: impl IntoIterator<Item = [f32; 3]>) -> Self {
        let points: Vec<Vector> = points
            .into_iter()
            .map(|point| vector(Vec3::from(point).as_dvec3()))
            .collect();

        Self::of(
            hull_felt_around(&points)
                .map(|hull| (Pose::IDENTITY, hull))
                .into_iter()
                .collect(),
        )
    }

    pub fn joined(of: impl IntoIterator<Item = (Self, DVec3)>) -> Self {
        Self::of(
            of.into_iter()
                .flat_map(|(form, at)| {
                    form.parts.into_iter().map(move |(mut pose, shape)| {
                        pose.translation += vector(at);

                        (pose, shape)
                    })
                })
                .collect(),
        )
    }

    pub fn ground(wide: usize, deep: usize, height: impl Fn(usize, usize) -> f64) -> Option<Self> {
        Self::ground_left_by(wide, deep, height, &Gaps::default())
    }

    pub fn ground_left_by(
        wide: usize,
        deep: usize,
        height: impl Fn(usize, usize) -> f64,
        gaps: &Gaps,
    ) -> Option<Self> {
        if wide < 2 || deep < 2 {
            return None;
        }

        let heights = Array2::from_fn(deep, wide, |z, x| height(x, z));
        let size = Vector::new(1.0, 1.0, (deep - 1) as f64 / (wide - 1) as f64);

        let mut ground = HeightField::new(heights, size);

        for [x, z] in &gaps.cells {
            let [x, z] = [*x, *z].map(|at| at as usize);

            if x + 1 < wide && z + 1 < deep {
                ground.set_cell_status(z, x, HeightFieldCellStatus::CELL_REMOVED);
            }
        }

        let around_the_gaps = SharedShape::trimesh(
            gaps.corners.iter().copied().map(vector).collect(),
            gaps.triangles.clone(),
        );
        let shapes = [Some(SharedShape::new(ground)), around_the_gaps.ok()];

        Some(Self::of(
            shapes
                .into_iter()
                .flatten()
                .map(|shape| (Pose::IDENTITY, shape))
                .collect(),
        ))
    }

    pub fn as_seen_through(
        points: &[[f32; 3]],
        through: Through,
        cubic_metres: f64,
    ) -> Option<Self> {
        let way = through.way();
        let right = way.any_orthonormal_vector();

        let up = way.cross(right);

        let seen: Vec<DVec2> = points
            .iter()
            .map(|point| {
                let point = Vec3::from(*point).as_dvec3();

                DVec2::new(point.dot(right), point.dot(up))
            })
            .collect();
        let outline = silhouette(seen);
        let half_as_deep = outline
            .iter()
            .map(|corner| corner.abs().max_element())
            .fold(0.0, f64::max);

        let shape = prism(&outline, half_as_deep)?;
        let turned = DQuat::from_mat3(&DMat3::from_cols(right, up, way)).normalize();
        let filled = area_of(&outline) * half_as_deep * 2.0;

        Some(Self {
            parts: vec![(pose(DVec3::ZERO, turned), shape)],
            share: (cubic_metres / filled).clamp(0.0, 1.0),
        })
    }

    pub(crate) fn laid_out(&self, across: f64, rises: f64) -> Vec<(Pose, SharedShape)> {
        let size = Vector::new(across, rises, across);

        self.parts
            .iter()
            .filter_map(|(pose, shape)| {
                if let Some(around_a_gap) = shape.as_trimesh() {
                    return Some((*pose, SharedShape::new(around_a_gap.clone().scaled(size))));
                }

                let ground = shape.as_heightfield()?.clone().scaled(size);

                Some((*pose, SharedShape::new(ground)))
            })
            .collect()
    }

    pub(crate) fn scaled(&self, scale: f64) -> Vec<(Pose, SharedShape)> {
        if scale == 1.0 {
            return self.parts.clone();
        }

        self.parts
            .iter()
            .filter_map(|(pose, shape)| {
                let mut pose = *pose;

                pose.translation *= scale;

                Some((pose, scaled(shape, scale)?))
            })
            .collect()
    }
}

fn scaled(shape: &SharedShape, scale: f64) -> Option<SharedShape> {
    if let Some(mesh) = shape.as_trimesh() {
        return Some(SharedShape::new(mesh.clone().scaled(Vector::splat(scale))));
    }

    if let Some(cuboid) = shape.as_cuboid() {
        let half = cuboid.half_extents * scale;

        return Some(SharedShape::cuboid(half.x, half.y, half.z));
    }

    shape
        .as_convex_polyhedron()
        .and_then(|hull| hull.clone().scaled(Vector::splat(scale)))
        .map(SharedShape::new)
}

impl Forms {
    pub fn innards_of(&self, dress: &Dress, fine: u32) -> Option<&Arc<Innards>> {
        self.innards.get(&(dress.clone(), fine))?.as_ref()
    }

    pub fn is_filled_out(&self, dress: &Dress, fine: u32) -> bool {
        self.innards.contains_key(&(dress.clone(), fine))
    }

    pub fn is_filled_with(&mut self, dress: Dress, fine: u32, innards: Option<Arc<Innards>>) {
        self.innards.insert((dress, fine), innards);
    }

    pub fn keep(&mut self, file: String, cast: Cast, form: Form) {
        let before = self.cast.insert((file.clone(), cast), form);

        if before.is_some() {
            self.cast_anew.insert(file);
        }
    }

    pub fn keep_chips(&mut self, of: Dress, cuts: Cuts, chips: Vec<Form>) {
        let file = of.file.clone();
        let before = self.chips.insert((of, cuts), chips);

        if before.is_some() {
            self.cast_anew.insert(file);
        }
    }

    pub fn keep_barrier(&mut self, file: String, barrier: Option<Barrier>) {
        match barrier {
            Some(barrier) => self.barriers.insert(file, Arc::new(barrier)),
            None => self.barriers.remove(&file),
        };

        self.changes_of_the_barriers += 1;
    }

    pub fn barrier_of(&self, file: &str) -> Option<&Arc<Barrier>> {
        self.barriers.get(file)
    }

    pub const fn changes_of_the_barriers(&self) -> u64 {
        self.changes_of_the_barriers
    }

    pub fn let_go(&mut self, file: &str) {
        if self.barriers.remove(file).is_some() {
            self.changes_of_the_barriers += 1;
        }

        self.cast.retain(|(of, _), _| of != file);
        self.chips.retain(|(of, _), _| of.file != file);
        self.innards.retain(|(of, _), _| of.file != file);
    }

    pub(crate) fn shapes(&self) -> impl Iterator<Item = &SharedShape> {
        self.cast
            .values()
            .chain(self.chips.values().flatten())
            .flat_map(|form| &form.parts)
            .map(|(_, shape)| shape)
    }

    pub fn casts_of(&self, file: &str) -> BTreeSet<Cast> {
        self.cast
            .keys()
            .filter(|(of, _)| of == file)
            .map(|(_, cast)| *cast)
            .collect()
    }

    pub(crate) fn take_what_was_cast_anew(&mut self) -> HashSet<String> {
        mem::take(&mut self.cast_anew)
    }

    pub fn has(&self, file: &str, cast: Cast) -> bool {
        self.of(file, cast).is_some()
    }

    pub(crate) fn of_a_shard(&self, of: Dress, shard: &Shard) -> Option<&Form> {
        self.chips
            .get(&(of, shard.cuts()))?
            .get(shard.number as usize)
    }

    pub(crate) fn of(&self, file: &str, cast: Cast) -> Option<&Form> {
        self.cast.get(&(file.to_owned(), cast))
    }
}

#[cfg(test)]
mod tests {
    use rapier3d_f64::prelude::Vector;

    use super::without_what_is_too_small_to_feel;

    #[test]
    fn detail_too_small_to_feel_is_left_out_and_the_rest_stays_where_it_was() {
        let a_floor_with_a_pebble = [
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [0.0, 0.0, 4.0],
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
            [1.004, 0.0, 1.0],
            [1.0, 0.004, 1.0],
        ]
        .map(Vector::from_array);
        let triangles = [[0, 2, 1], [3, 2, 1], [4, 5, 6]];

        let (points, left) = without_what_is_too_small_to_feel(&a_floor_with_a_pebble, &triangles);

        assert_eq!(left, [[0, 2, 1]]);
        assert_eq!(
            points,
            a_floor_with_a_pebble[..3]
                .iter()
                .copied()
                .chain([a_floor_with_a_pebble[4]])
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn what_is_small_all_over_keeps_its_shape() {
        let a_pebble =
            [[0.0, 0.0, 0.0], [0.01, 0.0, 0.0], [0.0, 0.0, 0.01]].map(Vector::from_array);

        let (points, left) = without_what_is_too_small_to_feel(&a_pebble, &[[0, 1, 2]]);

        assert_eq!((points.len(), left.len()), (3, 1));
    }
}
