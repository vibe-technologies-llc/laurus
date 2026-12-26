mod run;
mod sides;

use std::collections::BTreeMap;

use glam::{Quat, Vec3, Vec4};

pub use self::sides::BothSides;
use self::{run::Run, sides::Across};
use super::{
    Between, Clip, Keys, Rig, Track, Weighing, affine_of,
    posing::{Stance, turn},
};

const LEAST_TO_JOIN: f32 = 1e-7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub begins: f32,
    pub ends: f32,
    pub pace: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LaidKeys {
    pub joint: usize,
    pub adds: bool,
    pub seconds: Vec<f32>,
    pub keys: Keys,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Channel {
    Place,
    Turn,
    Size,
}

impl Channel {
    const fn of(keys: &Keys) -> Self {
        match keys {
            Keys::Places(_) => Self::Place,
            Keys::Turns(_) => Self::Turn,
            Keys::Sizes(_) => Self::Size,
        }
    }

    fn at_rest(self, rest: Stance) -> Vec4 {
        match self {
            Self::Place => rest.place.extend(0.0),
            Self::Turn => Vec4::from(rest.turn),
            Self::Size => rest.size.extend(0.0),
        }
    }

    fn with(self, base: Vec4, layer: Vec4) -> Vec4 {
        match self {
            Self::Place => base + layer,
            Self::Turn => (quaternion(base) * quaternion(layer)).normalize().into(),
            Self::Size => base * layer,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reflection {
    pub to: usize,
    across: Across,
    above: Quat,
    into: Quat,
    before: Quat,
    after: Quat,
    was: Vec3,
    is: Vec3,
}

impl Reflection {
    pub fn turn(&self, turned: Quat) -> Quat {
        self.before * self.across.turn(turned) * self.after
    }

    pub fn place(&self, place: Vec3) -> Vec3 {
        self.is + self.along(place - self.was)
    }

    fn along(&self, along: Vec3) -> Vec3 {
        self.into * self.across.along(self.above * along)
    }
}

impl Stretch {
    fn is_all_of(self, clip: &Clip) -> bool {
        self.begins <= 0.0 && self.ends >= clip.seconds && self.pace.total_cmp(&1.0).is_eq()
    }

    fn lasts(self) -> f32 {
        ((self.ends - self.begins) / self.pace).max(0.0)
    }
}

fn quaternion(turned: Vec4) -> Quat {
    Quat::from_vec4(turned.normalize_or(Vec4::W))
}

fn nearer(turned: Vec4, to: Vec4) -> Vec4 {
    if turned.dot(to) < 0.0 {
        -turned
    } else {
        turned
    }
}

fn turned_about(turned: Quat, upright: Vec3) -> Quat {
    let along = upright * Vec3::new(turned.x, turned.y, turned.z).dot(upright);

    Vec4::from((along, turned.w))
        .try_normalize()
        .map_or(Quat::IDENTITY, Quat::from_vec4)
}

impl Clip {
    #[must_use]
    pub fn at_rest(name: &str, seconds: f32) -> Self {
        Self {
            name: name.to_owned(),
            seconds,
            tracks: Vec::new(),
            weighings: Vec::new(),
            turnings: Vec::new(),
            swappings: Vec::new(),
        }
    }

    #[must_use]
    pub fn stretched(&self, to: Stretch) -> Self {
        if to.is_all_of(self) {
            return self.clone();
        }

        let weighed = |weighings: &[Weighing]| {
            weighings
                .iter()
                .map(|weighing| {
                    Run::of_weights(weighing)
                        .stretched(to)
                        .into_weighing(weighing.morph)
                })
                .collect()
        };

        Self {
            name: self.name.clone(),
            seconds: to.lasts(),
            tracks: self
                .tracks
                .iter()
                .map(|track| Run::of(track).stretched(to).into_track(track.joint))
                .collect(),
            weighings: weighed(&self.weighings),
            turnings: weighed(&self.turnings),
            swappings: self
                .swappings
                .iter()
                .map(|swapping| swapping.stretched(to))
                .collect(),
        }
    }

    #[must_use]
    pub(crate) fn thinned_to(self, clips_a_second: u32) -> Self {
        let weighed = |weighings: Vec<Weighing>| {
            weighings
                .into_iter()
                .map(|weighing| {
                    Run::of_weights(&weighing)
                        .thinned_to(clips_a_second)
                        .into_weighing(weighing.morph)
                        .thinned()
                })
                .collect()
        };

        Self {
            tracks: self
                .tracks
                .into_iter()
                .map(|track| {
                    Run::of(&track)
                        .thinned_to(clips_a_second)
                        .into_track(track.joint)
                })
                .collect(),
            weighings: weighed(self.weighings),
            turnings: weighed(self.turnings),
            ..self
        }
    }

    fn track_of(&self, joint: usize, channel: Channel) -> Option<&Track> {
        self.tracks
            .iter()
            .rfind(|track| track.joint as usize == joint && Channel::of(&track.keys) == channel)
    }
}

impl Rig {
    pub fn is_built_as(&self, other: &Self) -> bool {
        self.joints == other.joints
            && self.skins == other.skins
            && self.morphs == other.morphs
            && self.dials == other.dials
            && self.pieces == other.pieces
    }

    pub fn holds(&self, clip: &Clip) -> bool {
        clip.seconds.is_finite()
            && clip.seconds >= 0.0
            && clip
                .tracks
                .iter()
                .all(|track| track.is_whole(self.joints.len()) && Run::of(track).is_finite())
            && clip
                .weighings
                .iter()
                .all(|weighing| weighing.is_whole(self.morphs.len()))
            && clip
                .turnings
                .iter()
                .all(|turning| turning.is_whole(self.dials.len()))
            && clip
                .swappings
                .iter()
                .all(|swapping| swapping.is_whole(&self.pieces))
    }

    pub fn sides(&self, said: &BTreeMap<String, String>) -> BothSides {
        BothSides::of(self, said)
    }

    pub fn reflections(&self, sides: &BothSides) -> Vec<Reflection> {
        let own_rest = self.rest();
        let rest = self.hung_together(own_rest.iter().copied());

        let turned_above = |joint: usize| {
            self.joints[joint]
                .under
                .map_or(Quat::IDENTITY, |under| turn(&rest[under as usize]))
        };
        let across = sides.across;

        (0..self.joints.len())
            .map(|from| {
                let to = sides.joint(from);
                let above = turned_above(from);
                let into = turned_above(to).inverse();
                let [was, is] = [from, to].map(|joint| own_rest[joint].translation.into());

                Reflection {
                    to,
                    across,
                    above,
                    into,
                    before: into * across.turn(above),
                    after: across.turn(turn(&rest[from])).inverse() * turn(&rest[to]),
                    was,
                    is,
                }
            })
            .collect()
    }

    #[must_use]
    pub fn mirrored(&self, clip: &Clip, sides: &BothSides) -> Clip {
        let reflections = self.reflections(sides);

        let tracks = clip
            .tracks
            .iter()
            .map(|track| {
                let reflected = &reflections[track.joint as usize];
                let run = Run::of(track);

                let turn = |turned: Vec4| reflected.turn(Quat::from_vec4(turned)).into();
                let place = |place: Vec4| reflected.place(place.truncate()).extend(0.0);
                let along = |along: Vec4| reflected.along(along.truncate()).extend(0.0);

                let mirrored = match track.keys {
                    Keys::Turns(_) => run.each(turn, turn),
                    Keys::Places(_) => run.each(place, along),
                    Keys::Sizes(_) => run,
                };

                mirrored.into_track(reflected.to as u32)
            })
            .collect();

        Clip {
            name: clip.name.clone(),
            seconds: clip.seconds,
            tracks,
            weighings: clip
                .weighings
                .iter()
                .map(|weighing| Weighing {
                    morph: sides.morph(weighing.morph as usize) as u32,
                    ..weighing.clone()
                })
                .collect(),
            turnings: clip.turnings.clone(),
            swappings: self.swappings_on_the_other_side(clip, sides),
        }
    }

    #[must_use]
    pub fn joined(&self, clip: &Clip, over: f32, travels: Option<usize>, apart: f32) -> Clip {
        let over = over.min(clip.seconds);

        if over <= 0.0 {
            return clip.clone();
        }

        let upright_in = |joint: usize| {
            let above = self.joints[joint]
                .under
                .and_then(|under| self.where_at_rest(under as usize));

            above.map_or(Vec3::Y, |above| turn(&above).inverse() * Vec3::Y)
        };

        let joins = |run: Run, target: &dyn Fn([Vec4; 2]) -> Vec4| {
            let ends = [run.at(0.0), run.at(clip.seconds)];
            let target = target(ends);

            let target = if run.is_turned() {
                nearer(target, ends[1])
            } else {
                target
            };

            if (target - ends[1]).abs().max_element() <= LEAST_TO_JOIN {
                run
            } else {
                run.led_to(target, clip.seconds, over, apart)
            }
        };
        let as_it_began = |[first, _]: [Vec4; 2]| first;

        let joined = |weighings: &[Weighing]| {
            weighings
                .iter()
                .map(|weighing| {
                    joins(Run::of_weights(weighing), &as_it_began).into_weighing(weighing.morph)
                })
                .collect()
        };

        Clip {
            name: clip.name.clone(),
            seconds: clip.seconds,
            tracks: clip
                .tracks
                .iter()
                .map(|track| {
                    let joint = track.joint as usize;
                    let run = Run::of(track);

                    let joined = match &track.keys {
                        Keys::Places(_) if travels == Some(joint) => {
                            let upright = upright_in(joint);

                            joins(run, &|[first, last]| {
                                let lacks = (first - last).truncate().dot(upright);

                                last + (upright * lacks).extend(0.0)
                            })
                        }

                        Keys::Turns(_) if travels == Some(joint) => {
                            let upright = upright_in(joint);

                            joins(run, &|[first, last]| {
                                let [first, last] = [first, last].map(quaternion);

                                let gone = turned_about(last * first.inverse(), upright);

                                (gone * first).normalize().into()
                            })
                        }

                        _ => joins(run, &as_it_began),
                    };

                    joined.into_track(track.joint)
                })
                .collect(),
            weighings: joined(&clip.weighings),
            turnings: joined(&clip.turnings),
            swappings: clip.swappings.clone(),
        }
    }

    pub fn lays_keys_over(&self, clip: &mut Clip, laid: LaidKeys, apart: f32) {
        let channel = Channel::of(&laid.keys);
        let layer = Run::of(&Track {
            joint: laid.joint as u32,
            between: Between::Straight,
            seconds: laid.seconds,
            keys: laid.keys,
        });

        let whole = if laid.adds {
            let base = clip.track_of(laid.joint, channel).map_or_else(
                || {
                    let rest = Stance::of(&affine_of(&self.joints[laid.joint].rows));

                    layer.holding(channel.at_rest(rest))
                },
                Run::of,
            );

            base.with(&layer, (clip.seconds, apart), |base, layer| {
                channel.with(base, layer)
            })
        } else {
            layer
        };

        clip.tracks.retain(|track| {
            track.joint as usize != laid.joint || Channel::of(&track.keys) != channel
        });
        clip.tracks.push(whole.into_track(laid.joint as u32));
    }

    #[must_use]
    pub fn with_clips(&self, made: impl IntoIterator<Item = Clip>) -> Self {
        let mut rig = self.clone();

        for clip in made {
            rig.takes_a_clip(clip);
        }

        rig
    }

    pub fn takes_a_clip(&mut self, clip: Clip) {
        match self.clip_named(&clip.name) {
            Some(held) => self.clips[held] = clip,
            None => self.clips.push(clip),
        }
    }
}

#[cfg(test)]
mod tests;
