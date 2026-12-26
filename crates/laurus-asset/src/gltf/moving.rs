use std::{collections::BTreeMap, ops::Range};

use glam::{Affine3A, Mat4, Vec3};
use laurus_core::{BYTES_OF_A_HOLD, Hold, Morph};
use serde_json::Value;

use crate::{
    error::{Error, Part, Result},
    gltf::{
        data::Data,
        document::{self, Animation, Channel, Interpolation, Node, Sampler},
        made::Placed,
        pointed::{Moved, Moves, moved_by},
    },
    model::Mesh,
    rig::{
        Between, Clip, Dial, Joint, Keys, Morphing, OfALamp, OfAMaterial, Rig, Skin, Track, Turns,
        Weighing, affine_of, name_short_enough_to_keep, rows_of,
    },
};

const WEIGHTS: &str = "weights";
const NAMES_OF_THE_TARGETS: &str = "targetNames";

pub struct Rigged {
    pub rig: Rig,
    runs: BTreeMap<usize, Run>,
}

#[derive(Clone, Copy)]
struct Run {
    first: u32,
    morphs: usize,
}

struct Sampled<'a> {
    sampler: &'a Sampler,
    between: Between,
}

fn skin_of(data: &Data<'_>, number: usize, places: &BTreeMap<usize, u32>) -> Result<Skin> {
    let skin = &data.document.skins[number];
    let joints = skin
        .joints
        .iter()
        .map(|node| {
            places.get(node).copied().ok_or(Error::Missing {
                part: Part::Node,
                index: *node,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    let into_the_joints = match skin.inverse_bind_matrices {
        Some(matrices) => data
            .finite_floats::<16>(matrices)?
            .iter()
            .map(|columns| rows_of(&Affine3A::from_mat4(Mat4::from_cols_array(columns))))
            .collect(),

        None => vec![rows_of(&Affine3A::IDENTITY); joints.len()],
    };

    if joints.is_empty() || into_the_joints.len() < joints.len() {
        return Err(Error::Missing {
            part: Part::Skin,
            index: number,
        });
    }

    Ok(Skin {
        into_the_joints: into_the_joints[..joints.len()].to_vec(),
        joints,
    })
}

fn sampled<'a>(animation: &'a Animation, channel: &Channel) -> Result<Sampled<'a>> {
    let sampler = animation
        .samplers
        .get(channel.sampler)
        .ok_or(Error::Missing {
            part: Part::Sampler,
            index: channel.sampler,
        })?;

    Ok(Sampled {
        sampler,
        between: match sampler.interpolation {
            Interpolation::Linear => Between::Straight,
            Interpolation::Step => Between::Held,
            Interpolation::CubicSpline => Between::Curved,
        },
    })
}

fn seconds_of(data: &Data<'_>, sampler: &Sampler) -> Result<Vec<f32>> {
    Ok(data
        .finite_floats::<1>(sampler.input)?
        .into_iter()
        .flatten()
        .collect())
}

fn track_of(
    data: &Data<'_>,
    animation: &Animation,
    channel: &Channel,
    places: &BTreeMap<usize, u32>,
) -> Result<Option<Track>> {
    let Moves::Node {
        node: Some(node),
        what,
    } = moved_by(data.document, channel)?
    else {
        return Ok(None);
    };
    let Some(joint) = places.get(&node) else {
        return Ok(None);
    };
    let Sampled { sampler, between } = sampled(animation, channel)?;

    let keys = match what {
        "translation" => Keys::Places(data.finite_floats(sampler.output)?),
        "rotation" => Keys::Turns(data.finite_floats(sampler.output)?),
        "scale" => Keys::Sizes(data.finite_floats(sampler.output)?),
        _ => return Ok(None),
    };

    Ok(Some(Track {
        joint: *joint,
        between,
        seconds: seconds_of(data, sampler)?,
        keys,
    }))
}

fn weighings_of(
    data: &Data<'_>,
    animation: &Animation,
    channel: &Channel,
    runs: &BTreeMap<usize, Run>,
) -> Result<Option<Vec<Weighing>>> {
    let Moves::Node {
        node: Some(node),
        what: WEIGHTS,
    } = moved_by(data.document, channel)?
    else {
        return Ok(Some(Vec::new()));
    };
    let Some(Run { first, morphs }) = runs.get(&node) else {
        return Ok(Some(Vec::new()));
    };
    let Sampled { sampler, between } = sampled(animation, channel)?;

    let weights = flat(data.finite_floats::<1>(sampler.output)?);
    let weighings = column_by_column(
        between,
        &seconds_of(data, sampler)?,
        &weights,
        *first..first + *morphs as u32,
    );

    Ok(weighings)
}

fn flat<const N: usize>(keys: Vec<[f32; N]>) -> Vec<f32> {
    keys.into_iter().flatten().collect()
}

fn column_by_column(
    between: Between,
    seconds: &[f32],
    keys: &[f32],
    moved: Range<u32>,
) -> Option<Vec<Weighing>> {
    let columns = moved.len();

    let weighings: Vec<Weighing> = moved
        .clone()
        .map(|morph| Weighing {
            morph,
            between,
            seconds: seconds.to_vec(),
            keys: keys
                .iter()
                .skip((morph - moved.start) as usize)
                .step_by(columns)
                .copied()
                .collect(),
        })
        .collect();

    let is_whole = keys.len().is_multiple_of(columns)
        && weighings
            .iter()
            .all(|weighing| weighing.is_whole(moved.end as usize));

    is_whole.then_some(weighings)
}

fn keys_of_parts(data: &Data<'_>, accessor: usize, parts: usize) -> Result<Vec<f32>> {
    match parts {
        1 => data.finite_floats::<1>(accessor).map(flat),
        3 => data.finite_floats::<3>(accessor).map(flat),
        _ => data.finite_floats::<4>(accessor).map(flat),
    }
}

fn first_number_of(material: &document::Material, what: OfAMaterial) -> f32 {
    let metal = &material.pbr_metallic_roughness;
    let extensions = &material.extensions;

    match what {
        OfAMaterial::Colour(part) => metal.base_color_factor[usize::from(part)],
        OfAMaterial::Metalness => metal.metallic_factor,
        OfAMaterial::Roughness => metal.roughness_factor,
        OfAMaterial::Glow(part) => material.emissive_factor[usize::from(part)],
        OfAMaterial::GlowsTimes => extensions.emissive_strength.emissive_strength,
        OfAMaterial::StandsOut => material.normal_texture.map_or(1.0, |texture| texture.scale),
        OfAMaterial::CutBelow => material.alpha_cutoff,
        OfAMaterial::Transmission => extensions.transmission.transmission_factor,
    }
}

fn turned_together_with(what: OfAMaterial) -> Vec<OfAMaterial> {
    match what {
        OfAMaterial::Glow(_) | OfAMaterial::GlowsTimes => vec![
            OfAMaterial::Glow(0),
            OfAMaterial::Glow(1),
            OfAMaterial::Glow(2),
            OfAMaterial::GlowsTimes,
        ],

        other => vec![other],
    }
}

pub struct Shining {
    pub light: usize,
    pub joint: Option<u32>,
}

struct Dials {
    dials: Vec<Dial>,
    at: BTreeMap<Turns, u32>,
}

impl Dials {
    fn of(document: &document::Document, moved: &Moved, shining: &[Shining]) -> Self {
        let mut dials = Self {
            dials: Vec::new(),
            at: BTreeMap::new(),
        };

        for (material, what) in &moved.materials {
            for what in turned_together_with(*what) {
                dials.adds(Dial {
                    turns: Turns::Material {
                        material: *material as u32,
                        what,
                    },
                    at_rest: first_number_of(&document.materials[*material], what),
                    joint: None,
                });
            }
        }

        for (lamp, shining) in (0..).zip(shining) {
            if !moved.lights.contains(&shining.light) {
                continue;
            }

            let light = &document.extensions.lights.lights[shining.light];

            for what in OfALamp::EACH {
                dials.adds(Dial {
                    turns: Turns::Lamp { lamp, what },
                    at_rest: match what {
                        OfALamp::Colour(part) => light.color[usize::from(part)],
                        OfALamp::Strength => light.intensity,
                    },
                    joint: shining.joint,
                });
            }
        }

        dials
    }

    fn adds(&mut self, dial: Dial) {
        let next = self.dials.len() as u32;

        self.at.entry(dial.turns).or_insert_with(|| {
            self.dials.push(dial);

            next
        });
    }

    fn turnings_of(
        &self,
        data: &Data<'_>,
        animation: &Animation,
        channel: &Channel,
        shining: &[Shining],
    ) -> Result<Option<Vec<Weighing>>> {
        let turned: Vec<Vec<Turns>> = match moved_by(data.document, channel)? {
            Moves::Node { .. } | Moves::Nothing { .. } => return Ok(Some(Vec::new())),

            Moves::Material { material, parts } => vec![
                parts
                    .iter()
                    .map(|what| Turns::Material {
                        material: material as u32,
                        what: *what,
                    })
                    .collect(),
            ],

            Moves::Light { light, parts } => (0..)
                .zip(shining)
                .filter(|(_, shining)| shining.light == light)
                .map(|(lamp, _)| {
                    parts
                        .iter()
                        .map(|what| Turns::Lamp { lamp, what: *what })
                        .collect()
                })
                .collect(),
        };
        let Sampled { sampler, between } = sampled(animation, channel)?;
        let seconds = seconds_of(data, sampler)?;

        let mut turnings = Vec::new();

        for together in turned {
            let keys = keys_of_parts(data, sampler.output, together.len())?;
            let columns = column_by_column(between, &seconds, &keys, 0..together.len() as u32);

            let Some(columns) = columns else {
                return Ok(None);
            };

            turnings.extend(
                columns
                    .into_iter()
                    .zip(together)
                    .map(|(column, turns)| Weighing {
                        morph: self.at[&turns],
                        ..column
                    }),
            );
        }

        Ok(Some(turnings))
    }
}

fn names_of(mesh: &document::Mesh) -> Vec<Option<&str>> {
    mesh.extras[NAMES_OF_THE_TARGETS]
        .as_array()
        .map(|names| names.iter().map(Value::as_str).collect())
        .unwrap_or_default()
}

fn morphings_of(node: &Node, mesh: &document::Mesh, joint: u32) -> Vec<Morphing> {
    let names = names_of(mesh);
    let weights = if node.weights.is_empty() {
        &mesh.weights
    } else {
        &node.weights
    };

    (0..mesh.morphs())
        .map(|number| Morphing {
            name: names.get(number).copied().flatten().map_or_else(
                || format!("morph {}", number + 1),
                name_short_enough_to_keep,
            ),
            at_rest: weights.get(number).copied().unwrap_or(0.0),
            joint,
        })
        .collect()
}

pub fn name_of_a_clip(number: usize, animation: &Animation) -> String {
    animation
        .name
        .as_deref()
        .map_or_else(|| format!("clip {}", number + 1), name_short_enough_to_keep)
}

fn clip_of(
    data: &Data<'_>,
    number: usize,
    animation: &Animation,
    places: &BTreeMap<usize, u32>,
    joints: usize,
    runs: &BTreeMap<usize, Run>,
) -> Result<Clip> {
    let tracks: Vec<Track> = animation
        .channels
        .iter()
        .filter_map(|channel| track_of(data, animation, channel, places).transpose())
        .collect::<Result<_>>()?;

    if !tracks.iter().all(|track| track.is_whole(joints)) {
        return Err(Error::UnevenClip { clip: number });
    }

    let weighings: Vec<Weighing> = animation
        .channels
        .iter()
        .map(|channel| {
            weighings_of(data, animation, channel, runs)?.ok_or(Error::UnevenClip { clip: number })
        })
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect();

    Ok(Clip {
        name: name_of_a_clip(number, animation),
        seconds: tracks
            .iter()
            .map(|track| &track.seconds)
            .chain(weighings.iter().map(|weighing| &weighing.seconds))
            .filter_map(|seconds| seconds.last())
            .copied()
            .fold(0.0, f32::max),
        weighings: weighings.into_iter().map(Weighing::thinned).collect(),
        turnings: Vec::new(),
        swappings: Vec::new(),
        tracks,
    })
}

impl Rigged {
    pub fn of(
        data: &Data<'_>,
        placed: &[Placed<'_>],
        skin_remap: &[Option<usize>],
    ) -> Result<Self> {
        let document = data.document;

        let mut morphs = Vec::new();
        let mut runs = BTreeMap::new();

        for (joint, placed) in (0..).zip(placed) {
            if !placed.keeps_mesh {
                continue;
            }

            let Some((node_index, node)) = placed.index.zip(placed.node) else {
                continue;
            };
            let Some(index) = node.mesh else {
                continue;
            };
            let mesh = document.meshes.get(index).ok_or(Error::Missing {
                part: Part::Mesh,
                index,
            })?;

            let of_the_node = morphings_of(node, mesh, joint);

            if !of_the_node.iter().all(|morph| morph.at_rest.is_finite()) {
                return Err(Error::NotFinite {
                    part: Part::Mesh,
                    index,
                });
            }

            if !of_the_node.is_empty() {
                runs.insert(
                    node_index,
                    Run {
                        first: morphs.len() as u32,
                        morphs: of_the_node.len(),
                    },
                );
                morphs.extend(of_the_node);
            }
        }

        let staying_skins: Vec<usize> = skin_remap
            .iter()
            .enumerate()
            .filter_map(|(index, kept)| kept.map(|_| index))
            .collect();

        if staying_skins.is_empty() && document.animations.is_empty() && morphs.is_empty() {
            return Ok(Self {
                rig: Rig::default(),
                runs,
            });
        }

        let places: BTreeMap<usize, u32> = placed
            .iter()
            .enumerate()
            .filter_map(|(joint, placed)| Some((placed.index?, joint as u32)))
            .collect();

        Ok(Self {
            rig: Rig {
                joints: placed
                    .iter()
                    .map(|placed| Joint {
                        name: placed
                            .node
                            .and_then(|node| node.name.as_deref())
                            .map_or_else(String::new, name_short_enough_to_keep),
                        under: placed.under.map(|under| under as u32),
                        rows: rows_of(&placed.own),
                    })
                    .collect(),
                skins: staying_skins
                    .into_iter()
                    .map(|number| skin_of(data, number, &places))
                    .collect::<Result<_>>()?,
                clips: document
                    .animations
                    .iter()
                    .enumerate()
                    .map(|(number, animation)| {
                        clip_of(data, number, animation, &places, placed.len(), &runs)
                    })
                    .collect::<Result<_>>()?,
                morphs,
                dials: Vec::new(),
                skulls: Vec::new(),
                pieces: Vec::new(),
            },
            runs,
        })
    }

    pub fn is_turned_by(
        &mut self,
        data: &Data<'_>,
        moved: &Moved,
        shining: &[Shining],
    ) -> Result<()> {
        let dials = Dials::of(data.document, moved, shining);

        for (number, (clip, animation)) in self
            .rig
            .clips
            .iter_mut()
            .zip(&data.document.animations)
            .enumerate()
        {
            for channel in &animation.channels {
                let turnings = dials
                    .turnings_of(data, animation, channel, shining)?
                    .ok_or(Error::UnevenClip { clip: number })?;

                clip.seconds = turnings
                    .iter()
                    .filter_map(|turning| turning.seconds.last().copied())
                    .fold(clip.seconds, f32::max);
                clip.turnings
                    .extend(turnings.into_iter().map(Weighing::thinned));
            }
        }

        self.rig.dials = dials.dials;

        Ok(())
    }

    pub fn morphs_of(&self, node: usize) -> Option<u32> {
        self.runs.get(&node).map(|run| run.first)
    }

    pub fn morphs_go_with_what_pulls_them(&mut self, first: u32, skin: usize, meshes: &[&Mesh]) {
        let Some(joints) = self.rig.skins.get(skin).map(|skin| &skin.joints) else {
            return;
        };
        let morphs = meshes.iter().map(|mesh| mesh.morphs.len()).max();

        for number in 0..morphs.unwrap_or(0) {
            let mut pulled = vec![0.0_f32; joints.len()];

            for mesh in meshes {
                let (holds, _) = mesh.holds.as_chunks::<BYTES_OF_A_HOLD>();
                let shifts = mesh.morphs.get(number).into_iter().flat_map(Morph::each);

                for (corner, shift) in shifts {
                    let went = Vec3::from(shift.place).length();
                    let hold = holds.get(corner as usize).map(Hold::unpacked);

                    for (joint, share) in hold.iter().flat_map(Hold::pulls) {
                        if let Some(pulled) = pulled.get_mut(usize::from(joint)) {
                            *pulled += went * share;
                        }
                    }
                }
            }

            let most = pulled
                .iter()
                .enumerate()
                .filter(|(_, pull)| **pull > 0.0)
                .max_by(|(_, one), (_, other)| one.total_cmp(other));

            if let (Some((joint, _)), Some(morph)) =
                (most, self.rig.morphs.get_mut(first as usize + number))
            {
                morph.joint = joints[joint];
            }
        }
    }

    pub fn joint(&self, number: u32) -> Option<u32> {
        (!self.rig.is_empty()).then_some(number)
    }

    pub fn joins(&mut self, under: Option<u32>, own: &Affine3A) -> Option<u32> {
        under?;
        self.rig.joints.push(Joint {
            name: String::new(),
            under,
            rows: rows_of(own),
        });

        Some(self.rig.joints.len() as u32 - 1)
    }

    pub fn holds(&self, mesh: usize, skin: usize, wanted: usize) -> Result<()> {
        let held = self
            .rig
            .skins
            .get(skin)
            .ok_or(Error::Missing {
                part: Part::Skin,
                index: skin,
            })?
            .joints
            .len();

        if wanted > held {
            return Err(Error::TooFewJoints {
                mesh,
                skin,
                wanted,
                held,
            });
        }

        Ok(())
    }

    pub fn rows_at_rest(&self, skin: usize) -> [[f32; 4]; 3] {
        self.rig
            .bends(skin, &self.rig.stands(&[]))
            .first()
            .map_or_else(
                || rows_of(&Affine3A::IDENTITY),
                |rows| rows_of(&affine_of(rows)),
            )
    }
}
