use std::iter::repeat_n;

use glam::{Mat3, Vec3};
use laurus_asset::{Follows, Mesh, Model, Placing};
use laurus_core::{Corner, Grid, Hierarchy, Hold};
use laurus_physics::{MOST_CORNERS_OF_A_CLOTH, Unwoven, Weave};
use laurus_render::Pose;

use super::laid_out;

pub const UNMOVED: [[f32; 4]; 3] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
];

#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum NoCloth {
    #[error("its corners are held by joints, and a cloth hangs by its pins alone")]
    IsPosed,
    #[error("it cannot be woven")]
    Unwoven {
        #[source]
        source: Unwoven,
    },
}

struct Baked {
    corners: Vec<Corner>,
    of: usize,
}

fn baked(model: &Model, placing: &Placing) -> Baked {
    let (turned, at) = laid_out(placing.rows);
    let of = placing.mesh as usize;
    let mesh = &model.meshes[of];
    let faces = turned.inverse().transpose();
    let (corners, _) = mesh.corners.as_chunks();
    let turns_over = turned.determinant() < 0.0;

    let corners = corners
        .iter()
        .map(|bytes| {
            let corner = mesh.grid.unpacked(bytes);
            let [x, y, z, handed] = corner.tangent;

            let along = (turned * Vec3::new(x, y, z)).normalize_or_zero();

            Corner {
                position: (turned * Vec3::from(corner.position) + at).to_array(),
                normal: (faces * Vec3::from(corner.normal))
                    .normalize_or_zero()
                    .to_array(),
                tangent: along
                    .extend(if turns_over { -handed } else { handed })
                    .to_array(),
                at: corner.at,
            }
        })
        .collect();

    Baked { corners, of }
}

fn turned_over(placing: &Placing) -> bool {
    let (turned, _): (Mat3, Vec3) = laid_out(placing.rows);

    turned.determinant() < 0.0
}

pub struct Laid {
    baked: Vec<Baked>,
    pub points: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

pub fn is_posed(model: &Model) -> bool {
    model
        .placings
        .iter()
        .any(|placing| placing.follows != Follows::Nothing)
}

impl Laid {
    pub fn of(model: &Model) -> Self {
        let baked: Vec<Baked> = model
            .placings
            .iter()
            .map(|placing| baked(model, placing))
            .collect();

        let mut points = Vec::new();
        let mut triangles = Vec::new();

        for baked in &baked {
            let from = points.len() as u32;
            let (indices, _) = model.meshes[baked.of].indices.as_chunks::<3>();

            points.extend(baked.corners.iter().map(|corner| corner.position));
            triangles.extend(
                indices
                    .iter()
                    .map(|corners| corners.map(|corner| from + corner)),
            );
        }

        Self {
            baked,
            points,
            triangles,
        }
    }

    pub fn hangs_by(self, model: &mut Model, holds: impl IntoIterator<Item = Hold>) {
        let mut holds = holds.into_iter();

        let meshes: Vec<Mesh> = self
            .baked
            .iter()
            .zip(&model.placings)
            .filter_map(|(baked, placing)| {
                let mesh = &model.meshes[baked.of];
                let positions = baked.corners.iter().map(|corner| corner.position);
                let holds = holds
                    .by_ref()
                    .take(baked.corners.len())
                    .flat_map(|hold| hold.packed())
                    .collect();
                let grid = Grid::around(positions)?;

                let mut indices = mesh.indices.clone();

                if turned_over(placing) {
                    for corners in indices.as_chunks_mut::<3>().0 {
                        corners.swap(1, 2);
                    }
                }

                Some(Mesh {
                    grid,
                    corners: baked
                        .corners
                        .iter()
                        .flat_map(|corner| grid.packed(corner))
                        .collect(),
                    indices,
                    material: mesh.material,
                    holds,
                    besides: mesh.besides.clone(),
                    morphs: Vec::new(),
                    clumps: mesh.clumps.clone(),
                    hierarchy: Hierarchy::default(),
                    pages: Vec::new(),
                })
            })
            .collect();

        model.placings = (0..meshes.len())
            .map(|mesh| Placing {
                mesh: mesh as u32,
                rows: UNMOVED,
                follows: Follows::Nothing,
                morphs: None,
            })
            .collect();
        model.meshes = meshes;
    }
}

pub fn woven(model: &mut Model) -> Result<Weave, NoCloth> {
    if is_posed(model) {
        return Err(NoCloth::IsPosed);
    }

    let laid = Laid::of(model);
    let weave =
        Weave::of(&laid.points, &laid.triangles).map_err(|source| NoCloth::Unwoven { source })?;

    laid.hangs_by(
        model,
        weave
            .stands_for()
            .iter()
            .map(|corner| Hold::strongest([(*corner as u16, 1.0)])),
    );

    Ok(weave)
}

pub fn unmoved(corners: usize) -> Pose {
    Pose::of(repeat_n(UNMOVED, corners))
}

const _: () = assert!(MOST_CORNERS_OF_A_CLOTH <= u16::MAX as usize);
