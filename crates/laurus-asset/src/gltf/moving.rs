use std::collections::BTreeMap;

use glam::{Affine3A, Mat4};

use crate::{
    error::{Error, Part, Result},
    gltf::{
        Placed,
        data::Data,
        document::{Animation, Channel, Interpolation},
    },
    rig::{
        Between, Clip, Joint, Keys, Rig, Skin, Track, affine_of, name_short_enough_to_keep, rows_of,
    },
};

pub struct Rigged {
    pub rig: Rig,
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

fn track_of(
    data: &Data<'_>,
    animation: &Animation,
    channel: &Channel,
    places: &BTreeMap<usize, u32>,
) -> Result<Option<Track>> {
    let Some(joint) = channel.target.node.and_then(|node| places.get(&node)) else {
        return Ok(None);
    };
    let sampler = animation
        .samplers
        .get(channel.sampler)
        .ok_or(Error::Missing {
            part: Part::Sampler,
            index: channel.sampler,
        })?;

    let keys = match channel.target.path.as_str() {
        "translation" => Keys::Places(data.finite_floats(sampler.output)?),
        "rotation" => Keys::Turns(data.finite_floats(sampler.output)?),
        "scale" => Keys::Sizes(data.finite_floats(sampler.output)?),
        _ => return Ok(None),
    };

    Ok(Some(Track {
        joint: *joint,
        between: match sampler.interpolation {
            Interpolation::Linear => Between::Straight,
            Interpolation::Step => Between::Held,
            Interpolation::CubicSpline => Between::Curved,
        },
        seconds: data
            .finite_floats::<1>(sampler.input)?
            .into_iter()
            .flatten()
            .collect(),
        keys,
    }))
}

fn clip_of(
    data: &Data<'_>,
    number: usize,
    animation: &Animation,
    places: &BTreeMap<usize, u32>,
) -> Result<Clip> {
    let tracks: Vec<Track> = animation
        .channels
        .iter()
        .filter_map(|channel| track_of(data, animation, channel, places).transpose())
        .collect::<Result<_>>()?;

    if !tracks.iter().all(|track| track.is_whole(places.len())) {
        return Err(Error::UnevenClip { clip: number });
    }

    Ok(Clip {
        name: animation
            .name
            .as_deref()
            .map_or_else(|| format!("clip {}", number + 1), name_short_enough_to_keep),
        seconds: tracks
            .iter()
            .filter_map(|track| track.seconds.last())
            .copied()
            .fold(0.0, f32::max),
        tracks,
    })
}

impl Rigged {
    pub fn of(data: &Data<'_>, placed: &[Placed<'_>]) -> Result<Self> {
        let document = data.document;

        if document.skins.is_empty() && document.animations.is_empty() {
            return Ok(Self {
                rig: Rig::default(),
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
                    .map(|(number, animation)| clip_of(data, number, animation, &places))
                    .collect::<Result<_>>()?,
            },
        })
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
