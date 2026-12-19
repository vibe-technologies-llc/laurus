use std::ops::{Add, Mul, Sub};

use glam::{Affine3A, Mat4, Quat, Vec3, Vec4};

use crate::{
    error::Result,
    packed::{Reader, Writer},
};

const LONGEST_NAME: usize = 1 << 12;
const FLATTEST: f32 = 1e-12;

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
}

#[derive(Clone, Copy)]
struct Stance {
    place: Vec3,
    turn: Quat,
    size: Vec3,
}

#[derive(Clone, Copy)]
struct Blended {
    place: Vec3,
    turn: Vec4,
    size: Vec3,
    share: f32,
}

#[derive(Clone, Copy)]
struct Within {
    before: usize,
    after: usize,
    share: f32,
    apart: f32,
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

impl Stance {
    fn of(transform: &Affine3A) -> Self {
        let (size, turn, place) = transform.to_scale_rotation_translation();

        Self {
            place,
            turn: if turn.is_finite() {
                turn
            } else {
                Quat::IDENTITY
            },
            size,
        }
    }
}

impl Blended {
    const NOTHING: Self = Self {
        place: Vec3::ZERO,
        turn: Vec4::ZERO,
        size: Vec3::ZERO,
        share: 0.0,
    };

    fn with(self, stance: Stance, share: f32) -> Self {
        let turn = Vec4::from(stance.turn);
        let nearer = if self.turn.dot(turn) < 0.0 {
            -turn
        } else {
            turn
        };

        Self {
            place: self.place + stance.place * share,
            turn: self.turn + nearer * share,
            size: self.size + stance.size * share,
            share: self.share + share,
        }
    }

    fn transform(self) -> Affine3A {
        let turn = if self.turn.length_squared() > FLATTEST {
            Quat::from_vec4(self.turn.normalize())
        } else {
            Quat::IDENTITY
        };

        Affine3A::from_scale_rotation_translation(self.size, turn, self.place)
    }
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

impl Track {
    pub(crate) fn is_whole(&self, joints: usize) -> bool {
        let keys = match &self.keys {
            Keys::Places(keys) | Keys::Sizes(keys) => keys.len(),
            Keys::Turns(keys) => keys.len(),
        };
        let wanted = match self.between {
            Between::Held | Between::Straight => Some(self.seconds.len()),
            Between::Curved => self.seconds.len().checked_mul(3),
        };

        (self.joint as usize) < joints
            && !self.seconds.is_empty()
            && wanted == Some(keys)
            && self.seconds.iter().all(|key| key.is_finite())
            && self.seconds.is_sorted_by(|one, next| one < next)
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
        let Within {
            before,
            after,
            share,
            apart,
        } = within(&self.seconds, at);

        let key = |index: usize| keys.get(index).map(&of);

        match self.between {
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

    pub fn stands(&self, playing: &[Playing]) -> Vec<Affine3A> {
        let whole: f32 = playing.iter().map(|one| one.share.max(0.0)).sum();
        let most = whole.max(1.0);
        let rest: Vec<Affine3A> = self
            .joints
            .iter()
            .map(|joint| affine_of(&joint.rows))
            .collect();
        let mut moved = vec![false; rest.len()];

        let played: Vec<(Vec<Option<Stance>>, f32)> = playing
            .iter()
            .filter(|one| one.share > 0.0)
            .filter_map(|one| {
                let clip = self.clips.get(one.clip)?;
                let mut stances = vec![None; rest.len()];

                for track in &clip.tracks {
                    let joint = track.joint as usize;
                    let stance = stances[joint].get_or_insert_with(|| Stance::of(&rest[joint]));

                    track.poses(one.seconds, stance);
                    moved[joint] = true;
                }

                Some((stances, one.share / most))
            })
            .collect();
        let mut stand: Vec<Affine3A> = Vec::with_capacity(rest.len());

        for (index, joint) in self.joints.iter().enumerate() {
            let own = if moved[index] {
                let at_rest = Stance::of(&rest[index]);
                let blended = played
                    .iter()
                    .fold(Blended::NOTHING, |blended, (stances, share)| {
                        blended.with(stances[index].unwrap_or(at_rest), *share)
                    });
                let left = 1.0 - blended.share;

                if left > 0.0 {
                    blended.with(at_rest, left).transform()
                } else {
                    blended.transform()
                }
            } else {
                rest[index]
            };
            let above = joint
                .under
                .and_then(|under| stand.get(under as usize))
                .copied()
                .unwrap_or(Affine3A::IDENTITY);

            stand.push(above * own);
        }

        stand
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
                })
            })?,
        })
    }
}

pub fn read_name(reader: &mut Reader<'_>) -> Result<String> {
    let name = reader.bytes()?;

    if name.len() > LONGEST_NAME {
        return Err(reader.unreadable());
    }

    Ok(String::from_utf8_lossy(name).into_owned())
}

pub fn read_rows(reader: &mut Reader<'_>) -> Result<[[f32; 4]; 3]> {
    Ok([reader.floats()?, reader.floats()?, reader.floats()?])
}

fn write_track(writer: &mut Writer, track: &Track) {
    writer.number(track.joint);
    writer.byte(match track.between {
        Between::Held => 0,
        Between::Straight => 1,
        Between::Curved => 2,
    });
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
        between: match reader.byte()? {
            0 => Between::Held,
            1 => Between::Straight,
            2 => Between::Curved,
            _ => return Err(reader.unreadable()),
        },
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
