use std::path::PathBuf;

use laurus_asset::{
    Coat, Cooked, Cut, Error, Grain, Material, Mesh, Model, Reflects, Sheen, Surface, Textured,
    imported,
};
use laurus_core::{Beside, Sets};
use serde_json::{Value, json};

use crate::importing::{Bench, picture};

const UNSIGNED_BYTE: u32 = 5121;
const UNSIGNED_SHORT: u32 = 5123;
const FLOAT: u32 = 5126;
const BYTES_OF_A_PLACE: usize = 12;

const PLACES: [[f32; 3]; 4] = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]];
const FIRST: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]];
const SECOND: [[f32; 2]; 4] = [[0.25, 0.5], [0.75, 0.5], [0.25, 0.0], [0.75, 0.0]];

struct Written {
    bytes: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
    attributes: Value,
    material: Value,
    buffers: Vec<Value>,
}

fn bytes_of<const N: usize>(all: &[[f32; N]]) -> Vec<u8> {
    all.as_flattened()
        .iter()
        .flat_map(|part| part.to_le_bytes())
        .collect()
}

impl Written {
    fn square() -> Self {
        let mut written = Self {
            bytes: Vec::new(),
            views: Vec::new(),
            accessors: Vec::new(),
            attributes: json!({}),
            material: json!({}),
            buffers: Vec::new(),
        };

        written.with("POSITION", (FLOAT, "VEC3"), &bytes_of(&PLACES));
        written.with("TEXCOORD_0", (FLOAT, "VEC2"), &bytes_of(&FIRST));

        written
    }

    fn view(&mut self, bytes: &[u8]) -> usize {
        self.views.push(json!({
            "buffer": 0,
            "byteOffset": self.bytes.len(),
            "byteLength": bytes.len(),
        }));
        self.bytes.extend(bytes);

        self.views.len() - 1
    }

    fn with(&mut self, name: &str, (component, shape): (u32, &str), bytes: &[u8]) -> usize {
        let view = self.view(bytes);

        self.accessors.push(json!({
            "bufferView": view,
            "componentType": component,
            "normalized": component != FLOAT,
            "count": PLACES.len(),
            "type": shape,
        }));
        self.attributes[name] = json!(self.accessors.len() - 1);

        self.accessors.len() - 1
    }

    fn drawn(mut self, material: Value) -> Self {
        self.material = material;

        self
    }

    fn document(&self, bench: &Bench) -> PathBuf {
        let mut buffers = vec![json!({ "uri": "all.bin", "byteLength": self.bytes.len() })];

        buffers.extend(self.buffers.iter().cloned());
        bench.scratch.write("all.bin", &self.bytes);
        bench.scratch.write("other.png", &picture(|_| 9));

        bench.document(
            &json!({
                "asset": { "version": "2.0" },
                "nodes": [{ "mesh": 0 }],
                "meshes": [{ "primitives": [
                    { "attributes": self.attributes, "material": 0, "mode": 5 }
                ] }],
                "materials": [self.material],
                "textures": [{ "source": 0 }, { "source": 1 }],
                "images": [{ "uri": "a%20picture.png" }, { "uri": "other.png" }],
                "accessors": self.accessors,
                "bufferViews": self.views,
                "buffers": buffers,
            })
            .to_string(),
        )
    }

    fn imported(&self) -> Result<Model, Error> {
        let bench = Bench::set_up();

        imported(&self.document(&bench), &bench.library).map(|Cooked { it, .. }| it)
    }

    fn made(&self) -> (Mesh, Material) {
        let model = self.imported().expect("a model");

        (model.meshes[0].clone(), model.materials[0])
    }
}

fn corner_at(mesh: &Mesh, place: [f32; 3]) -> usize {
    mesh.corners
        .as_chunks()
        .0
        .iter()
        .position(|corner| {
            mesh.grid
                .unpacked(corner)
                .position
                .iter()
                .zip(place)
                .all(|(found, wanted)| (found - wanted).abs() < 1e-3)
        })
        .expect("a corner there")
}

fn are_near<const N: usize>(found: [f32; N], wanted: [f32; N]) -> bool {
    found
        .iter()
        .zip(wanted)
        .all(|(found, wanted)| (found - wanted).abs() < 1e-3)
}

fn has_spots(mesh: &Mesh, set: u8, wanted: impl Fn([f32; 2], [f32; 2]) -> [f32; 2]) {
    for ((place, first), second) in PLACES.into_iter().zip(FIRST).zip(SECOND) {
        let corner = corner_at(mesh, place);
        let found = if set == 0 {
            mesh.grid.unpacked(&mesh.corners.as_chunks().0[corner]).at
        } else {
            mesh.besides.spot(corner, set).expect("a set beside")
        };
        let wanted = wanted(first, second);

        assert!(are_near(found, wanted), "{found:?} for {wanted:?}");
    }
}

#[test]
fn the_colours_of_corners_are_read_however_they_are_written_and_stay_where_they_are() {
    let colours = [
        [1.0, 0.0, 0.2, 1.0],
        [0.0, 1.0, 0.4, 1.0],
        [0.2, 0.6, 1.0, 1.0],
        [1.0; 4],
    ];
    let in_bytes = colours.map(|colour| colour.map(|part: f32| (part * 255.0).round() as u8));
    let in_pairs = colours.map(|colour| {
        let [red, green, blue, alpha] =
            colour.map(|part: f32| ((part * 65535.0).round() as u16).to_le_bytes());

        [red, green, blue, alpha]
    });
    let without_alpha = colours.map(|[red, green, blue, _]| [red, green, blue]);

    for (as_written, bytes) in [
        ((UNSIGNED_BYTE, "VEC4"), in_bytes.concat()),
        ((UNSIGNED_SHORT, "VEC4"), in_pairs.concat().concat()),
        ((FLOAT, "VEC4"), bytes_of(&colours)),
        ((FLOAT, "VEC3"), bytes_of(&without_alpha)),
    ] {
        let mut written = Written::square();

        written.with("COLOR_0", as_written, &bytes);

        let (mesh, _) = written.made();

        assert_eq!(
            mesh.besides.what,
            Beside {
                is_tinted: true,
                sets: 0
            }
        );

        for (place, colour) in PLACES.into_iter().zip(colours) {
            let found = mesh.besides.tint(corner_at(&mesh, place));

            assert!(are_near(found, colour), "{found:?} for {colour:?}");
        }
    }
}

#[test]
fn colours_that_are_white_or_only_let_through_what_is_whole_are_kept_nowhere() {
    let tinted = |alpha: f32, mode: &str| {
        let mut written = Written::square().drawn(json!({ "alphaMode": mode }));

        written.with(
            "COLOR_0",
            (FLOAT, "VEC4"),
            &bytes_of(&[[1.0, 1.0, 1.0, alpha]; 4]),
        );

        let (mesh, material) = written.made();

        (mesh.besides.what.is_tinted, material.cut)
    };

    assert_eq!(tinted(1.0, "OPAQUE"), (false, Cut::Nothing));
    assert_eq!(tinted(0.5, "OPAQUE"), (false, Cut::Nothing));
    assert_eq!(tinted(1.0, "BLEND"), (false, Cut::Nothing));
    assert_eq!(tinted(0.5, "BLEND"), (true, Cut::ByChance));
    assert_eq!(tinted(0.25, "MASK"), (true, Cut::Below(0.5)));
}

#[test]
fn a_texture_moved_turned_and_scaled_is_read_by_coordinates_that_are() {
    let transform = json!({
        "offset": [0.5, 0.25],
        "rotation": std::f32::consts::FRAC_PI_2,
        "scale": [2.0, 3.0],
    });
    let moved = json!({ "index": 0, "extensions": { "KHR_texture_transform": transform } });
    let by_hand = |[right, down]: [f32; 2]| [0.5 + 3.0 * down, 0.25 - 2.0 * right];

    let everywhere = Written::square().drawn(json!({
        "pbrMetallicRoughness": {
            "baseColorTexture": moved.clone(),
            "metallicRoughnessTexture": moved.clone(),
        },
        "normalTexture": moved.clone(),
    }));
    let (mesh, material) = everywhere.made();

    assert_eq!(mesh.besides.what, Beside::NOTHING);
    assert_eq!(material.sets, Sets::THE_CORNERS_OWN);

    has_spots(&mesh, 0, |first, _| by_hand(first));

    let apart = Written::square().drawn(json!({
        "pbrMetallicRoughness": {
            "baseColorTexture": { "index": 0 },
            "metallicRoughnessTexture": moved.clone(),
        },
        "normalTexture": moved,
        "emissiveTexture": { "index": 0, "extensions": { "KHR_texture_transform": {
            "offset": [0.0, 0.5]
        } } },
    }));
    let (mesh, material) = apart.made();

    assert_eq!(mesh.besides.what.sets, 2);
    assert_eq!(material.sets, Sets::of_each([1, 2, 1, 0, 0]));

    has_spots(&mesh, 0, |first, _| first);
    has_spots(&mesh, 1, |first, _| by_hand(first));
    has_spots(&mesh, 2, |[right, down], _| [right, down + 0.5]);
}

#[test]
fn a_transform_turned_by_a_quarter_takes_the_quadrant_the_extension_says_it_does() {
    let lower_left_turned_clockwise = json!({
        "offset": [0, 1],
        "rotation": std::f32::consts::FRAC_PI_2,
        "scale": [0.5, 0.5],
    });
    let (mesh, _) = Written::square()
        .drawn(json!({
            "emissiveTexture": { "index": 0, "extensions": {
                "KHR_texture_transform": lower_left_turned_clockwise
            } },
        }))
        .made();

    has_spots(&mesh, 0, |[right, down], _| [0.5 * down, 1.0 - 0.5 * right]);

    for corner in mesh.corners.as_chunks().0 {
        let [right, down] = mesh.grid.unpacked(corner).at;

        assert!((0.0..=0.5).contains(&right) && (0.5..=1.0).contains(&down));
    }
}

#[test]
fn a_second_set_of_coordinates_is_kept_for_what_reads_it_and_folded_into_the_first_where_it_may_be()
{
    let with_a_second = |spots: &[[f32; 2]], material| {
        let mut written = Written::square().drawn(material);

        written.with("TEXCOORD_1", (FLOAT, "VEC2"), &bytes_of(spots));

        written.made()
    };
    let by = |colour: usize, relief: usize| {
        json!({
            "pbrMetallicRoughness": { "baseColorTexture": { "index": 0, "texCoord": colour } },
            "normalTexture": { "index": 1, "texCoord": relief },
        })
    };

    let (both, material) = with_a_second(&SECOND, by(0, 1));

    assert_eq!(both.besides.what.sets, 1);
    assert_eq!(material.sets.relief, 1);

    has_spots(&both, 0, |first, _| first);
    has_spots(&both, 1, |_, second| second);

    let (only_the_second, material) = with_a_second(&SECOND, by(1, 1));

    assert_eq!(only_the_second.besides.what, Beside::NOTHING);
    assert_eq!(material.sets, Sets::THE_CORNERS_OWN);

    has_spots(&only_the_second, 0, |_, second| second);

    let (the_same_twice, _) = with_a_second(&FIRST, by(0, 1));

    assert_eq!(the_same_twice.besides.what, Beside::NOTHING);
}

#[test]
fn a_transform_may_name_the_set_it_moves_and_shade_no_one_reads_asks_for_nothing() {
    let mut written = Written::square().drawn(json!({
        "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 } },
        "occlusionTexture": { "index": 1, "texCoord": 1 },
        "emissiveTexture": { "index": 1, "extensions": { "KHR_texture_transform": {
            "texCoord": 1,
            "scale": [1.0, -1.0],
        } } },
    }));

    written.with("TEXCOORD_1", (FLOAT, "VEC2"), &bytes_of(&SECOND));

    let (mesh, material) = written.made();

    assert_eq!(mesh.besides.what.sets, 1);
    assert_eq!(material.sets.glow, 1);

    has_spots(&mesh, 1, |_, [right, down]| [right, -down]);

    written.material["emissiveTexture"] = Value::Null;

    assert_eq!(written.made().0.besides.what, Beside::NOTHING);
}

#[test]
fn an_accessor_is_mended_where_it_says_so_and_stands_on_zeros_without_a_view() {
    let sparse = |written: &mut Written, accessor: usize, at: &[u16], places: &[[f32; 3]]| {
        let at: Vec<u8> = at.iter().flat_map(|at| at.to_le_bytes()).collect();
        let indices = written.view(&at);
        let values = written.view(&bytes_of(places));

        written.accessors[accessor]["sparse"] = json!({
            "count": places.len(),
            "indices": { "bufferView": indices, "componentType": UNSIGNED_SHORT },
            "values": { "bufferView": values },
        });
    };

    let mut moved = Written::square();

    sparse(&mut moved, 0, &[3], &[[2.0, 3.0, 0.0]]);

    let (mesh, _) = moved.made();

    assert_eq!(mesh.indices.len(), 6);

    corner_at(&mesh, [2.0, 3.0, 0.0]);
    corner_at(&mesh, PLACES[1]);

    let mut from_nothing = Written::square();

    from_nothing.accessors[0]
        .as_object_mut()
        .expect("an accessor")
        .remove("bufferView");
    sparse(&mut from_nothing, 0, &[1, 2, 3], &PLACES[1..]);

    let (mesh, _) = from_nothing.made();

    for place in PLACES {
        corner_at(&mesh, place);
    }

    let mut past = Written::square();

    sparse(&mut past, 0, &[4], &[[0.0; 3]]);

    assert!(matches!(
        past.imported().err(),
        Some(Error::NoSuchElement {
            accessor: 0,
            element: 4,
            count: 4
        })
    ));

    for (what, says) in [
        ("count", json!(u64::MAX)),
        ("count", json!(2)),
        (
            "indices",
            json!({ "bufferView": 99, "componentType": UNSIGNED_SHORT }),
        ),
        (
            "indices",
            json!({ "bufferView": 2, "componentType": FLOAT }),
        ),
        ("values", json!({ "bufferView": 3, "byteOffset": u64::MAX })),
    ] {
        let mut wrong = Written::square();

        sparse(&mut wrong, 0, &[3], &[[2.0, 3.0, 0.0]]);
        wrong.accessors[0]["sparse"][what] = says;

        assert!(wrong.imported().is_err(), "{what}");
    }
}

#[test]
fn an_accessor_of_nothing_may_not_ask_for_more_than_could_be_meant() {
    for count in [1_u64 << 40, 20_000_000] {
        let mut vast = Written::square();

        vast.accessors[0] = json!({
            "componentType": FLOAT,
            "count": count,
            "type": "VEC3",
        });

        assert!(matches!(
            vast.imported().err(),
            Some(Error::PastTheEnd { .. })
        ));
    }
}

fn squeezed(whole: &[u8], stride: usize) -> Vec<u8> {
    const FIRST_VERSION: u8 = 0xa0;
    const IN_EIGHT_BITS: u8 = 0b11;
    const BYTES_OF_THE_TAIL: usize = 32;

    let mut bytes = vec![FIRST_VERSION];

    for at in 0..stride {
        let mut before = 0_u8;

        let mut deltas: Vec<u8> = whole
            .chunks_exact(stride)
            .map(|element| {
                let delta = element[at].wrapping_sub(std::mem::replace(&mut before, element[at]));

                (delta << 1) ^ (delta >> 7).wrapping_neg()
            })
            .collect();

        deltas.resize(16, 0);
        bytes.push(IN_EIGHT_BITS);
        bytes.extend(deltas);
    }

    bytes.extend([0; BYTES_OF_THE_TAIL]);

    bytes
}

#[test]
fn a_document_squeezed_by_meshopt_is_the_one_it_was_before() {
    let plain = Written::square().made().0;

    for extension in ["EXT_meshopt_compression", "KHR_meshopt_compression"] {
        let mut written = Written::square();

        let small = written.bytes.len();
        let bytes = squeezed(&bytes_of(&PLACES), BYTES_OF_A_PLACE);

        written.bytes.extend(&bytes);
        written.views[0] = json!({
            "buffer": 1,
            "byteLength": BYTES_OF_A_PLACE * PLACES.len(),
            "extensions": { extension: {
                "buffer": 0,
                "byteOffset": small,
                "byteLength": bytes.len(),
                "byteStride": BYTES_OF_A_PLACE,
                "count": PLACES.len(),
                "mode": "ATTRIBUTES",
            } },
        });
        written.buffers.push(json!({
            "byteLength": BYTES_OF_A_PLACE * PLACES.len(),
            "extensions": { extension: { "fallback": true } },
        }));

        assert!(written.made().0 == plain);

        written.bytes[small] = 0x55;

        assert!(matches!(
            written.imported().err(),
            Some(Error::DamagedView { index: 0 })
        ));
    }
}

#[test]
fn views_squeezed_into_the_same_bytes_may_not_together_claim_more_than_there_could_be() {
    let mut written = Written::square();

    let elements = 20_000;
    let bytes = squeezed(&bytes_of(&PLACES), BYTES_OF_A_PLACE);
    let begins = written.bytes.len();

    written.bytes.extend(&bytes);

    for _ in 0..2 {
        written.views.push(json!({
            "buffer": 0,
            "byteLength": BYTES_OF_A_PLACE * elements,
            "extensions": { "EXT_meshopt_compression": {
                "buffer": 0,
                "byteOffset": begins,
                "byteLength": bytes.len(),
                "byteStride": BYTES_OF_A_PLACE,
                "count": elements,
                "mode": "ATTRIBUTES",
            } },
        }));
    }

    assert!(matches!(
        written.imported().err(),
        Some(Error::DamagedView { index: 3 })
    ));
}

#[test]
fn what_a_surface_reflects_is_read_with_its_textures_and_an_index_past_the_most_by_its_colour() {
    let reflects = |extensions: Value| {
        Written::square()
            .drawn(json!({ "extensions": extensions }))
            .made()
            .1
    };

    let plain = reflects(json!({}));
    let weak = reflects(json!({ "KHR_materials_specular": {
        "specularFactor": 0.25,
        "specularTexture": { "index": 0 },
        "specularColorFactor": [2.0, 1.0, 0.0],
        "specularColorTexture": { "index": 1, "texCoord": 1 },
    } }));

    assert_eq!(plain.reflects, Reflects::AS_ITS_INDEX_SAYS);
    assert_eq!(
        weak.reflects,
        Reflects {
            strength: Textured {
                factor: 0.25,
                texture: Some(0)
            },
            colour: Textured {
                factor: [2.0, 1.0, 0.0],
                texture: Some(1)
            },
        }
    );
    assert_eq!(weak.sets, Sets::of_each([0, 0, 0, 0, 1]));

    let by_index = |index: f32| {
        let material = reflects(json!({ "KHR_materials_ior": { "ior": index } }));
        let root = (material.index - 1.0) / (material.index + 1.0);

        root * root * material.reflects.colour.factor[0]
    };

    assert!((by_index(1.5) - 0.04).abs() < 1e-5);
    assert!((by_index(1000.0) - (999.0_f32 / 1001.0).powi(2)).abs() < 1e-4);
    assert!((by_index(0.0) - 1.0).abs() < 1e-5);
}

#[test]
fn the_sheen_of_cloth_is_read_with_both_its_textures_and_the_sets_they_are_laid_by() {
    let sheen = |extensions: Value| {
        Written::square()
            .drawn(json!({ "extensions": extensions }))
            .made()
            .1
            .sheen
    };
    let asked = json!({
        "sheenColorFactor": [0.5, 2.0, 0.25],
        "sheenColorTexture": { "index": 0 },
        "sheenRoughnessFactor": 0.75,
        "sheenRoughnessTexture": { "index": 1, "texCoord": 1 },
    });
    let factors_alone = json!({ "sheenColorFactor": [1.0, 1.0, 1.0] });
    let black = json!({ "sheenRoughnessFactor": 0.5, "sheenColorTexture": { "index": 0 } });

    assert_eq!(
        sheen(json!({ "KHR_materials_sheen": asked })),
        Some(Sheen {
            colour: Textured {
                factor: [0.5, 1.0, 0.25],
                texture: Some(0),
            },
            colour_set: 0,
            roughness: Textured {
                factor: 0.75,
                texture: Some(1),
            },
            roughness_set: 1,
        })
    );
    assert_eq!(
        sheen(json!({ "KHR_materials_sheen": factors_alone })),
        Some(Sheen {
            colour: Textured {
                factor: [1.0; 3],
                texture: None,
            },
            colour_set: 0,
            roughness: Textured {
                factor: 0.0,
                texture: None,
            },
            roughness_set: 0,
        })
    );
    assert_eq!(sheen(json!({ "KHR_materials_sheen": black })), None);
    assert_eq!(sheen(json!({})), None);
}

#[test]
fn a_clear_coat_is_read_with_its_three_textures_and_the_sets_they_are_laid_by() {
    let coat = |asked: Value| {
        Written::square()
            .drawn(json!({ "extensions": { "KHR_materials_clearcoat": asked } }))
            .made()
            .1
            .coat
    };
    let of = |factor, texture| Textured { factor, texture };

    assert_eq!(
        coat(json!({
            "clearcoatFactor": 2.0,
            "clearcoatTexture": { "index": 0 },
            "clearcoatRoughnessFactor": 0.25,
            "clearcoatRoughnessTexture": { "index": 0, "texCoord": 1 },
            "clearcoatNormalTexture": { "index": 1, "scale": 0.5 },
        })),
        Some(Coat {
            strength: of(1.0, Some(0)),
            strength_set: 0,
            roughness: of(0.25, Some(0)),
            roughness_set: 1,
            relief: of(0.5, Some(1)),
            relief_set: 0,
        })
    );
    assert_eq!(
        coat(json!({ "clearcoatFactor": 0.5 })),
        Some(Coat {
            strength: of(0.5, None),
            strength_set: 0,
            roughness: of(0.0, None),
            roughness_set: 0,
            relief: of(1.0, None),
            relief_set: 0,
        })
    );
    assert_eq!(coat(json!({ "clearcoatTexture": { "index": 0 } })), None);
}

#[test]
fn a_highlight_drawn_out_is_read_with_its_turn_and_the_picture_of_its_ways() {
    let grain = |asked: Value| {
        Written::square()
            .drawn(json!({ "extensions": { "KHR_materials_anisotropy": asked } }))
            .made()
            .1
            .grain
    };

    assert_eq!(
        grain(json!({
            "anisotropyStrength": 0.6,
            "anisotropyRotation": 1.5,
            "anisotropyTexture": { "index": 0, "texCoord": 1 },
        })),
        Some(Grain {
            strength: Textured {
                factor: 0.6,
                texture: Some(0),
            },
            set: 0,
            turned: 1.5,
        })
    );
    assert_eq!(grain(json!({ "anisotropyRotation": 1.5 })), None);
}

#[test]
fn a_surface_that_asks_for_no_light_is_matt_and_reflects_nothing() {
    let (_, material) = Written::square()
        .drawn(json!({
            "pbrMetallicRoughness": {
                "baseColorFactor": [0.5, 0.25, 0.125, 1.0],
                "baseColorTexture": { "index": 0 },
            },
            "emissiveFactor": [1.0, 1.0, 1.0],
            "normalTexture": { "index": 1 },
            "extensions": { "KHR_materials_unlit": {} },
        }))
        .made();

    assert_eq!(material.colour.factor, [0.5, 0.25, 0.125, 1.0]);
    assert!(material.colour.texture.is_some());
    assert_eq!(
        material.surface,
        Surface::MetalAndRoughness {
            metalness: 0.0,
            roughness: 1.0,
            texture: None
        }
    );
    assert_eq!(material.glow.factor, [0.0; 3]);
    assert_eq!(material.relief.texture, None);
    assert_eq!(material.reflects.strength.factor, 0.0);
}

#[test]
fn slots_are_called_as_the_document_calls_its_materials_and_by_number_where_it_does_not() {
    let model = Written::square()
        .drawn(json!({ "name": " Old\nBark " }))
        .imported()
        .expect("a model");

    assert_eq!(model.slot(0), "Old Bark");
    assert_eq!(model.slot(1), "material 2");
    assert_eq!(model.slots_of_its_own(), 0..2);
}

#[test]
fn what_scatters_in_a_filled_material_seeps_by_how_far_its_light_gets_and_what_it_gives_back() {
    let made = |extensions: Value| {
        Written::square()
            .drawn(json!({
                "extensions": extensions,
                "pbrMetallicRoughness": { "baseColorFactor": [0.2, 0.4, 0.6, 1.0] },
                "emissiveTexture": { "index": 0 },
            }))
            .made()
            .1
    };
    let filled = |gives_back: [f32; 3], forward: f32, thickness: f32| {
        json!({
            "KHR_materials_volume": {
                "thicknessFactor": thickness,
                "attenuationDistance": 0.01,
                "attenuationColor": [(-1.0_f32).exp(), (-2.0_f32).exp(), 1.0],
            },
            "KHR_materials_volume_scatter": {
                "multiscatterColorFactor": gives_back,
                "scatterAnisotropy": forward,
            },
            "KHR_materials_diffuse_transmission": {
                "diffuseTransmissionFactor": 0.75,
                "diffuseTransmissionTexture": { "index": 1, "texCoord": 1 },
            },
        })
    };
    let near = |found: f32, wanted: f32| (found / wanted - 1.0).abs() < 1e-3;

    let white = made(filled([1.0; 3], 0.0, 1.0));
    let seeps = white.seeps.expect("light that seeps");

    assert!(near(seeps.metres[0], 0.01) && near(seeps.metres[1], 0.005));
    assert!(near(seeps.metres[2], 1e3));
    assert_eq!(
        seeps.share,
        Textured {
            factor: 0.75,
            texture: Some(1)
        }
    );
    assert_eq!((seeps.share_set, seeps.forward), (1, 0.0));
    assert_eq!(white.lets_through, 0.0);
    assert_eq!(white.colour.factor, [0.8, 0.85, 0.9, 1.0]);

    let onward = made(filled([1.0; 3], 0.8, 1.0));
    let grey = made(filled([0.5; 3], 0.8, 1.0));

    assert!(near(onward.seeps.expect("it seeps").metres[0], 0.05));
    assert!(grey.seeps.expect("it seeps").metres[0] < 0.05);

    let hollow = made(filled([1.0; 3], 0.0, 0.0));
    let black = made(filled([0.0; 3], 0.0, 1.0));

    for without in [hollow, black] {
        assert_eq!(without.seeps, None);
        assert_eq!(without.lets_through, 0.75);
        assert_eq!(without.colour.factor, [0.2, 0.4, 0.6, 1.0]);
    }
}
