use draco_core::{
    DataType, EncoderBuffer, EncoderOptions, FaceIndex, GeometryAttributeType, Mesh, MeshEncoder,
    PointAttribute,
};
use laurus_asset::{Cooked, Error, Model, imported};
use serde_json::{Value, json};

use crate::importing::Bench;

const UNSIGNED_BYTE: u32 = 5121;
const UNSIGNED_SHORT: u32 = 5123;
const FLOAT: u32 = 5126;
const TRIANGLES: u32 = 4;
const STRIP: u32 = 5;

const CORNERS_A_SIDE: u16 = 9;
const CORNERS: usize = (CORNERS_A_SIDE as usize).pow(2);
const FACES: usize = (CORNERS_A_SIDE as usize - 1).pow(2) * 2;
const BITS_KEPT: i32 = 14;
const NEAR: f32 = 1e-3;

const PLACE: u32 = 0;
const SPOT: u32 = 1;
const TINT: u32 = 2;

const SMALLEST: i32 = 0;
const ORDINARY: i32 = 5;
const IN_A_ROW: i32 = 10;

struct Corner {
    place: [f32; 3],
    spot: [f32; 2],
    tint: [u8; 4],
}

struct Told {
    mode: u32,
    corners: usize,
    indices: usize,
    views: Vec<Vec<u8>>,
    primitives: Vec<(usize, [usize; 4])>,
}

fn corners() -> Vec<Corner> {
    let share = |at: u16| f32::from(at) / f32::from(CORNERS_A_SIDE - 1);

    (0..CORNERS_A_SIDE)
        .flat_map(|down| (0..CORNERS_A_SIDE).map(move |along| (along, down)))
        .map(|(along, down)| Corner {
            place: [share(along), (share(along) * 3.0).sin() * 0.25, share(down)],
            spot: [share(down), share(along) * 0.5],
            tint: [(along * 25) as u8, (down * 25) as u8, 51, 255],
        })
        .collect()
}

fn attribute(
    what: GeometryAttributeType,
    (data, components): (DataType, u8),
    bytes: &[u8],
) -> PointAttribute {
    let mut attribute = PointAttribute::new();

    attribute.init(
        what,
        components,
        data,
        data == DataType::Uint8,
        bytes.len() / usize::from(components) / data.byte_length(),
    );
    attribute.buffer_mut().write(0, bytes);

    attribute
}

fn folded(speed: i32) -> Vec<u8> {
    let corners = corners();
    let floats = |parts: Vec<f32>| {
        parts
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect::<Vec<_>>()
    };

    let places = floats(corners.iter().flat_map(|corner| corner.place).collect());
    let spots = floats(corners.iter().flat_map(|corner| corner.spot).collect());
    let tints: Vec<u8> = corners.iter().flat_map(|corner| corner.tint).collect();
    let side = u32::from(CORNERS_A_SIDE);

    let mut mesh = Mesh::new();
    let mut options = EncoderOptions::new();
    let mut encoder = MeshEncoder::new();
    let mut written = EncoderBuffer::new();

    for attribute in [
        attribute(
            GeometryAttributeType::Position,
            (DataType::Float32, 3),
            &places,
        ),
        attribute(
            GeometryAttributeType::TexCoord,
            (DataType::Float32, 2),
            &spots,
        ),
        attribute(GeometryAttributeType::Color, (DataType::Uint8, 4), &tints),
    ] {
        mesh.add_attribute(attribute);
    }

    mesh.set_num_faces(FACES);

    for (pair, first) in (0..side - 1)
        .flat_map(|down| (0..side - 1).map(move |along| down * side + along))
        .enumerate()
    {
        let [right, below, across] = [first + 1, first + side, first + side + 1];

        for (half, face) in [[first, below, right], [right, below, across]]
            .into_iter()
            .enumerate()
        {
            mesh.set_face(FaceIndex((pair * 2 + half) as u32), face.map(Into::into));
        }
    }

    options.set_global_int("encoding_speed", speed);
    options.set_global_int("decoding_speed", speed);
    options.set_attribute_int(0, "quantization_bits", BITS_KEPT);
    options.set_attribute_int(1, "quantization_bits", BITS_KEPT);
    encoder.set_mesh(mesh);
    encoder
        .encode(&options, &mut written)
        .expect("a folded mesh");

    written.data().to_vec()
}

impl Told {
    fn truly(view: Vec<u8>) -> Self {
        Self {
            mode: TRIANGLES,
            corners: CORNERS,
            indices: FACES * 3,
            views: vec![view],
            primitives: vec![(0, [0, 1, 2, 3])],
        }
    }

    fn primitive(&self, (view, [places, spots, tints, indices]): &(usize, [usize; 4])) -> Value {
        json!({
            "attributes": { "POSITION": places, "TEXCOORD_0": spots, "COLOR_0": tints },
            "indices": indices,
            "mode": self.mode,
            "extensions": { "KHR_draco_mesh_compression": {
                "bufferView": view,
                "attributes": { "POSITION": PLACE, "TEXCOORD_0": SPOT, "COLOR_0": TINT },
            } },
        })
    }

    fn imported(&self) -> Result<Model, Error> {
        let bench = Bench::set_up();
        let bytes = self.views.concat();
        let mut begins = 0;

        let views: Vec<Value> = self
            .views
            .iter()
            .map(|view| {
                let view = json!({
                    "buffer": 0, "byteOffset": begins, "byteLength": view.len(),
                });

                begins += view["byteLength"].as_u64().unwrap_or_default();

                view
            })
            .collect();
        let accessor = |component: u32, shape: &str, count: usize| {
            json!({
                "componentType": component,
                "normalized": component == UNSIGNED_BYTE,
                "count": count,
                "type": shape,
            })
        };

        bench.scratch.write("all.bin", &bytes);

        let document = bench.document(
            &json!({
                "asset": { "version": "2.0" },
                "extensionsUsed": ["KHR_draco_mesh_compression"],
                "extensionsRequired": ["KHR_draco_mesh_compression"],
                "nodes": [{ "mesh": 0 }],
                "meshes": [{
                    "primitives": self
                        .primitives
                        .iter()
                        .map(|primitive| self.primitive(primitive))
                        .collect::<Vec<_>>(),
                }],
                "accessors": [
                    accessor(FLOAT, "VEC3", self.corners),
                    accessor(FLOAT, "VEC2", self.corners),
                    accessor(UNSIGNED_BYTE, "VEC4", self.corners),
                    accessor(UNSIGNED_SHORT, "SCALAR", self.indices),
                ],
                "bufferViews": views,
                "buffers": [{ "uri": "all.bin", "byteLength": bytes.len() }],
            })
            .to_string(),
        );

        imported(&document, &bench.library).map(|Cooked { it, .. }| it)
    }
}

fn are_near(found: &[f32], wanted: &[f32]) -> bool {
    found
        .iter()
        .zip(wanted)
        .all(|(found, wanted)| (found - wanted).abs() < NEAR)
}

#[test]
fn a_folded_mesh_is_unfolded_into_what_was_folded_however_small_it_was_made() {
    for speed in [SMALLEST, ORDINARY, IN_A_ROW] {
        for mode in [TRIANGLES, STRIP] {
            let model = Told {
                mode,
                ..Told::truly(folded(speed))
            }
            .imported()
            .expect("a model");
            let mesh = &model.meshes[0];
            let found: Vec<_> = mesh
                .corners
                .as_chunks()
                .0
                .iter()
                .map(|corner| mesh.grid.unpacked(corner))
                .collect();

            assert_eq!(mesh.indices.len(), FACES * 3);

            for Corner { place, spot, tint } in corners() {
                let at = found
                    .iter()
                    .position(|corner| are_near(&corner.position, &place))
                    .expect("a corner there");
                let tint = tint.map(|part| f32::from(part) / 255.0);

                assert!(are_near(&found[at].at, &spot), "{:?}", found[at].at);
                assert!(are_near(&mesh.besides.tint(at), &tint));
            }

            for triangle in mesh.indices.as_chunks::<3>().0 {
                let [a, b, c] = triangle.map(|at| glam::Vec3::from(found[at as usize].position));

                assert!((b - a).cross(c - a).y > 0.0);
            }
        }
    }
}

#[test]
fn two_meshes_folded_as_one_are_both_unfolded() {
    let told = Told::truly(folded(ORDINARY));
    let model = Told {
        primitives: vec![told.primitives[0]; 2],
        ..told
    }
    .imported()
    .expect("a model");

    assert!(
        model
            .meshes
            .iter()
            .all(|mesh| mesh.indices.len() == FACES * 3)
    );
}

#[test]
fn a_folded_mesh_that_holds_more_than_it_says_or_is_damaged_is_refused() {
    let whole = folded(ORDINARY);
    let half = whole[..whole.len() / 2].to_vec();

    for told in [
        Told::truly(half),
        Told::truly(Vec::new()),
        Told {
            corners: CORNERS - 1,
            ..Told::truly(whole.clone())
        },
        Told {
            indices: FACES - 1,
            ..Told::truly(whole.clone())
        },
    ] {
        assert!(matches!(
            told.imported(),
            Err(Error::DamagedMesh { view: 0, .. })
        ));
    }

    let beyond_belief = Told {
        corners: usize::MAX / 2,
        ..Told::truly(whole)
    };

    assert!(matches!(
        beyond_belief.imported(),
        Err(Error::DamagedView { index: 0 })
    ));
}

#[test]
fn an_accessor_two_folded_meshes_would_fill_is_refused() {
    let told = Told {
        views: vec![folded(ORDINARY), folded(IN_A_ROW)],
        primitives: vec![(0, [0, 1, 2, 3]), (1, [0, 1, 2, 3])],
        ..Told::truly(Vec::new())
    };
    let one_for_two_columns = Told {
        primitives: vec![(0, [0, 0, 2, 3])],
        ..Told::truly(folded(ORDINARY))
    };

    for told in [told, one_for_two_columns] {
        assert!(matches!(
            told.imported(),
            Err(Error::UnfoldedTwice { accessor: 0 })
        ));
    }
}
