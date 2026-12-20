use draco_core::{
    DataType, EncoderBuffer, EncoderOptions, FaceIndex, GeometryAttributeType, Mesh, MeshEncoder,
    PointAttribute,
};
use laurus_fuzz::{Fuzzer, Scratch, Verdict};
use serde_json::{Value, json};

use super::{glb_of, imports};
use crate::gltf::{
    document::Document,
    folded::{promised_by, unfolded},
    squeezed::{
        Filter, Mode, Squeezed,
        tests::{PAIRS, SECOND_VERSION, SEQUENCE, TRIANGLES, squeezed_plainly},
    },
};

const CORNERS: [[f32; 5]; 4] = [
    [0.0, 0.0, 0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0, 1.0, 0.0],
    [0.0, 1.0, 0.0, 0.0, 1.0],
    [1.0, 1.0, 0.0, 1.0, 1.0],
];
const FACES: [[u32; 3]; 2] = [[0, 1, 2], [2, 1, 3]];
const SMALLEST: i32 = 0;
const IN_A_ROW: i32 = 10;
const CORNERS_PROMISED: usize = 1 << 16;
const INDICES_PROMISED: usize = 1 << 16;
const MEMORY_FOR_A_VIEW: u64 = 192 << 20;
const BYTES_THAT_SAY_WHAT_IS_SQUEEZED: usize = 4;
const STRIDES: [usize; 8] = [4, 8, 12, 16, 2, 20, 64, 256];
const MODES: [Mode; 3] = [Mode::Attributes, Mode::Triangles, Mode::Indices];
const FILTERS: [Filter; 5] = [
    Filter::None,
    Filter::Octahedral,
    Filter::Quaternion,
    Filter::Exponential,
    Filter::Color,
];

fn bytes_of(columns: std::ops::Range<usize>) -> Vec<u8> {
    CORNERS
        .iter()
        .flat_map(|corner| &corner[columns.clone()])
        .flat_map(|part| part.to_le_bytes())
        .collect()
}

fn folded(speed: i32) -> Vec<u8> {
    let mut mesh = Mesh::new();
    let mut options = EncoderOptions::new();
    let mut encoder = MeshEncoder::new();
    let mut written = EncoderBuffer::new();

    for (what, columns) in [
        (GeometryAttributeType::Position, 0..3),
        (GeometryAttributeType::TexCoord, 3..5),
    ] {
        let mut attribute = PointAttribute::new();

        attribute.init(
            what,
            columns.len() as u8,
            DataType::Float32,
            false,
            CORNERS.len(),
        );
        attribute.buffer_mut().write(0, &bytes_of(columns));
        mesh.add_attribute(attribute);
    }

    mesh.set_num_faces(FACES.len());

    for (index, face) in FACES.into_iter().enumerate() {
        mesh.set_face(FaceIndex(index as u32), face.map(Into::into));
    }

    options.set_global_int("encoding_speed", speed);
    options.set_global_int("decoding_speed", speed);
    options.set_attribute_int(0, "quantization_bits", 14);
    encoder.set_mesh(mesh);
    encoder
        .encode(&options, &mut written)
        .expect("a folded mesh");

    written.data().to_vec()
}

fn squeezed_triangles() -> Vec<u8> {
    let next_three = 0xf0;
    let over_the_latest_edge_to_the_next = 0x10;

    [
        &[TRIANGLES, next_three, over_the_latest_edge_to_the_next][..],
        &PAIRS,
    ]
    .concat()
}

fn squeezed_sequence() -> Vec<u8> {
    vec![
        SEQUENCE,
        5 << 2,
        30 << 2 | 1,
        1 << 2,
        1 << 2 | 1,
        0,
        0,
        0,
        0,
    ]
}

fn of_the_second_version() -> Vec<u8> {
    let first_column_as_it_is_and_the_rest_unchanged = 0b10_10_10_11;
    let nothing_before = [0; 23];
    let of_pairs = 1;

    [
        &[
            SECOND_VERSION,
            first_column_as_it_is_and_the_rest_unchanged,
            2,
            2,
        ][..],
        &nothing_before,
        &[of_pairs],
    ]
    .concat()
}

struct View {
    bytes: Vec<u8>,
    says: Value,
}

struct Written {
    node: Value,
    views: Vec<View>,
    accessors: Vec<Value>,
    primitive: Value,
}

impl Written {
    fn told(self, link: Option<&str>) -> (String, Vec<u8>) {
        let mut binary = Vec::new();

        let views: Vec<Value> = self
            .views
            .into_iter()
            .map(|View { bytes, mut says }| {
                let squeezing = says.pointer_mut("/extensions/EXT_meshopt_compression");

                let into = match squeezing {
                    Some(squeezing) => squeezing,
                    None => &mut says,
                };

                into["buffer"] = json!(0);
                into["byteOffset"] = json!(binary.len());
                into["byteLength"] = json!(bytes.len());

                binary.extend(bytes);
                binary.resize(binary.len().next_multiple_of(4), 0);

                says
            })
            .collect();

        let mut buffer = json!({ "byteLength": binary.len() });

        if let Some(link) = link {
            buffer["uri"] = json!(link);
        }

        let document = json!({
            "asset": { "version": "2.0" },
            "nodes": [self.node],
            "meshes": [{ "primitives": [self.primitive] }],
            "accessors": self.accessors,
            "bufferViews": views,
            "buffers": [buffer],
        });

        (document.to_string(), binary)
    }

    fn in_a_container(self) -> Vec<u8> {
        let (document, binary) = self.told(None);

        glb_of(&document, &binary)
    }
}

fn floats(view: Option<usize>, shape: &str) -> Value {
    let mut accessor = json!({ "componentType": 5126, "count": CORNERS.len(), "type": shape });

    if let Some(view) = view {
        accessor["bufferView"] = json!(view);
    }

    accessor
}

fn with_a_folded_mesh(speed: i32) -> Written {
    Written {
        node: json!({ "mesh": 0 }),
        views: vec![View {
            bytes: folded(speed),
            says: json!({}),
        }],
        accessors: vec![
            floats(None, "VEC3"),
            floats(None, "VEC2"),
            json!({ "componentType": 5123, "count": 6, "type": "SCALAR" }),
        ],
        primitive: json!({
            "attributes": { "POSITION": 0, "TEXCOORD_0": 1 },
            "indices": 2,
            "extensions": { "KHR_draco_mesh_compression": {
                "bufferView": 0,
                "attributes": { "POSITION": 0, "TEXCOORD_0": 1 },
            } },
        }),
    }
}

fn with_squeezed_views() -> Written {
    let view = |bytes, stride: usize, count: usize, mode: &str| View {
        bytes,
        says: json!({
            "buffer": 0,
            "byteLength": stride * count,
            "extensions": { "EXT_meshopt_compression": {
                "byteStride": stride,
                "count": count,
                "mode": mode,
            } },
        }),
    };

    Written {
        node: json!({ "mesh": 0 }),
        views: vec![
            view(squeezed_plainly(&bytes_of(0..3), 12), 12, 4, "ATTRIBUTES"),
            view(squeezed_plainly(&bytes_of(3..5), 8), 8, 4, "ATTRIBUTES"),
            view(squeezed_triangles(), 2, 6, "TRIANGLES"),
        ],
        accessors: vec![
            floats(Some(0), "VEC3"),
            floats(Some(1), "VEC2"),
            json!({ "bufferView": 2, "componentType": 5123, "count": 6, "type": "SCALAR" }),
        ],
        primitive: json!({ "attributes": { "POSITION": 0, "TEXCOORD_0": 1 }, "indices": 2 }),
    }
}

fn with_mended_accessors() -> Written {
    let plain = |bytes| View {
        bytes,
        says: json!({}),
    };
    let sparse = |count: usize, at: usize| {
        json!({
            "count": count,
            "indices": { "bufferView": 1, "byteOffset": at, "componentType": 5121 },
            "values": { "bufferView": 0, "byteOffset": at * 12 },
        })
    };

    let mut from_nothing = floats(None, "VEC3");
    let mut moved = floats(Some(0), "VEC3");

    from_nothing["sparse"] = sparse(3, 1);
    moved["sparse"] = sparse(1, 2);

    Written {
        node: json!({ "mesh": 0 }),
        views: vec![
            plain(bytes_of(0..3)),
            plain(vec![0, 1, 2, 3]),
            plain([[255_u8; 4], [0, 9, 99, 255], [128; 4], [1; 4]].concat()),
        ],
        accessors: vec![
            from_nothing,
            moved,
            json!({
                "bufferView": 2,
                "componentType": 5121,
                "normalized": true,
                "count": 4,
                "type": "VEC4",
            }),
        ],
        primitive: json!({
            "attributes": { "POSITION": 0, "NORMAL": 1, "COLOR_0": 2 },
            "mode": 5,
        }),
    }
}

fn with_instances() -> Written {
    let mut written = with_mended_accessors();

    written.accessors.push(json!({
        "bufferView": 2,
        "componentType": 5121,
        "normalized": true,
        "count": 4,
        "type": "VEC3",
        "byteOffset": 0,
    }));
    written.views[2].says = json!({ "byteStride": 4 });
    written.node = json!({ "mesh": 0, "extensions": { "EXT_mesh_gpu_instancing": {
        "attributes": { "TRANSLATION": 1, "ROTATION": 2, "SCALE": 3 }
    } } });

    written
}

#[test]
fn a_glb_of_views_made_small_is_a_model_or_refused() {
    let scratch = Scratch::made();
    let path = scratch.path("scene.glb");
    let shelved = scratch.path("library");

    Fuzzer::of_bytes(
        [
            with_a_folded_mesh(SMALLEST),
            with_a_folded_mesh(IN_A_ROW),
            with_squeezed_views(),
            with_mended_accessors(),
            with_instances(),
        ]
        .map(Written::in_a_container),
    )
    .each(|bytes| {
        std::fs::write(&path, bytes).expect("a scratch file");

        imports(&path, &shelved)
    });
}

#[test]
fn a_gltf_document_that_says_anything_of_views_made_small_is_a_model_or_refused() {
    let scratch = Scratch::made();
    let path = scratch.path("scene.gltf");
    let shelved = scratch.path("library");

    let told = [
        ("folded.bin", with_a_folded_mesh(SMALLEST)),
        ("squeezed.bin", with_squeezed_views()),
        ("mended.bin", with_mended_accessors()),
        ("instances.bin", with_instances()),
    ]
    .map(|(link, written)| {
        let (document, binary) = written.told(Some(link));

        scratch.write(link, &binary);

        document
    });
    let words = [
        "\"byteStride\"",
        "\"sparse\"",
        "\"filter\": \"EXPONENTIAL\"",
        "\"filter\": \"OCTAHEDRAL\"",
        "\"mode\": \"INDICES\"",
        "\"KHR_meshopt_compression\"",
        "\"fallback\": true",
        "\"MAT4\"",
        "\"JOINTS_0\"",
        "\"TEXCOORD_5\"",
        "\"ROTATION\"",
        "\"SCALE\"",
        "5125",
        "20000000",
        "null",
        "[]",
    ];

    Fuzzer::of_text(told, words).texts(|text| {
        std::fs::write(&path, text).expect("a scratch file");

        imports(&path, &shelved)
    });
}

#[test]
fn a_folded_mesh_of_any_bytes_holds_no_more_than_was_promised_or_is_refused() {
    let document: Document = serde_json::from_value(json!({
        "asset": { "version": "2.0" },
        "meshes": [{ "primitives": [{
            "attributes": { "POSITION": 0, "TEXCOORD_0": 1 },
            "indices": 2,
            "extensions": { "KHR_draco_mesh_compression": {
                "bufferView": 0,
                "attributes": { "POSITION": 0, "TEXCOORD_0": 1 },
            } },
        }] }],
        "accessors": [
            { "componentType": 5126, "count": CORNERS_PROMISED, "type": "VEC3" },
            { "componentType": 5126, "count": CORNERS_PROMISED, "type": "VEC2" },
            { "componentType": 5125, "count": INDICES_PROMISED, "type": "SCALAR" },
        ],
    }))
    .expect("a document");
    let promised = promised_by(&document, 1 << 20).expect("what it promises");

    Fuzzer::of_bytes([folded(SMALLEST), folded(5), folded(IN_A_ROW)])
        .within(MEMORY_FOR_A_VIEW)
        .each(|bytes| {
            let read = unfolded(0, bytes, &promised[&0]);

            if let Ok(unfolded) = &read {
                assert!(unfolded.triangles.len() <= INDICES_PROMISED * 3);

                for (_, column) in &unfolded.columns {
                    assert!(column.components > 0);
                    assert!(column.bytes.len() <= CORNERS_PROMISED * column.components * 4);
                }
            }

            Verdict::of(&read.map(|_| ()))
        });
}

#[test]
fn what_is_squeezed_into_any_bytes_comes_out_as_long_as_it_says_or_is_refused() {
    let seed = |mode: usize, filter: usize, stride: usize, count: u8, bytes: &[u8]| {
        let says = [mode as u8, filter as u8, stride as u8, count];

        [&says[..], bytes].concat()
    };
    let whole: Vec<u8> = (0..20 * 8).map(|byte| (byte * byte / 7) as u8).collect();

    let filtered =
        (0..FILTERS.len()).map(|filter| seed(0, filter, 1, 20, &squeezed_plainly(&whole, 8)));
    let seeds = [
        seed(0, 0, 0, 2, &of_the_second_version()),
        seed(1, 0, 4, 6, &squeezed_triangles()),
        seed(2, 0, 0, 4, &squeezed_sequence()),
    ];

    Fuzzer::of_bytes(filtered.chain(seeds))
        .within(MEMORY_FOR_A_VIEW)
        .each(|bytes| {
            let Some(([mode, filter, stride, count], bytes)) =
                bytes.split_first_chunk::<BYTES_THAT_SAY_WHAT_IS_SQUEEZED>()
            else {
                return Verdict::REFUSED;
            };

            let squeezed = Squeezed {
                bytes,
                stride: STRIDES[usize::from(*stride) % STRIDES.len()],
                count: usize::from(*count),
                mode: MODES[usize::from(*mode) % MODES.len()],
                filter: FILTERS[usize::from(*filter) % FILTERS.len()],
            };

            match squeezed.unpacked() {
                Some(whole) => {
                    assert_eq!(whole.len(), squeezed.count * squeezed.stride);

                    Verdict::Taken
                }

                None => Verdict::Refused(u64::from(*mode) % 3),
            }
        });
}
