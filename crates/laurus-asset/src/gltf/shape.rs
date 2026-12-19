use glam::Vec3;
use laurus_core::{BYTES_OF_A_HOLD, Grid, Hold};

use crate::{
    error::{Error, Result, Unsupported},
    gltf::{data::Data, document::Primitive},
    tidied::Rough,
};

const TRIANGLES: u32 = 4;
const STRIP: u32 = 5;
const FAN: u32 = 6;
const COMPRESSING: [&str; 2] = ["KHR_draco_mesh_compression", "KHR_meshopt_compression"];
const MOST_SETS_OF_JOINTS: usize = 4;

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

fn holds_of(
    data: &Data<'_>,
    primitive: &Primitive,
    corners: usize,
) -> Result<Option<Vec<[u8; BYTES_OF_A_HOLD]>>> {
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
            .map(|pulls| Hold::strongest(pulls).packed())
            .collect()
    } else {
        Vec::new()
    }))
}

pub fn rough_of(data: &Data<'_>, mesh: usize, primitive: &Primitive) -> Result<Rough> {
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

    Grid::around(places.iter().copied()).ok_or_else(uneven)?;

    let normals = attribute("NORMAL")
        .map(|normals| data.floats::<3>(normals))
        .transpose()?
        .map(|normals| {
            normals
                .into_iter()
                .map(|normal| Vec3::from(normal).normalize_or(Vec3::Y))
                .collect::<Vec<_>>()
        });
    let tangents = attribute("TANGENT")
        .map(|tangents| data.floats::<4>(tangents))
        .transpose()?;
    let at = attribute("TEXCOORD_0")
        .map(|at| data.floats::<2>(at))
        .transpose()?
        .map_or_else(
            || vec![[0.0; 2]; places.len()],
            |at| at.into_iter().map(|at| at.map(finite_or_nothing)).collect(),
        );

    let is_even = [
        normals.as_ref().map_or(places.len(), Vec::len),
        tangents.as_ref().map_or(places.len(), Vec::len),
        at.len(),
    ]
    .into_iter()
    .all(|corners| corners == places.len());

    if !is_even || indices.is_empty() || u32::try_from(indices.len()).is_err() {
        return Err(uneven());
    }

    Ok(Rough {
        holds: holds_of(data, primitive, places.len())?.ok_or_else(uneven)?,
        places,
        normals,
        tangents,
        at,
        indices,
    })
}
