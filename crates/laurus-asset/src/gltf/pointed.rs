use std::collections::BTreeSet;

use crate::{
    error::{Error, Part, Result},
    gltf::document::{AlphaMode, Channel, Document, Material},
    rig::{OfALamp, OfAMaterial},
};

const BY_A_POINTER: &str = "pointer";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moves<'a> {
    Node {
        node: Option<usize>,
        what: &'a str,
    },
    Material {
        material: usize,
        parts: &'static [OfAMaterial],
    },
    Light {
        light: usize,
        parts: &'static [OfALamp],
    },
    Nothing {
        pointer: &'a str,
    },
}

const COLOUR: &[OfAMaterial] = &[
    OfAMaterial::Colour(0),
    OfAMaterial::Colour(1),
    OfAMaterial::Colour(2),
    OfAMaterial::Colour(3),
];
const GLOW: &[OfAMaterial] = &[
    OfAMaterial::Glow(0),
    OfAMaterial::Glow(1),
    OfAMaterial::Glow(2),
];
const COLOUR_OF_A_LAMP: &[OfALamp] = &[OfALamp::Colour(0), OfALamp::Colour(1), OfALamp::Colour(2)];

fn number_and_rest(told: &str) -> Option<(usize, &str)> {
    let (number, rest) = told.split_once('/')?;
    let is_plain = number.bytes().all(|digit| digit.is_ascii_digit());

    is_plain
        .then(|| number.parse().ok())
        .flatten()
        .zip(Some(rest))
}

fn parts_of(material: &Material, what: &str) -> Option<&'static [OfAMaterial]> {
    let extensions = &material.extensions;
    let is_metal_and_roughness = extensions.specular_glossiness.is_none();
    let is_lit = extensions.unlit.is_none();

    match what {
        "pbrMetallicRoughness/baseColorFactor" if is_metal_and_roughness => Some(COLOUR),

        "pbrMetallicRoughness/metallicFactor" if is_metal_and_roughness && is_lit => {
            Some(&[OfAMaterial::Metalness])
        }

        "pbrMetallicRoughness/roughnessFactor" if is_metal_and_roughness && is_lit => {
            Some(&[OfAMaterial::Roughness])
        }

        "alphaCutoff" if material.alpha_mode == AlphaMode::Mask => Some(&[OfAMaterial::CutBelow]),
        "emissiveFactor" if is_lit => Some(GLOW),

        "extensions/KHR_materials_emissive_strength/emissiveStrength" if is_lit => {
            Some(&[OfAMaterial::GlowsTimes])
        }

        "normalTexture/scale" if is_lit && material.normal_texture.is_some() => {
            Some(&[OfAMaterial::StandsOut])
        }

        "extensions/KHR_materials_transmission/transmissionFactor" if is_lit => {
            Some(&[OfAMaterial::Transmission])
        }

        _ => None,
    }
}

fn pointed_at<'a>(document: &Document, pointer: &'a str) -> Result<Moves<'a>> {
    let nothing = Moves::Nothing { pointer };

    if let Some((node, what)) = pointer.strip_prefix("/nodes/").and_then(number_and_rest) {
        return Ok(match what {
            "translation" | "rotation" | "scale" | "weights" => Moves::Node {
                node: Some(node),
                what,
            },

            _ => nothing,
        });
    }

    if let Some((material, what)) = pointer
        .strip_prefix("/materials/")
        .and_then(number_and_rest)
    {
        let held = document.materials.get(material).ok_or(Error::Missing {
            part: Part::Material,
            index: material,
        })?;

        return Ok(
            parts_of(held, what).map_or(nothing, |parts| Moves::Material { material, parts })
        );
    }

    if let Some((light, what)) = pointer
        .strip_prefix("/extensions/KHR_lights_punctual/lights/")
        .and_then(number_and_rest)
    {
        if light >= document.extensions.lights.lights.len() {
            return Err(Error::Missing {
                part: Part::Light,
                index: light,
            });
        }

        return Ok(match what {
            "color" => Moves::Light {
                light,
                parts: COLOUR_OF_A_LAMP,
            },

            "intensity" => Moves::Light {
                light,
                parts: &[OfALamp::Strength],
            },

            _ => nothing,
        });
    }

    Ok(nothing)
}

pub fn moved_by<'a>(document: &Document, channel: &'a Channel) -> Result<Moves<'a>> {
    let target = &channel.target;

    if target.path != BY_A_POINTER {
        return Ok(Moves::Node {
            node: target.node,
            what: &target.path,
        });
    }

    target
        .extensions
        .pointed
        .as_ref()
        .ok_or(Error::PointsNowhere {
            sampler: channel.sampler,
        })
        .and_then(|pointed| pointed_at(document, &pointed.pointer))
}

#[derive(Debug, Default)]
pub struct Moved {
    pub materials: BTreeSet<(usize, OfAMaterial)>,
    pub lights: BTreeSet<usize>,
    pub passed_over: BTreeSet<String>,
}

impl Moved {
    pub fn within(document: &Document) -> Result<Self> {
        let mut moved = Self::default();
        let channels = document
            .animations
            .iter()
            .flat_map(|animation| &animation.channels);

        for channel in channels {
            match moved_by(document, channel)? {
                Moves::Node { .. } => {}

                Moves::Material { material, parts } => moved
                    .materials
                    .extend(parts.iter().map(|part| (material, *part))),

                Moves::Light { light, .. } => {
                    moved.lights.insert(light);
                }

                Moves::Nothing { pointer } => {
                    moved.passed_over.insert(pointer.to_owned());
                }
            }
        }

        Ok(moved)
    }

    pub fn may_be_cut(&self, material: usize) -> bool {
        [OfAMaterial::Colour(3), OfAMaterial::CutBelow]
            .into_iter()
            .any(|part| self.materials.contains(&(material, part)))
    }
}
