use std::collections::BTreeMap;

use glam::Vec3;
use laurus_core::{
    BYTES_OF_A_HOLD, Beside, Besides, Grid, Hold, WHITE, packed_spot, packed_tint, span,
};
use rayon::prelude::*;

use crate::{
    error::{Error, Result, Unsupported},
    gltf::{
        data::Data,
        document::{AlphaMode, Primitive},
        laying::{Laying, Layings},
    },
    tidied::{
        Rough, Spots,
        moves::{Moved, Moves},
    },
};

const TINTS: &str = "COLOR_0";
const TRIANGLES: u32 = 4;
const STRIP: u32 = 5;
const FAN: u32 = 6;
const MOST_SETS_OF_JOINTS: usize = 4;

pub struct Dressing<'a> {
    pub alpha_mode: AlphaMode,
    pub layings: &'a Layings,
}

impl Primitive {
    fn attribute(&self, name: &str) -> Option<usize> {
        self.attributes.get(name).copied()
    }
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

pub fn least_alpha_of(data: &Data<'_>, primitive: &Primitive) -> Result<f32> {
    let Some(tints) = primitive.attribute(TINTS) else {
        return Ok(1.0);
    };

    Ok(data
        .tints(tints)?
        .into_iter()
        .fold(1.0, |least, [_, _, _, alpha]| least.min(alpha)))
}

fn tints_of(
    data: &Data<'_>,
    primitive: &Primitive,
    alpha_mode: AlphaMode,
) -> Result<Option<Vec<[f32; 4]>>> {
    let Some(tints) = primitive.attribute(TINTS) else {
        return Ok(None);
    };
    let mut tints = data.tints(tints)?;

    if alpha_mode == AlphaMode::Opaque {
        for tint in &mut tints {
            tint[3] = 1.0;
        }
    }

    Ok(tints.iter().any(|tint| *tint != WHITE).then_some(tints))
}

fn spots_of(
    data: &Data<'_>,
    primitive: &Primitive,
    laying: &Laying,
    corners: usize,
) -> Result<Vec<[f32; 2]>> {
    let spots = primitive
        .attribute(&format!("TEXCOORD_{}", laying.set))
        .map(|spots| data.floats::<2>(spots))
        .transpose()?
        .unwrap_or_else(|| vec![[0.0; 2]; corners]);

    Ok(laying.lays(&spots))
}

fn besides_of(
    tints: Option<&[[f32; 4]]>,
    others: &[Vec<[f32; 2]>],
    corners: usize,
) -> Besides<Vec<u8>> {
    let what = Beside {
        is_tinted: tints.is_some(),
        sets: others.len() as u8,
    };
    let mut bytes = Vec::with_capacity(corners * what.bytes_a_corner());

    if what.is_anything() {
        for corner in 0..corners {
            bytes.extend(
                tints
                    .into_iter()
                    .flat_map(|tints| packed_tint(tints[corner])),
            );
            bytes.extend(others.iter().flat_map(|spots| packed_spot(spots[corner])));
        }
    }

    Besides { what, bytes }
}

fn moves_of(
    data: &Data<'_>,
    target: &BTreeMap<String, usize>,
    corners: usize,
) -> Result<Option<Moves>> {
    let column = |name: &str| {
        target
            .get(name)
            .map(|deltas| data.finite_floats::<3>(*deltas))
            .transpose()
    };
    let columns = [column("POSITION")?, column("NORMAL")?, column("TANGENT")?];

    if columns
        .iter()
        .flatten()
        .any(|deltas| deltas.len() != corners)
    {
        return Ok(None);
    }

    let [places, normals, tangents] = columns;
    let of = |deltas: &Option<Vec<[f32; 3]>>, corner: usize| {
        deltas
            .as_ref()
            .map_or(Vec3::ZERO, |deltas| Vec3::from(deltas[corner]))
    };

    Ok(Some(Moves::of((0..corners).map(|corner| Moved {
        place: of(&places, corner),
        normal: of(&normals, corner),
        tangent: of(&tangents, corner),
    }))))
}

pub fn rough_of(
    data: &Data<'_>,
    mesh: usize,
    primitive: &Primitive,
    Dressing {
        alpha_mode,
        layings,
    }: &Dressing<'_>,
) -> Result<Rough> {
    let uneven = || Error::UnevenMesh { mesh };

    let places = data.finite_floats::<3>(primitive.attribute("POSITION").ok_or_else(uneven)?)?;
    let count = u32::try_from(places.len()).map_err(|_| uneven())?;
    let (mode, indices) = match (&primitive.extensions.folding, primitive.indices) {
        (Some(folding), _) => (TRIANGLES, data.triangles_in(folding.buffer_view)?),
        (None, Some(indices)) => (primitive.mode, data.indices(indices)?),
        (None, None) => (primitive.mode, (0..count).collect()),
    };

    if let Some(corner) = indices.iter().copied().find(|index| *index >= count) {
        return Err(Error::IndexPastTheEnd {
            corner,
            corners: count,
        });
    }

    let mut indices = in_triangles(mode, indices)?;

    indices.truncate(indices.len() / 3 * 3);

    Grid::around(places.iter().copied()).ok_or_else(uneven)?;

    let normals = primitive
        .attribute("NORMAL")
        .map(|normals| data.floats::<3>(normals))
        .transpose()?
        .map(|normals| {
            normals
                .into_iter()
                .map(|normal| Vec3::from(normal).normalize_or(Vec3::Y))
                .collect::<Vec<_>>()
        });
    let tangents = primitive
        .attribute("TANGENT")
        .map(|tangents| data.floats::<4>(tangents))
        .transpose()?;
    let at = spots_of(data, primitive, &layings.own, places.len())?;
    let tints = tints_of(data, primitive, *alpha_mode)?;

    let mut others = layings
        .others
        .iter()
        .map(|laying| spots_of(data, primitive, laying, places.len()))
        .collect::<Result<Vec<_>>>()?;

    if others.iter().all(|spots| *spots == at) {
        others.clear();
    }

    let is_even = [
        normals.as_ref().map_or(places.len(), Vec::len),
        tangents.as_ref().map_or(places.len(), Vec::len),
        tints.as_ref().map_or(places.len(), Vec::len),
        at.len(),
    ]
    .into_iter()
    .chain(others.iter().map(Vec::len))
    .all(|corners| corners == places.len());

    if !is_even || indices.is_empty() || u32::try_from(indices.len()).is_err() {
        return Err(uneven());
    }

    Ok(Rough {
        holds: holds_of(data, primitive, places.len())?.ok_or_else(uneven)?,
        besides: besides_of(tints.as_deref(), &others, places.len()),
        morphs: primitive
            .targets
            .par_iter()
            .map_init(
                || span("read shapes"),
                |_, target| moves_of(data, target, places.len())?.ok_or_else(uneven),
            )
            .collect::<Result<_>>()?,
        places,
        normals,
        tangents,
        at,
        indices,
        spots: Spots::InFineSteps,
    })
}
