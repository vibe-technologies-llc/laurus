use std::collections::BTreeMap;

use glam::{Affine3A, Mat4, Vec3};
use laurus_core::{BYTES_OF_A_HOLD, Hold, Morph};
use serde_json::Value;

use crate::{
    error::{Error, Part, Result},
    gltf::{
        Placed,
        data::Data,
        document::{self, Animation, Channel, Interpolation, Node, Sampler},
    },
    model::Mesh,
    rig::{
        Between, Clip, Joint, Keys, Morphing, Rig, Skin, Track, Weighing, affine_of,
        name_short_enough_to_keep, rows_of,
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
    let Some(joint) = channel.target.node.and_then(|node| places.get(&node)) else {
        return Ok(None);
    };
    let Sampled { sampler, between } = sampled(animation, channel)?;

    let keys = match channel.target.path.as_str() {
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
    let run = channel.target.node.and_then(|node| runs.get(&node));

    let (Some(Run { first, morphs }), WEIGHTS) = (run, channel.target.path.as_str()) else {
        return Ok(Some(Vec::new()));
    };
    let Sampled { sampler, between } = sampled(animation, channel)?;

    let seconds = seconds_of(data, sampler)?;
    let weights: Vec<f32> = data
        .finite_floats::<1>(sampler.output)?
        .into_iter()
        .flatten()
        .collect();

    let weighings: Vec<Weighing> = (*first..)
        .take(*morphs)
        .map(|morph| Weighing {
            morph,
            between,
            seconds: seconds.clone(),
            keys: weights
                .iter()
                .skip((morph - first) as usize)
                .step_by(*morphs)
                .copied()
                .collect(),
        })
        .collect();

    let is_whole = weights.len().is_multiple_of(*morphs)
        && weighings
            .iter()
            .all(|weighing| weighing.is_whole(*first as usize + morphs));

    Ok(is_whole.then_some(weighings))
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

fn clip_of(
    data: &Data<'_>,
    number: usize,
    animation: &Animation,
    places: &BTreeMap<usize, u32>,
    runs: &BTreeMap<usize, Run>,
) -> Result<Clip> {
    let tracks: Vec<Track> = animation
        .channels
        .iter()
        .filter_map(|channel| track_of(data, animation, channel, places).transpose())
        .collect::<Result<_>>()?;

    if !tracks.iter().all(|track| track.is_whole(places.len())) {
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
        name: animation
            .name
            .as_deref()
            .map_or_else(|| format!("clip {}", number + 1), name_short_enough_to_keep),
        seconds: tracks
            .iter()
            .map(|track| &track.seconds)
            .chain(weighings.iter().map(|weighing| &weighing.seconds))
            .filter_map(|seconds| seconds.last())
            .copied()
            .fold(0.0, f32::max),
        weighings: weighings.into_iter().map(Weighing::thinned).collect(),
        tracks,
    })
}

impl Rigged {
    pub fn of(data: &Data<'_>, placed: &[Placed<'_>]) -> Result<Self> {
        let document = data.document;

        let mut morphs = Vec::new();
        let mut runs = BTreeMap::new();

        for (joint, placed) in (0..).zip(placed) {
            let Some(index) = placed.node.mesh else {
                continue;
            };
            let mesh = document.meshes.get(index).ok_or(Error::Missing {
                part: Part::Mesh,
                index,
            })?;
            let of_the_node = morphings_of(placed.node, mesh, joint);

            if !of_the_node.iter().all(|morph| morph.at_rest.is_finite()) {
                return Err(Error::NotFinite {
                    part: Part::Mesh,
                    index,
                });
            }

            if !of_the_node.is_empty() {
                runs.insert(
                    placed.index,
                    Run {
                        first: morphs.len() as u32,
                        morphs: of_the_node.len(),
                    },
                );
                morphs.extend(of_the_node);
            }
        }

        if document.skins.is_empty() && document.animations.is_empty() && morphs.is_empty() {
            return Ok(Self {
                rig: Rig::default(),
                runs,
            });
        }

        let places: BTreeMap<usize, u32> =
            placed.iter().map(|placed| placed.index).zip(0..).collect();

        Ok(Self {
            rig: Rig {
                joints: placed
                    .iter()
                    .map(|placed| Joint {
                        name: placed
                            .node
                            .name
                            .as_deref()
                            .map_or_else(String::new, name_short_enough_to_keep),
                        under: placed.under.map(|under| under as u32),
                        rows: rows_of(&placed.own),
                    })
                    .collect(),
                skins: (0..document.skins.len())
                    .map(|number| skin_of(data, number, &places))
                    .collect::<Result<_>>()?,
                clips: document
                    .animations
                    .iter()
                    .enumerate()
                    .map(|(number, animation)| clip_of(data, number, animation, &places, &runs))
                    .collect::<Result<_>>()?,
                morphs,
            },
            runs,
        })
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
