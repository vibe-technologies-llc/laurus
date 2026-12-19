use glam::{Vec2, Vec3};
use laurus_core::{Corner, Grid, Hold};

use crate::{
    error::{Error, Result, Unsupported},
    gltf::{data::Data, document::Primitive},
    model::Mesh,
};

const TRIANGLES: u32 = 4;
const STRIP: u32 = 5;
const FAN: u32 = 6;
const COMPRESSING: [&str; 2] = ["KHR_draco_mesh_compression", "KHR_meshopt_compression"];
const MOST_SETS_OF_JOINTS: usize = 4;
const SMALLEST_AREA: f32 = 1e-20;

fn finite_or_nothing(part: f32) -> f32 {
    if part.is_finite() { part } else { 0.0 }
}

fn in_triangles(mode: u32, indices: Vec<u32>) -> Result<Vec<u32>> {
    let in_threes = match mode {
        TRIANGLES => indices,

        STRIP => indices
            .windows(3)
            .enumerate()
            .flat_map(|(at, corners)| {
                if at % 2 == 0 {
                    [corners[0], corners[1], corners[2]]
                } else {
                    [corners[1], corners[0], corners[2]]
                }
            })
            .collect(),

        FAN => indices
            .get(1..)
            .unwrap_or_default()
            .windows(2)
            .flat_map(|corners| [indices[0], corners[0], corners[1]])
            .collect(),

        other => return Err(Error::Unsupported(Unsupported::PrimitiveMode(other))),
    };

    Ok(in_threes)
}

fn normals_of(positions: &[Vec3], indices: &[u32]) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; positions.len()];

    for triangle in indices.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|index| positions[index as usize]);

        let facing = (b - a).cross(c - a);

        for index in triangle {
            normals[*index as usize] += facing;
        }
    }

    normals
        .into_iter()
        .map(|normal| normal.normalize_or(Vec3::Y))
        .collect()
}

fn tangents_of(
    positions: &[Vec3],
    normals: &[Vec3],
    at: &[Vec2],
    indices: &[u32],
) -> Vec<[f32; 4]> {
    let mut along = vec![(Vec3::ZERO, Vec3::ZERO); positions.len()];

    for triangle in indices.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|index| index as usize);

        let (first, second) = (positions[b] - positions[a], positions[c] - positions[a]);
        let (over, under) = (at[b] - at[a], at[c] - at[a]);

        let area = over.perp_dot(under);

        if area.abs() < SMALLEST_AREA {
            continue;
        }

        let right = (first * under.y - second * over.y) / area;
        let down = (second * over.x - first * under.x) / area;

        for index in [a, b, c] {
            along[index].0 += right;
            along[index].1 += down;
        }
    }

    along
        .into_iter()
        .zip(normals)
        .map(|((right, down), normal)| {
            let tangent =
                (right - *normal * normal.dot(right)).normalize_or(normal.any_orthonormal_vector());
            let handed = if normal.cross(tangent).dot(down) < 0.0 {
                -1.0
            } else {
                1.0
            };

            [tangent.x, tangent.y, tangent.z, handed]
        })
        .collect()
}

fn holds_of(data: &Data<'_>, primitive: &Primitive, corners: usize) -> Result<Option<Vec<u8>>> {
    let mut pulls = vec![Vec::new(); corners];
    let mut is_held = false;

    for set in 0..MOST_SETS_OF_JOINTS {
        let named = |name: &str| primitive.attributes.get(&format!("{name}_{set}")).copied();
        let (Some(joints), Some(shares)) = (named("JOINTS"), named("WEIGHTS")) else {
            break;
        };
        let joints = data.floats::<4>(joints)?;
        let shares = data.floats::<4>(shares)?;

        if joints.len() != corners || shares.len() != corners {
            return Ok(None);
        }

        is_held = true;

        for (pulls, (joints, shares)) in pulls.iter_mut().zip(joints.into_iter().zip(shares)) {
            pulls.extend(joints.map(|joint| joint as u16).into_iter().zip(shares));
        }
    }

    Ok(Some(if is_held {
        pulls
            .into_iter()
            .flat_map(|pulls| Hold::strongest(pulls).packed())
            .collect()
    } else {
        Vec::new()
    }))
}

pub fn mesh_of(data: &Data<'_>, mesh: usize, primitive: &Primitive, material: u32) -> Result<Mesh> {
    if COMPRESSING
        .iter()
        .any(|name| primitive.extensions.contains_key(*name))
    {
        return Err(Error::Unsupported(Unsupported::CompressedMeshes));
    }

    let uneven = || Error::UnevenMesh { mesh };
    let attribute = |name: &str| primitive.attributes.get(name).copied();

    let places = data.finite_floats::<3>(attribute("POSITION").ok_or_else(uneven)?)?;
    let count = u32::try_from(places.len()).map_err(|_| uneven())?;
    let indices = match primitive.indices {
        Some(indices) => data.indices(indices)?,
        None => (0..count).collect(),
    };

    if let Some(corner) = indices.iter().copied().find(|index| *index >= count) {
        return Err(Error::IndexPastTheEnd {
            corner,
            corners: count,
        });
    }

    let mut indices = in_triangles(primitive.mode, indices)?;

    indices.truncate(indices.len() / 3 * 3);

    let positions: Vec<Vec3> = places.iter().copied().map(Vec3::from).collect();
    let normals: Vec<Vec3> = match attribute("NORMAL") {
        Some(normals) => data
            .floats::<3>(normals)?
            .into_iter()
            .map(|normal| Vec3::from(normal).normalize_or(Vec3::Y))
            .collect(),
        None => normals_of(&positions, &indices),
    };
    let at: Vec<Vec2> = match attribute("TEXCOORD_0") {
        Some(at) => data
            .floats::<2>(at)?
            .into_iter()
            .map(|at| Vec2::from(at.map(finite_or_nothing)))
            .collect(),
        None => vec![Vec2::ZERO; positions.len()],
    };

    if normals.len() != positions.len() || at.len() != positions.len() || indices.is_empty() {
        return Err(uneven());
    }

    let tangents = match attribute("TANGENT") {
        Some(tangents) => data.floats::<4>(tangents)?,
        None => tangents_of(&positions, &normals, &at, &indices),
    };

    if tangents.len() != positions.len() {
        return Err(uneven());
    }

    let holds = holds_of(data, primitive, positions.len())?.ok_or_else(uneven)?;
    let grid = Grid::around(places.iter().copied()).ok_or_else(uneven)?;
    let corners = places
        .into_iter()
        .zip(normals)
        .zip(tangents.into_iter().zip(at))
        .flat_map(|((position, normal), (tangent, at))| {
            grid.packed(&Corner {
                position,
                normal: normal.into(),
                tangent,
                at: at.into(),
            })
        })
        .collect();

    Ok(Mesh {
        grid,
        corners,
        indices,
        material,
        holds,
    })
}
