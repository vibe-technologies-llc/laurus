use std::sync::Arc;

use glam::{Affine3A, DVec3, Mat3, Quat, Vec3};
use laurus_asset::{Led, Rig, Stance};
use laurus_runtime::Stage;
use laurus_scene::{Channel, MadeClip, Standing};

use super::{Beneath, Clipping, keying::keys_a_stance, thousandths};
use crate::{bench::Bench, handles::Change};

const POSES: &str = "pose a joint";
const MIRRORS_A_POSE: &str = "mirror a pose";
const TOO_LITTLE_TO_KEY: f32 = 1e-4;
const TOO_LITTLE_TURNED: f32 = 1e-6;

pub struct Posed {
    rig: Arc<Rig>,
    joint: usize,
    led: Led,
    stands: Vec<Affine3A>,
    beneath: Beneath,
    standing: Standing,
    shown: Affine3A,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub joint: String,
    pub channel: Channel,
    pub stance: Stance,
}

fn is_near(channel: Channel, one: &Stance, other: &Stance) -> bool {
    match channel {
        Channel::Turn => 1.0 - one.turn.dot(other.turn).abs() < TOO_LITTLE_TURNED,
        Channel::Place => one.place.abs_diff_eq(other.place, TOO_LITTLE_TO_KEY),
        Channel::Size => one.size.abs_diff_eq(other.size, TOO_LITTLE_TO_KEY),
    }
}

impl Clipping {
    pub const fn poses(&self) -> bool {
        (self.is_shown || self.was_shown)
            && self.stands
            && !self.plays
            && self.of.is_some()
            && self.opened.is_some()
    }
}

impl Posed {
    pub fn of(bench: &Bench, stage: &Stage) -> Option<Self> {
        let clipping = &bench.clipping;

        if !clipping.poses() {
            return None;
        }

        let of = clipping.of.as_ref()?;
        let (_, clip) = bench.clip_opened()?;
        let clips = stage.clips_of(&clipping.model)?;
        let laid = clips.laid(&clipping.opened.as_ref()?.clip)?.as_ref().ok()?;

        let rig = Arc::clone(clips.as_it_came());
        let joint = rig.joint_named(clipping.joint.as_deref()?)?;

        let led = rig.led(joint, &rig.sides(&clip.pairs));

        let stands = rig.stands_by(&rig.stances_in(&laid.clip, clipping.at as f32));
        let shown = *stage.joints_of(of)?.get(joint)? * stands[joint].inverse();

        Some(Self {
            beneath: Beneath::of(clips, &clip)?,
            standing: stage.standing_of(of)?,
            rig,
            joint,
            led,
            stands,
            shown,
        })
    }

    pub fn standing(&self) -> Standing {
        let shown = self.shown * self.stands[self.joint];
        let turned = self.standing.turned * Mat3::from(shown.matrix3);

        Standing {
            at: self.at_in_the_world(shown.translation.into()),
            turned: Mat3::from_quat(Quat::from_mat3(&Mat3::from_cols(
                turned.x_axis.normalize_or(Vec3::X),
                turned.y_axis.normalize_or(Vec3::Y),
                turned.z_axis.normalize_or(Vec3::Z),
            ))),
        }
    }

    fn at_in_the_world(&self, at: Vec3) -> DVec3 {
        self.standing.at + (self.standing.turned * at).as_dvec3()
    }

    fn in_the_clip(&self, by: Vec3) -> Vec3 {
        let in_the_model = self.standing.turned.inverse() * by;

        self.shown.inverse().transform_vector3(in_the_model)
    }

    fn turned_in_the_clip(&self, turn: Quat) -> Quat {
        let (axis, radians) = turn.to_axis_angle();

        self.in_the_clip(axis)
            .try_normalize()
            .map_or(Quat::IDENTITY, |axis| Quat::from_axis_angle(axis, radians))
    }

    fn kept(&self, stands: &[Affine3A], joints: &[(usize, Channel)]) -> Vec<Kept> {
        let stances = self.rig.stances_by(stands);

        joints
            .iter()
            .map(|(joint, channel)| Kept {
                joint: self.rig.joints[*joint].name.clone(),
                channel: *channel,
                stance: stances[*joint],
            })
            .collect()
    }

    pub fn changed_by(&self, change: Change) -> Vec<Kept> {
        let mut stands = self.stands.clone();
        let own = self.joint;

        match change {
            Change::Moved(by) => {
                let at = Vec3::from(stands[own].translation);

                self.rig.leads(
                    &mut stands,
                    (own, self.led),
                    at + self.in_the_clip(by.as_vec3()),
                );

                match self.led {
                    Led::Moves => self.kept(&stands, &[(own, Channel::Place)]),
                    Led::Swings { above } => self.kept(&stands, &[(above, Channel::Turn)]),
                    Led::Bends { top, middle } => self.kept(
                        &stands,
                        &[top, middle, own].map(|joint| (joint, Channel::Turn)),
                    ),
                }
            }

            Change::Turned(turn) => {
                self.rig
                    .turns(&mut stands, own, self.turned_in_the_clip(turn));

                self.kept(&stands, &[(own, Channel::Turn)])
            }

            Change::Scaled(times) => {
                let mut kept = self.kept(&stands, &[(own, Channel::Size)]);

                for kept in &mut kept {
                    kept.stance.size *= times;
                }

                kept
            }
        }
    }

    fn is_below(&self, mut joint: usize) -> bool {
        while joint != self.joint {
            match self.rig.joints[joint].under {
                Some(under) => joint = under as usize,
                None => return false,
            }
        }

        true
    }

    pub fn mirrored(&self, clip: &MadeClip, at: u32) -> Vec<Kept> {
        let reflections = self.rig.reflections(&self.rig.sides(&clip.pairs));
        let stances = self.rig.stances_by(&self.stands);

        (0..self.rig.joints.len())
            .filter(|joint| self.is_below(*joint))
            .flat_map(|joint| {
                let reflected = &reflections[joint];
                let stance = Stance {
                    place: reflected.place(stances[joint].place),
                    turn: reflected.turn(stances[joint].turn),
                    size: stances[joint].size,
                };
                let was = stances[reflected.to];
                let named = &self.rig.joints[reflected.to].name;

                let is_keyed = |channel: Channel| {
                    clip.joints.get(named).is_some_and(|keyed| {
                        keyed
                            .keys(channel)
                            .iter()
                            .any(|key| thousandths(key.at) == at)
                    })
                };

                Channel::ALL
                    .into_iter()
                    .filter(|channel| is_keyed(*channel) || !is_near(*channel, &stance, &was))
                    .map(|channel| Kept {
                        joint: named.clone(),
                        channel,
                        stance,
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

impl Bench {
    pub fn poses(&mut self, posed: &Posed, change: Change) {
        let at = self.clipping.at;
        let kept = posed.changed_by(change);

        self.changes_the_clip_by_hand(POSES, |clip| {
            for kept in &kept {
                keys_a_stance(clip, kept, at, &posed.beneath);
            }
        });
    }

    pub fn keeps_the_posed_still(&self) -> bool {
        self.clipping
            .of
            .as_ref()
            .is_some_and(|id| self.stays_where_it_is(id))
    }

    pub fn mirrors_the_pose(&mut self, stage: &Stage) {
        if self.keeps_the_posed_still() {
            return;
        }

        let Some((posed, (_, clip))) = Posed::of(self, stage).zip(self.clip_opened()) else {
            return;
        };
        let at = self.clipping.at;

        let kept = posed.mirrored(&clip, thousandths(at));

        self.changes_the_clip(MIRRORS_A_POSE, |clip| {
            for kept in &kept {
                keys_a_stance(clip, kept, at, &posed.beneath);
            }
        });
    }
}
