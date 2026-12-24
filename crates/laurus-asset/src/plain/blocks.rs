use std::collections::BTreeMap;

use glam::{DVec3, Mat3, Vec2};
use serde_json::{Value, json};

use super::{Built, Held, as_one_file, attributes_of, indices_of, tile};
use crate::blockout::Blockout;

const GRID: &str = "grid";
const ROUGHNESS_OF_THE_GRID: f32 = 0.75;
const GREY_OF_A_SLOT: [f32; 4] = [0.5, 0.5, 0.5, 1.0];

#[derive(Clone, Copy, Debug)]
pub struct Stands<'a> {
    pub shape: &'a Blockout,
    pub at: DVec3,
    pub turned: Mat3,
    pub slot: Option<&'a str>,
}

impl Stands<'_> {
    fn is_built_into(&self, built: &mut Built) {
        for face in self.shape.faces() {
            let first = built.places.len() as u32;
            let normal = (self.turned * face.normal.as_vec3()).normalize_or_zero();

            for corner in &face.corners {
                let place = self.at + self.turned.as_dmat3() * *corner;

                built.corner(
                    place.as_vec3(),
                    normal,
                    Vec2::from(self.shape.at(&face, *corner)),
                );
            }

            built
                .indices
                .extend(face.triangles.iter().flatten().map(|corner| first + corner));
        }
    }
}

fn material_of(slot: Option<&str>) -> Value {
    slot.map_or_else(
        || {
            json!({
                "name": GRID,
                "pbrMetallicRoughness": {
                    "baseColorTexture": { "index": 0 },
                    "metallicFactor": 0.0,
                    "roughnessFactor": ROUGHNESS_OF_THE_GRID,
                },
            })
        },
        |slot| {
            json!({
                "name": slot,
                "pbrMetallicRoughness": {
                    "baseColorFactor": GREY_OF_A_SLOT,
                    "metallicFactor": 0.0,
                },
            })
        },
    )
}

pub fn as_one_glb(name: &str, blocks: &[Stands<'_>]) -> Vec<u8> {
    let mut held = Held::default();
    let mut by_slot: BTreeMap<Option<&str>, Built> = BTreeMap::new();

    for block in blocks {
        block.is_built_into(by_slot.entry(block.slot).or_default());
    }

    let wears_the_grid = by_slot.contains_key(&None);
    let primitives: Vec<Value> = by_slot
        .values()
        .enumerate()
        .map(|(material, built)| {
            json!({
                "attributes": attributes_of(&mut held, built),
                "indices": indices_of(&mut held, built),
                "material": material,
            })
        })
        .collect();
    let materials: Vec<Value> = by_slot.keys().map(|slot| material_of(*slot)).collect();

    let mut document = json!({
        "asset": { "version": "2.0", "generator": "laurus" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "name": name, "mesh": 0 }],
        "meshes": [{ "name": name, "primitives": primitives }],
        "materials": materials,
    });

    if wears_the_grid {
        document["images"] = json!([{ "bufferView": held.view(&tile()), "mimeType": "image/png" }]);
        document["textures"] = json!([{ "source": 0, "sampler": 0 }]);
        document["samplers"] = json!([{ "magFilter": 9729, "minFilter": 9987 }]);
    }

    as_one_file(document, held)
}
