use std::{sync::Arc, time::Duration};

use bevy_ecs::{
    change_detection::{DetectChangesMut, Mut},
    component::Component,
    entity::Entity,
};
use glam::{Affine3A, Quat, Vec3};
use laurus_asset::{Above, Gone, Playing, Rig};
use laurus_render::Pose;

use super::{
    footing::{Footing, Treading},
    parts::{Gait, Motion},
};

const MOST_BLENDED: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Passage {
    pub clip: String,
    pub from: f32,
    pub by: f32,
    pub lasts: f32,
    pub loops: bool,
    pub has_just_begun: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Went {
    from: f32,
    by: f32,
}

#[derive(Clone, Debug, PartialEq)]
struct Layer {
    clip: String,
    spread: Vec<(usize, f32)>,
    lasts: f32,
    seconds: f32,
    pace: f32,
    loops: bool,
    share: f32,
    went: Went,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct LaidOver {
    pub playing: Vec<Playing>,
    pub joint: Option<usize>,
    pub adds: bool,
    pub share: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Bend {
    Sees {
        by: Entity,
        joint: usize,
        ahead: Vec3,
        at: Vec3,
        most: f32,
        share: f32,
        eases_by: f32,
    },
    Reaches {
        joint: usize,
        at: Vec3,
        turned: Option<Quat>,
        share: f32,
    },
}

#[derive(Debug)]
pub(super) struct Trodden {
    pub clip: Vec<Affine3A>,
    pub treading: Option<Treading>,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Passing {
    By(Duration),
    Still { at: Option<f32> },
}

#[derive(Debug, Default, Component)]
#[component(summary_tick)]
pub struct Posture {
    file: String,
    rig: Arc<Rig>,
    moves: Arc<Rig>,
    layers: Vec<Layer>,
    over: Vec<LaidOver>,
    seen: Vec<(Entity, Quat)>,
    left_at: f32,
    carries: Option<usize>,
    stands: Vec<Affine3A>,
    poses: Vec<Pose>,
    is_trodden: bool,
    pub(super) footing: Footing,
    pub(super) passage: Option<Passage>,
}

fn gone_on(seconds: f32, by: f32, lasts: f32, loops: bool) -> (f32, bool) {
    let on = seconds + by;

    if loops && lasts > 0.0 {
        return (on.rem_euclid(lasts).min(lasts), false);
    }

    let has_ended = (by > 0.0 && on >= lasts) || (by < 0.0 && on <= 0.0);

    (on.clamp(0.0, lasts), has_ended)
}

fn shares_of(gaits: &[(usize, [f32; 2])], at: [f32; 2]) -> Vec<(usize, f32)> {
    let less = |one: [f32; 2], other: [f32; 2]| [one[0] - other[0], one[1] - other[1]];
    let dot = |one: [f32; 2], other: [f32; 2]| one[0] * other[0] + one[1] * other[1];

    let mut shares: Vec<(usize, f32)> = gaits
        .iter()
        .map(|(clip, stands)| {
            let share = gaits
                .iter()
                .filter_map(|(_, other)| {
                    let toward = less(*other, *stands);
                    let far = dot(toward, toward);

                    (far > 0.0).then(|| 1.0 - dot(less(at, *stands), toward) / far)
                })
                .fold(1.0, f32::min);

            (*clip, share.max(0.0))
        })
        .collect();

    let whole: f32 = shares.iter().map(|(_, share)| share).sum();

    for (_, share) in &mut shares {
        *share /= whole.max(f32::MIN_POSITIVE);
    }

    shares.retain(|(_, share)| *share > 0.0);

    shares
}

impl Passage {
    pub fn comes_by(&self, moment: f32) -> bool {
        if moment > self.lasts {
            return false;
        }

        if self.has_just_begun && moment.total_cmp(&self.from).is_eq() {
            return true;
        }

        let far = self.by.abs();
        let ahead = if self.by < 0.0 {
            self.from - moment
        } else {
            moment - self.from
        };

        if ahead > 0.0 {
            return ahead <= far;
        }

        self.loops && self.lasts > 0.0 && far > 0.0 && ahead + self.lasts <= far
    }
}

impl Layer {
    fn of(motion: &Motion, spread: Vec<(usize, f32)>, rig: &Rig) -> Self {
        let lasts = spread
            .iter()
            .map(|(clip, share)| rig.clips[*clip].seconds * share)
            .sum();

        Self {
            clip: motion.clip.clone(),
            spread,
            lasts,
            seconds: motion.seconds,
            pace: motion.pace,
            loops: motion.loops,
            share: 1.0,
            went: Went::default(),
        }
    }

    fn in_a_clip(&self, rig: &Rig, clip: usize, seconds: f32) -> f32 {
        if self.lasts > 0.0 {
            seconds / self.lasts * rig.clips[clip].seconds
        } else {
            0.0
        }
    }

    fn goes(&mut self, passed: f32) -> bool {
        let (seconds, has_ended) =
            gone_on(self.seconds, self.pace * passed, self.lasts, self.loops);

        self.went = Went {
            from: self.seconds,
            by: if self.loops {
                self.pace * passed
            } else {
                seconds - self.seconds
            },
        };
        self.seconds = seconds;

        has_ended
    }
}

impl Posture {
    pub(super) fn of(file: &str, rig: &Arc<Rig>) -> Self {
        Self {
            file: file.to_owned(),
            rig: Arc::clone(rig),
            moves: Arc::clone(rig),
            ..Self::default()
        }
    }

    pub fn is_of(&self, file: &str, rig: &Arc<Rig>) -> bool {
        self.file == file && Arc::ptr_eq(&self.rig, rig)
    }

    pub(super) fn plays_clips_of(&mut self, moves: &Arc<Rig>) {
        if !Arc::ptr_eq(&self.moves, moves) {
            self.moves = Arc::clone(moves);
        }
    }

    pub(super) fn plays_its_own_clips(&mut self) {
        let own = Arc::clone(&self.rig);

        self.plays_clips_of(&own);
    }

    pub(super) fn rig(&self) -> &Rig {
        &self.rig
    }

    pub(super) fn own(&self) -> (&str, &Arc<Rig>) {
        (&self.file, &self.rig)
    }

    fn spread(&self, motion: &Motion, gaits: &[Gait]) -> Vec<(usize, f32)> {
        let known: Vec<(usize, [f32; 2])> = gaits
            .iter()
            .filter(|gait| !gait.of.is_empty() && gait.of == motion.clip)
            .filter_map(|gait| {
                let clip = self.moves.clip_named(&gait.clip)?;

                Some((clip, [gait.along, gait.across]))
            })
            .collect();

        if known.is_empty() {
            return self
                .moves
                .clip_named(&motion.clip)
                .map(|clip| (clip, 1.0))
                .into_iter()
                .collect();
        }

        shares_of(&known, [motion.along, motion.across])
    }

    fn takes_up(&mut self, motion: &mut Motion, mut layer: Layer) {
        if !motion.clip.is_empty() && layer.spread.is_empty() {
            let there_are: Vec<&str> = self
                .moves
                .clips
                .iter()
                .map(|clip| clip.name.as_str())
                .collect();

            tracing::warn!(clip = motion.clip, ?there_are, "a model has no such clip");
        }

        let begins_anew =
            !self.layers.is_empty() && motion.seconds.total_cmp(&self.left_at).is_eq();

        if begins_anew {
            motion.seconds = if motion.pace < 0.0 { layer.lasts } else { 0.0 };
            layer.seconds = motion.seconds;
        }

        let is_sudden = self.layers.is_empty() || motion.blends_over <= 0.0;

        layer.share = if is_sudden { 1.0 } else { 0.0 };
        self.layers.push(layer);

        let past_the_most = self.layers.len().saturating_sub(MOST_BLENDED);

        self.layers.drain(..past_the_most);
    }

    fn goes_on(&mut self, motion: &mut Motion, passed: f32, gaits: &[Gait]) {
        let moves = Arc::clone(&self.moves);
        let mut layer = Layer::of(motion, self.spread(motion, gaits), &moves);
        let has_just_begun = self
            .layers
            .last()
            .is_none_or(|last| last.clip != motion.clip);

        if has_just_begun {
            self.takes_up(motion, layer);
        } else if let Some(top) = self.layers.last_mut() {
            let goes_on_untouched = motion.seconds.total_cmp(&self.left_at).is_eq();

            if goes_on_untouched && top.lasts > 0.0 {
                layer.seconds = motion.seconds * layer.lasts / top.lasts;
            }

            layer.share = top.share;
            *top = layer;
        }

        let under = self.layers.len().saturating_sub(1);

        for layer in &mut self.layers[..under] {
            layer.goes(passed);
        }

        self.passage = None;

        let Some(top) = self.layers.last_mut() else {
            return;
        };

        if motion.plays && !top.spread.is_empty() {
            let has_ended = top.goes(passed);
            let foremost = top
                .spread
                .iter()
                .max_by(|(_, one), (_, other)| one.total_cmp(other));

            self.passage = foremost.map(|(clip, _)| Passage {
                clip: moves.clips[*clip].name.clone(),
                from: top.in_a_clip(&moves, *clip, top.went.from),
                by: top.in_a_clip(&moves, *clip, motion.pace * passed),
                lasts: moves.clips[*clip].seconds,
                loops: motion.loops,
                has_just_begun,
            });
            motion.plays = !has_ended;

            if has_ended && !motion.next.is_empty() {
                motion.clip = std::mem::take(&mut motion.next);
                motion.loops = true;
                motion.plays = true;
            }
        }

        motion.seconds = top.seconds;
        top.share = if motion.blends_over > 0.0 {
            (top.share + passed / motion.blends_over).min(1.0)
        } else {
            1.0
        };

        if top.share >= 1.0 {
            self.layers.drain(..under);
        }

        self.left_at = motion.seconds;
    }

    fn holds_still(&mut self, motion: &Motion, at: Option<f32>, gaits: &[Gait]) {
        let spread = self.spread(motion, gaits);
        let held = Layer {
            seconds: at.unwrap_or(motion.seconds),
            ..Layer::of(motion, spread, &self.moves)
        };

        self.passage = None;
        self.layers = vec![held];
        self.left_at = motion.seconds;
    }

    pub(super) fn follows(
        &mut self,
        motion: Option<Mut<'_, Motion>>,
        passing: Passing,
        gaits: &[Gait],
    ) -> Gone {
        let before = self.layers.clone();

        let Some(mut motion) = motion else {
            self.passage = None;
            self.carries = None;
            self.layers.clear();
            self.is_to_stand_anew(!before.is_empty());

            return Gone::default();
        };

        let carries = Some(&motion.carries)
            .filter(|joint| !joint.is_empty())
            .and_then(|joint| self.rig.joint_named(joint));
        let mut moved = motion.clone();

        match passing {
            Passing::By(passed) => self.goes_on(&mut moved, passed.as_secs_f32(), gaits),
            Passing::Still { at } => self.holds_still(&moved, at, gaits),
        }

        motion.set_if_neq(moved);
        self.is_to_stand_anew(self.layers != before || self.carries != carries);
        self.carries = carries;

        match (passing, self.carries) {
            (Passing::By(_), Some(joint)) => self.went(joint),
            _ => Gone::default(),
        }
    }

    fn is_to_stand_anew(&mut self, is_to: bool) {
        if is_to {
            self.stands.clear();
        }
    }

    fn shares(&self) -> Vec<(&Layer, f32)> {
        let mut left = 1.0;

        self.layers
            .iter()
            .enumerate()
            .rev()
            .map(|(depth, layer)| {
                let share = if depth == 0 { left } else { layer.share * left };

                left -= share;

                (layer, share)
            })
            .collect()
    }

    pub(super) fn playing(&self) -> Vec<Playing> {
        self.shares()
            .into_iter()
            .flat_map(|(layer, share)| {
                layer.spread.iter().map(move |(clip, of_it)| Playing {
                    clip: *clip,
                    seconds: layer.in_a_clip(&self.moves, *clip, layer.seconds),
                    share: share * of_it,
                })
            })
            .collect()
    }

    fn went(&self, joint: usize) -> Gone {
        let gone = |clip: usize, seconds: f32| {
            self.moves
                .has_gone(joint, clip, seconds)
                .unwrap_or_default()
        };

        let of_a_clip = |layer: &Layer, clip: usize| {
            let lasts = self.moves.clips[clip].seconds;
            let from = layer.in_a_clip(&self.moves, clip, layer.went.from);
            let to = from + layer.in_a_clip(&self.moves, clip, layer.went.by);

            let before = gone(clip, from).back();

            if layer.loops && lasts > 0.0 {
                let rounds = (to / lasts).floor();

                before
                    .then(gone(clip, lasts).rounds(rounds as i32))
                    .then(gone(clip, to - rounds * lasts))
            } else {
                before.then(gone(clip, to))
            }
        };

        self.shares()
            .into_iter()
            .flat_map(|(layer, share)| {
                layer
                    .spread
                    .iter()
                    .map(move |(clip, of_it)| (of_a_clip(layer, *clip), share * of_it))
            })
            .fold(Gone::default(), |whole, (gone, share)| Gone {
                along: whole.along + gone.along * share,
                turned: whole.turned + gone.turned * share,
            })
    }

    pub(super) fn as_the_clips_have_it(&self, over: &[LaidOver]) -> Vec<Affine3A> {
        let above: Vec<Above<'_>> = over
            .iter()
            .map(|over| Above {
                playing: &over.playing,
                below: over.joint,
                adds: over.adds,
                share: over.share,
            })
            .collect();

        self.moves
            .stands_under(&self.playing(), &above, self.carries)
    }

    pub(super) fn stands(
        &mut self,
        over: Vec<LaidOver>,
        trodden: Option<Trodden>,
        bends: &[Bend],
    ) -> bool {
        let was_trodden = self.is_trodden;

        self.is_trodden = trodden
            .as_ref()
            .is_some_and(|trodden| trodden.treading.is_some());

        let is_bent = !bends.is_empty() || !self.seen.is_empty() || was_trodden || self.is_trodden;

        if !self.stands.is_empty() && self.over == over && !is_bent {
            return false;
        }

        let (mut stands, treading) = match trodden {
            Some(trodden) => (trodden.clip, trodden.treading),
            None => (self.as_the_clips_have_it(&over), None),
        };

        if let Some(Treading {
            hips,
            let_down,
            soles,
        }) = treading
        {
            self.rig.treads(&mut stands, hips, let_down, &soles);
        }

        self.seen = bends
            .iter()
            .filter_map(|bend| self.bent(bend, &mut stands))
            .collect();
        self.over = over;

        if self.stands == stands {
            return false;
        }

        self.poses = (0..self.rig.skins.len())
            .map(|skin| Pose::of(self.rig.bends(skin, &stands)))
            .collect();
        self.stands = stands;

        true
    }

    fn bent(&self, bend: &Bend, stands: &mut [Affine3A]) -> Option<(Entity, Quat)> {
        match *bend {
            Bend::Reaches {
                joint,
                at,
                turned,
                share,
            } => {
                self.rig.reaches(stands, joint, at, turned, share);

                None
            }

            Bend::Sees {
                by,
                joint,
                ahead,
                at,
                most,
                share,
                eases_by,
            } => {
                let wanted = self.rig.turn_to_see(stands, joint, ahead, at, most)?;
                let wanted = Quat::IDENTITY.slerp(wanted, share);

                let turned = self
                    .seen
                    .iter()
                    .find(|(seen, _)| *seen == by)
                    .map_or(wanted, |(_, before)| before.slerp(wanted, eases_by));

                self.rig.turns(stands, joint, turned);

                Some((by, turned))
            }
        }
    }

    pub fn pose(&self, skin: u32) -> Option<&Pose> {
        self.poses.get(skin as usize)
    }

    pub fn joint(&self, joint: u32) -> Option<&Affine3A> {
        self.stands.get(joint as usize)
    }

    pub(super) fn joint_named(&self, name: &str) -> Option<&Affine3A> {
        self.stands.get(self.rig.joint_named(name)?)
    }
}

#[cfg(test)]
mod tests {
    use super::shares_of;

    #[test]
    fn gaits_share_by_how_near_the_speed_is_to_theirs() {
        let gaits = [(0, [0.0, 0.0]), (1, [2.0, 0.0]), (2, [6.0, 0.0])];

        assert_eq!(shares_of(&gaits, [0.0, 0.0]), [(0, 1.0)]);
        assert_eq!(shares_of(&gaits, [1.0, 0.0]), [(0, 0.5), (1, 0.5)]);
        assert_eq!(shares_of(&gaits, [5.0, 0.0]), [(1, 0.25), (2, 0.75)]);
        assert_eq!(shares_of(&gaits, [60.0, 0.0]), [(2, 1.0)]);
    }

    #[test]
    fn gaits_that_go_four_ways_meet_in_the_middle() {
        let gaits = [
            (0, [1.0, 0.0]),
            (1, [-1.0, 0.0]),
            (2, [0.0, 1.0]),
            (3, [0.0, -1.0]),
        ];

        let middle = shares_of(&gaits, [0.0, 0.0]);
        let aslant = shares_of(&gaits, [0.5, 0.5]);

        assert!(middle.iter().all(|(_, share)| (share - 0.25).abs() < 1e-6));
        assert_eq!(aslant, [(0, 0.5), (2, 0.5)]);
    }
}
