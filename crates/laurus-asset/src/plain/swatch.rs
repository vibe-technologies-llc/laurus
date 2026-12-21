use std::io::Cursor;

use glam::{Vec2, Vec3};
use serde_json::{Value, json};

use super::{Built, Held, UNSIGNED_INT, as_one_file};
use crate::{
    error::{Error, Result},
    picture::Picture,
};

const THICK: f32 = 0.02;
const CUTS_BELOW: f32 = 0.5;
const OPAQUE: u8 = 255;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Roughness {
    Alone(String),
    WithMetal(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Swatch {
    pub metres: [f32; 2],
    pub colour: String,
    pub relief: Option<String>,
    pub rough: Option<Roughness>,
    pub glow: Option<String>,
    pub is_cut: bool,
}

fn joined<const N: usize>(
    colour: png::ColorType,
    [one, other]: [&Picture; 2],
    texel: impl Fn([u8; 4], [u8; 4]) -> [u8; N],
) -> Result<Vec<u8>> {
    let [size, others] = [one, other].map(|picture| [picture.width, picture.height]);
    let [width, height] = size;

    if size != others {
        return Err(Error::UnevenPictures { size, others });
    }

    let pixels: Vec<u8> = one
        .pixels
        .iter()
        .zip(&other.pixels)
        .flat_map(|(one, other)| texel(*one, *other))
        .collect();
    let mut bytes = Cursor::new(Vec::new());

    let mut encoder = png::Encoder::new(&mut bytes, width, height);

    encoder.set_color(colour);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&pixels))
        .map_err(|_| Error::PictureSize { width, height })?;

    Ok(bytes.into_inner())
}

pub fn rough_and_metal(rough: &Picture, metal: &Picture) -> Result<Vec<u8>> {
    joined(
        png::ColorType::Rgb,
        [rough, metal],
        |[rough, ..], [metal, ..]| [OPAQUE, rough, metal],
    )
}

pub fn cut_out(colour: &Picture, lets_through: &Picture) -> Result<Vec<u8>> {
    joined(
        png::ColorType::Rgba,
        [colour, lets_through],
        |[red, green, blue, _], [covers, ..]| [red, green, blue, covers],
    )
}

impl Swatch {
    fn sheet(&self) -> Built {
        let [across, along] = self.metres;
        let mut built = Built::default();

        let corners = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]].map(|[x, z]| {
            built.corner(
                Vec3::new((x - 0.5) * across, 0.0, (z - 0.5) * along),
                Vec3::Y,
                Vec2::new(x, z),
            )
        });

        built.quad(corners);

        built
    }

    fn slab(&self) -> Built {
        let [across, along] = self.metres;

        let mut built = Built::slab(Vec3::new(across, THICK, along));

        for (place, within) in built.places.iter_mut().zip(&mut built.within) {
            place.y += THICK * 0.5;
            *within /= Vec2::from_array(self.metres);
        }

        built
    }

    fn pictures(&self) -> impl Iterator<Item = &str> {
        let rough = self.rough.as_ref().map(|rough| match rough {
            Roughness::Alone(file) | Roughness::WithMetal(file) => file.as_str(),
        });

        [
            Some(self.colour.as_str()),
            self.relief.as_deref(),
            rough,
            self.glow.as_deref(),
        ]
        .into_iter()
        .flatten()
    }

    fn material(&self, name: &str) -> Value {
        let texture = |file: &str| {
            let index = self.pictures().position(|picture| picture == file);

            json!({ "index": index })
        };
        let metal = u8::from(matches!(self.rough, Some(Roughness::WithMetal(_))));

        let mut material = json!({
            "name": name,
            "pbrMetallicRoughness": {
                "baseColorTexture": texture(&self.colour),
                "metallicFactor": metal,
                "roughnessFactor": 1,
            },
        });

        if let Some(Roughness::Alone(file) | Roughness::WithMetal(file)) = &self.rough {
            material["pbrMetallicRoughness"]["metallicRoughnessTexture"] = texture(file);
        }

        if let Some(relief) = &self.relief {
            material["normalTexture"] = texture(relief);
        }

        if let Some(glow) = &self.glow {
            material["emissiveTexture"] = texture(glow);
            material["emissiveFactor"] = json!([1, 1, 1]);
        }

        if self.is_cut {
            material["alphaMode"] = json!("MASK");
            material["alphaCutoff"] = json!(CUTS_BELOW);
            material["doubleSided"] = json!(true);
        }

        material
    }

    pub fn as_glb(&self, name: &str) -> Vec<u8> {
        let (built, thick) = if self.is_cut {
            (self.sheet(), 0.0)
        } else {
            (self.slab(), THICK)
        };
        let mut held = Held::default();

        let places = held.floats("VEC3", &built.places, Vec3::to_array);
        let normals = held.floats("VEC3", &built.normals, Vec3::to_array);
        let within = held.floats("VEC2", &built.within, Vec2::to_array);
        let indices = held.accessor(
            UNSIGNED_INT,
            "SCALAR",
            built.indices.len(),
            built.indices.iter().flat_map(|index| index.to_le_bytes()),
        );
        let [half_across, half_along] = self.metres.map(|side| side * 0.5);

        held.accessors[places]["min"] = json!([-half_across, 0.0, -half_along]);
        held.accessors[places]["max"] = json!([half_across, thick, half_along]);

        let pictures: Vec<Value> = self.pictures().map(|file| json!({ "uri": file })).collect();
        let textures: Vec<Value> = (0..pictures.len())
            .map(|source| json!({ "source": source, "sampler": 0 }))
            .collect();

        as_one_file(
            json!({
                "asset": { "version": "2.0", "generator": "laurus" },
                "scene": 0,
                "scenes": [{ "nodes": [0] }],
                "nodes": [{ "name": name, "mesh": 0 }],
                "meshes": [{
                    "name": name,
                    "primitives": [{
                        "attributes": {
                            "POSITION": places,
                            "NORMAL": normals,
                            "TEXCOORD_0": within,
                        },
                        "indices": indices,
                        "material": 0,
                    }],
                }],
                "materials": [self.material(name)],
                "textures": textures,
                "samplers": [{ "magFilter": 9729, "minFilter": 9987 }],
                "images": pictures,
            }),
            held,
        )
    }
}
