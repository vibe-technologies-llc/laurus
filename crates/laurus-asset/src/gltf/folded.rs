use std::collections::BTreeMap;

use draco_core::{DataType, DecodeLimits, DecoderBuffer, DracoError, Mesh, MeshDecoder};

use crate::{
    error::{Error, Part, Result},
    gltf::{
        data::{
            BYTE, FLOAT, MOST_BYTES_OUT_OF_NOTHING, SHORT, UNSIGNED_BYTE, UNSIGNED_INT,
            UNSIGNED_SHORT,
        },
        document::{Document, Folding, Primitive},
    },
};

const MOST_BYTES_OF_A_CORNER: usize = 160;
const BYTES_OF_A_TRIANGLE: usize = 12;
const MOST_OUT_OF_A_BYTE: usize = 1024;

pub struct Column {
    pub kind: u32,
    pub components: usize,
    pub bytes: Vec<u8>,
}

pub struct Unfolded {
    pub triangles: Vec<u32>,
    pub columns: Vec<(usize, Column)>,
}

#[derive(Debug, Default)]
pub struct Promised {
    corners: usize,
    triangles: usize,
    columns: BTreeMap<usize, u32>,
}

impl Promised {
    fn bytes(&self) -> usize {
        let corners = self.corners.saturating_mul(MOST_BYTES_OF_A_CORNER);
        let triangles = self.triangles.saturating_mul(BYTES_OF_A_TRIANGLE);

        corners.saturating_add(triangles)
    }

    fn is_told_of(
        &mut self,
        document: &Document,
        primitive: &Primitive,
        folding: &Folding,
    ) -> Result<()> {
        let count = |index: usize| {
            document
                .accessors
                .get(index)
                .map(|accessor| accessor.count)
                .ok_or(Error::Missing {
                    part: Part::Accessor,
                    index,
                })
        };
        let indices = primitive.indices.ok_or(Error::DamagedView {
            index: folding.buffer_view,
        })?;

        self.triangles = self.triangles.max(count(indices)?);

        for (name, column) in &folding.attributes {
            let Some(accessor) = primitive.attributes.get(name).copied() else {
                continue;
            };

            self.corners = self.corners.max(count(accessor)?);

            if self
                .columns
                .insert(accessor, *column)
                .is_some_and(|before| before != *column)
            {
                return Err(Error::UnfoldedTwice { accessor });
            }
        }

        Ok(())
    }
}

pub fn promised_by(document: &Document, bytes_held: usize) -> Result<BTreeMap<usize, Promised>> {
    let mut all = BTreeMap::<usize, Promised>::new();
    let mut unfolded_from = BTreeMap::new();
    let mut left = bytes_held
        .saturating_mul(MOST_OUT_OF_A_BYTE)
        .max(MOST_BYTES_OUT_OF_NOTHING);

    for primitive in document.meshes.iter().flat_map(|mesh| &mesh.primitives) {
        if let Some(folding) = &primitive.extensions.folding {
            all.entry(folding.buffer_view)
                .or_default()
                .is_told_of(document, primitive, folding)?;
        }
    }

    for (view, promised) in &all {
        left = left
            .checked_sub(promised.bytes())
            .ok_or(Error::DamagedView { index: *view })?;

        for accessor in promised.columns.keys() {
            if unfolded_from.insert(*accessor, *view).is_some() {
                return Err(Error::UnfoldedTwice {
                    accessor: *accessor,
                });
            }
        }
    }

    Ok(all)
}

const fn kind_of(data: DataType) -> Option<u32> {
    match data {
        DataType::Int8 => Some(BYTE),
        DataType::Uint8 => Some(UNSIGNED_BYTE),
        DataType::Int16 => Some(SHORT),
        DataType::Uint16 => Some(UNSIGNED_SHORT),
        DataType::Uint32 => Some(UNSIGNED_INT),
        DataType::Float32 => Some(FLOAT),
        _ => None,
    }
}

fn mesh_in(bytes: &[u8], promised: &Promised) -> std::result::Result<Mesh, DracoError> {
    let most = DecodeLimits::default()
        .with_max_points(promised.corners as u64)
        .with_max_faces(promised.triangles as u64)
        .with_max_decoded_bytes((promised.corners.saturating_mul(MOST_BYTES_OF_A_CORNER)) as u64);
    let mut mesh = Mesh::new();

    MeshDecoder::new().decode(&mut DecoderBuffer::new(bytes).with_limits(most), &mut mesh)?;

    Ok(mesh)
}

pub fn unfolded(view: usize, bytes: &[u8], promised: &Promised) -> Result<Unfolded> {
    let damaged = |source| Error::DamagedMesh { view, source };
    let mesh = mesh_in(bytes, promised).map_err(damaged)?;

    let columns = promised
        .columns
        .iter()
        .map(|(accessor, column)| {
            let held = mesh
                .attribute_by_unique_id(*column)
                .ok_or(Error::DamagedView { index: view })?;
            let kind = kind_of(held.data_type()).ok_or(Error::DamagedView { index: view })?;
            let bytes = held.read_packed_bytes(mesh.num_points()).map_err(damaged)?;

            Ok((
                *accessor,
                Column {
                    kind,
                    components: usize::from(held.num_components()),
                    bytes,
                },
            ))
        })
        .collect::<Result<_>>()?;

    Ok(Unfolded {
        triangles: mesh
            .faces()
            .iter()
            .flatten()
            .map(|corner| corner.0)
            .collect(),
        columns,
    })
}
