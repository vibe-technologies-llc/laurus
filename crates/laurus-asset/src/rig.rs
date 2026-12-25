mod bending;
mod carrying;
mod dialling;
mod leading;
mod making;
mod matching;
mod pairing;
mod pieces;
mod posing;
mod swinging;
mod wearing;
mod weighing;

use std::ops::{Add, Mul, Sub};

use glam::{Affine3A, Mat4, Quat, Vec3, Vec4};

pub use self::{
    bending::Sole,
    carrying::{Carried, Gone, Measured},
    dialling::{Dial, OfALamp, OfAMaterial, Turns},
    leading::Led,
    making::{BothSides, LaidKeys, Reflection, Stretch},
    matching::{
        Ahead, Drawn, Found, Likeness, MOMENTS_AHEAD, Moments, SECONDS_AHEAD, Sought, Weights,
    },
    pairing::{Pairing, Unpaired},
    pieces::{
        NO_PICTURE, PICTURE_AT_REST, PictureOfAPiece, Piece, Spread, Swapping, Swaps, Worn, depths,
        from_the_back, moved_and_shown, seen_from_behind,
    },
    posing::{Above, Nudge, Stance},
    weighing::{Morphing, Weighing},
};
pub(crate) use self::{
    dialling::{read_dial, write_dial},
    pieces::{read_piece, write_piece},
    weighing::{read_morphing, read_weighing, write_morphing, write_weighing},
};
use crate::{
    error::Result,
    packed::{Reader, Writer},
};

const LONGEST_NAME: usize = 1 << 12;

#[derive(Clone, Debug, PartialEq)]
pub struct Joint {
    pub name: String,
    pub under: Option<u32>,
    pub rows: [[f32; 4]; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    pub joints: Vec<u32>,
    pub into_the_joints: Vec<[[f32; 4]; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Between {
    Held,
    Straight,
    Curved,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Keys {
    Places(Vec<[f32; 3]>),
    Turns(Vec<[f32; 4]>),
    Sizes(Vec<[f32; 3]>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub joint: u32,
    pub between: Between,
    pub seconds: Vec<f32>,
    pub keys: Keys,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub name: String,
    pub seconds: f32,
    pub tracks: Vec<Track>,
    pub weighings: Vec<Weighing>,
    pub turnings: Vec<Weighing>,
    pub swappings: Vec<Swapping>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playing {
    pub clip: usize,
    pub seconds: f32,
    pub share: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rig {
    pub joints: Vec<Joint>,
    pub skins: Vec<Skin>,
    pub clips: Vec<Clip>,
    pub morphs: Vec<Morphing>,
    pub dials: Vec<Dial>,
    pub skulls: Vec<Skull>,
    pub pieces: Vec<Piece>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skull {
    pub joint: u32,
    pub round: f32,
    pub reaches: f32,
}

#[derive(Clone, Copy)]
struct Within {
    before: usize,
    after: usize,
    share: f32,
    apart: f32,
}

impl Track {
    fn bytes(&self) -> usize {
        size_of_val(&self.seconds[..])
            + match &self.keys {
                Keys::Places(keys) | Keys::Sizes(keys) => size_of_val(&keys[..]),
                Keys::Turns(keys) => size_of_val(&keys[..]),
            }
    }
}

impl Rig {
    pub fn bytes(&self) -> usize {
        let skins = self
            .skins
            .iter()
            .map(|skin| size_of_val(&skin.joints[..]) + size_of_val(&skin.into_the_joints[..]))
            .sum::<usize>();
        let tracks = self.clips.iter().flat_map(|clip| &clip.tracks);

        let weighings = self
            .clips
            .iter()
            .flat_map(|clip| clip.weighings.iter().chain(&clip.turnings));

        let swappings = self.clips.iter().flat_map(|clip| &clip.swappings);

        size_of_val(&self.joints[..])
            + skins
            + tracks.map(Track::bytes).sum::<usize>()
            + weighings.map(Weighing::bytes).sum::<usize>()
            + size_of_val(&self.morphs[..])
            + size_of_val(&self.dials[..])
            + size_of_val(&self.pieces[..])
            + swappings.map(Swapping::bytes).sum::<usize>()
    }
}

pub fn affine_of(rows: &[[f32; 4]; 3]) -> Affine3A {
    Affine3A::from_mat4(
        Mat4::from_cols(
            rows[0].into(),
            rows[1].into(),
            rows[2].into(),
            Vec4::new(0.0, 0.0, 0.0, 1.0),
        )
        .transpose(),
    )
}

pub fn rows_of(transform: &Affine3A) -> [[f32; 4]; 3] {
    let matrix = Mat4::from(*transform);

    [0, 1, 2].map(|row| matrix.row(row).to_array())
}

fn within(seconds: &[f32], at: f32) -> Within {
    let after = seconds.partition_point(|key| *key <= at);
    let last = seconds.len().saturating_sub(1);

    if after == 0 || after > last {
        let held = after.min(last);

        return Within {
            before: held,
            after: held,
            share: 0.0,
            apart: 0.0,
        };
    }

    let before = after - 1;
    let apart = seconds[after] - seconds[before];

    Within {
        before,
        after,
        share: (at - seconds[before]) / apart,
        apart,
    }
}

fn curved<T>(keys: [T; 4], share: f32, apart: f32) -> T
where
    T: Add<Output = T> + Sub<Output = T> + Mul<f32, Output = T>,
{
    let [from, leaving, to, arriving] = keys;
    let squared = share * share;
    let cubed = squared * share;

    from * (2.0 * cubed - 3.0 * squared + 1.0)
        + leaving * ((cubed - 2.0 * squared + share) * apart)
        + to * (3.0 * squared - 2.0 * cubed)
        + arriving * ((cubed - squared) * apart)
}

fn is_timed(between: Between, seconds: &[f32], keys: usize) -> bool {
    let wanted = match between {
        Between::Held | Between::Straight => Some(seconds.len()),
        Between::Curved => seconds.len().checked_mul(3),
    };

    !seconds.is_empty()
        && wanted == Some(keys)
        && seconds.iter().all(|key| key.is_finite())
        && seconds.is_sorted_by(|one, next| one < next)
}

fn read_between<T, K>(
    (between, seconds): (Between, &[f32]),
    keys: &[K],
    at: f32,
    of: impl Fn(&K) -> T,
    straight: impl Fn(T, T, f32) -> T,
) -> Option<T>
where
    T: Add<Output = T> + Sub<Output = T> + Mul<f32, Output = T> + Copy,
{
    let Within {
        before,
        after,
        share,
        apart,
    } = within(seconds, at);

    let key = |index: usize| keys.get(index).map(&of);

    match between {
        Between::Held => key(before),
        Between::Straight => Some(straight(key(before)?, key(after)?, share)),

        Between::Curved => Some(curved(
            [
                key(before * 3 + 1)?,
                key(before * 3 + 2)?,
                key(after * 3 + 1)?,
                key(after * 3)?,
            ],
            share,
            apart,
        )),
    }
}

impl Track {
    pub(crate) fn is_whole(&self, joints: usize) -> bool {
        let keys = match &self.keys {
            Keys::Places(keys) | Keys::Sizes(keys) => keys.len(),
            Keys::Turns(keys) => keys.len(),
        };

        (self.joint as usize) < joints && is_timed(self.between, &self.seconds, keys)
    }

    fn read<T, K>(
        &self,
        keys: &[K],
        at: f32,
        of: impl Fn(&K) -> T,
        straight: impl Fn(T, T, f32) -> T,
    ) -> Option<T>
    where
        T: Add<Output = T> + Sub<Output = T> + Mul<f32, Output = T> + Copy,
    {
        read_between((self.between, &self.seconds), keys, at, of, straight)
    }

    fn poses(&self, at: f32, stance: &mut Stance) {
        let threes = |keys: &[[f32; 3]]| {
            self.read(
                keys,
                at,
                |key| Vec3::from(*key),
                |from, to, share| from.lerp(to, share),
            )
        };

        match &self.keys {
            Keys::Places(keys) => stance.place = threes(keys).unwrap_or(stance.place),
            Keys::Sizes(keys) => stance.size = threes(keys).unwrap_or(stance.size),

            Keys::Turns(keys) => {
                let turned = self.read(
                    keys,
                    at,
                    |key| Vec4::from(*key),
                    |from, to, share| {
                        let [from, to] =
                            [from, to].map(|turn| Quat::from_vec4(turn.normalize_or(Vec4::W)));

                        Vec4::from(from.slerp(to, share))
                    },
                );

                if let Some(turned) = turned.and_then(Vec4::try_normalize) {
                    stance.turn = Quat::from_vec4(turned);
                }
            }
        }
    }
}

impl Rig {
    pub const fn is_empty(&self) -> bool {
        self.joints.is_empty()
    }

    pub fn clip_named(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|clip| clip.name == name)
    }

    pub fn joint_named(&self, name: &str) -> Option<usize> {
        self.joints.iter().position(|joint| joint.name == name)
    }

    pub fn bends(&self, skin: usize, stands: &[Affine3A]) -> Vec<[[f32; 4]; 3]> {
        self.skins.get(skin).map_or_else(Vec::new, |skin| {
            skin.joints
                .iter()
                .zip(&skin.into_the_joints)
                .map(|(joint, into)| {
                    let stand = stands
                        .get(*joint as usize)
                        .copied()
                        .unwrap_or(Affine3A::IDENTITY);

                    rows_of(&(stand * affine_of(into)))
                })
                .collect()
        })
    }

    pub fn pivots(&self, skin: usize) -> Vec<Vec3> {
        self.skins
            .get(skin)
            .into_iter()
            .flat_map(|skin| &skin.into_the_joints)
            .map(|into| affine_of(into).inverse().translation.into())
            .collect()
    }

    pub(crate) fn is_whole(&self) -> bool {
        let joints = self.joints.len();

        self.joints
            .iter()
            .enumerate()
            .all(|(index, joint)| joint.under.is_none_or(|under| (under as usize) < index))
            && self.skins.iter().all(|skin| {
                !skin.joints.is_empty()
                    && skin.joints.len() == skin.into_the_joints.len()
                    && skin.joints.iter().all(|joint| (*joint as usize) < joints)
            })
            && self
                .clips
                .iter()
                .flat_map(|clip| &clip.tracks)
                .all(|track| track.is_whole(joints))
            && self
                .morphs
                .iter()
                .all(|morph| (morph.joint as usize) < joints)
            && self
                .clips
                .iter()
                .flat_map(|clip| &clip.weighings)
                .all(|weighing| weighing.is_whole(self.morphs.len()))
            && self
                .clips
                .iter()
                .flat_map(|clip| &clip.turnings)
                .all(|turning| turning.is_whole(self.dials.len()))
            && self.pieces_are_whole()
            && self
                .clips
                .iter()
                .flat_map(|clip| &clip.swappings)
                .all(|swapping| swapping.is_whole(&self.pieces))
    }

    pub(crate) fn write(&self, writer: &mut Writer) {
        writer.each(&self.joints, |writer, joint| {
            writer.bytes(joint.name.as_bytes());
            writer.maybe(joint.under.as_ref(), |writer, under| writer.number(*under));
            writer.floats(joint.rows.as_flattened());
        });
        writer.each(&self.skins, |writer, skin| {
            writer.numbers(&skin.joints);
            writer.each(&skin.into_the_joints, |writer, rows| {
                writer.floats(rows.as_flattened());
            });
        });
        writer.each(&self.clips, |writer, clip| {
            writer.bytes(clip.name.as_bytes());
            writer.floats(&[clip.seconds]);
            writer.each(&clip.tracks, write_track);
        });
    }

    pub(crate) fn read(reader: &mut Reader<'_>) -> Result<Self> {
        Ok(Self {
            joints: reader.each(|reader| {
                Ok(Joint {
                    name: read_name(reader)?,
                    under: reader.maybe(Reader::number)?,
                    rows: read_rows(reader)?,
                })
            })?,
            skins: reader.each(|reader| {
                Ok(Skin {
                    joints: reader.numbers()?,
                    into_the_joints: reader.each(read_rows)?,
                })
            })?,
            clips: reader.each(|reader| {
                Ok(Clip {
                    name: read_name(reader)?,
                    seconds: reader.float()?,
                    tracks: reader.each(read_track)?,
                    weighings: Vec::new(),
                    turnings: Vec::new(),
                    swappings: Vec::new(),
                })
            })?,
            morphs: Vec::new(),
            dials: Vec::new(),
            skulls: Vec::new(),
            pieces: Vec::new(),
        })
    }
}

pub fn read_name(reader: &mut Reader<'_>) -> Result<String> {
    let name = reader.bytes()?;

    if name.len() > LONGEST_NAME {
        return Err(reader.unreadable());
    }

    str::from_utf8(name)
        .map(str::to_owned)
        .map_err(|_| reader.unreadable())
}

pub fn name_short_enough_to_keep(name: &str) -> String {
    name[..name.floor_char_boundary(LONGEST_NAME)].to_owned()
}

pub fn read_rows(reader: &mut Reader<'_>) -> Result<[[f32; 4]; 3]> {
    Ok([reader.floats()?, reader.floats()?, reader.floats()?])
}

impl Between {
    const fn number(self) -> u8 {
        match self {
            Self::Held => 0,
            Self::Straight => 1,
            Self::Curved => 2,
        }
    }
}

fn read_how_between(reader: &mut Reader<'_>) -> Result<Between> {
    match reader.byte()? {
        0 => Ok(Between::Held),
        1 => Ok(Between::Straight),
        2 => Ok(Between::Curved),
        _ => Err(reader.unreadable()),
    }
}

fn write_track(writer: &mut Writer, track: &Track) {
    writer.number(track.joint);
    writer.byte(track.between.number());
    writer.each(&track.seconds, |writer, key| writer.floats(&[*key]));

    match &track.keys {
        Keys::Places(keys) => {
            writer.byte(0);
            writer.each(keys, |writer, key| writer.floats(key));
        }

        Keys::Turns(keys) => {
            writer.byte(1);
            writer.each(keys, |writer, key| writer.floats(key));
        }

        Keys::Sizes(keys) => {
            writer.byte(2);
            writer.each(keys, |writer, key| writer.floats(key));
        }
    }
}

fn read_track(reader: &mut Reader<'_>) -> Result<Track> {
    Ok(Track {
        joint: reader.number()?,
        between: read_how_between(reader)?,
        seconds: reader.each(Reader::float)?,
        keys: match reader.byte()? {
            0 => Keys::Places(reader.each(Reader::floats)?),
            1 => Keys::Turns(reader.each(Reader::floats)?),
            2 => Keys::Sizes(reader.each(Reader::floats)?),
            _ => return Err(reader.unreadable()),
        },
    })
}

#[cfg(test)]
mod tests;
