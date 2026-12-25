use glam::{Affine3A, Quat, Vec3, Vec4};

use super::{Carried, Clip, Playing, Rig, Track, affine_of};

const FLATTEST: f32 = 1e-12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Above<'a> {
    pub playing: &'a [Playing],
    pub below: Option<usize>,
    pub adds: bool,
    pub from: Option<usize>,
    pub share: f32,
    pub nudged: &'a [Nudge],
    pub weighs_besides: &'a [f32],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nudge {
    pub place: Vec3,
    pub turn: Quat,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stance {
    pub place: Vec3,
    pub turn: Quat,
    pub size: Vec3,
}

#[derive(Clone, Copy)]
struct Blended {
    place: Vec3,
    turn: Vec4,
    size: Vec3,
    share: f32,
}

pub(super) fn turn(stands: &Affine3A) -> Quat {
    stands.to_scale_rotation_translation().1.normalize()
}

impl Stance {
    pub fn of(transform: &Affine3A) -> Self {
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

    pub fn transform(self) -> Affine3A {
        Affine3A::from_scale_rotation_translation(self.size, self.turn, self.place)
    }

    fn nudged(self, nudge: Option<&Nudge>) -> Self {
        nudge.map_or(self, |nudge| Self {
            place: self.place + nudge.place,
            turn: (nudge.turn * self.turn).normalize(),
            size: self.size,
        })
    }

    fn toward(self, other: Self, share: f32) -> Self {
        Blended::NOTHING
            .with(self, 1.0 - share)
            .with(other, share)
            .stance()
    }

    fn with_what_changed(self, first: Self, now: Self, share: f32) -> Self {
        let turned = first.turn.inverse() * now.turn;
        let grown = |axis: usize| {
            if first.size[axis].abs() > FLATTEST {
                now.size[axis] / first.size[axis]
            } else {
                1.0
            }
        };
        let grown = Vec3::from_array([0, 1, 2].map(grown));

        Self {
            place: self.place + (now.place - first.place) * share,
            turn: (self.turn * Quat::IDENTITY.slerp(turned, share)).normalize(),
            size: self.size * Vec3::ONE.lerp(grown, share),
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

    fn stance(self) -> Stance {
        Stance {
            place: self.place,
            turn: if self.turn.length_squared() > FLATTEST {
                Quat::from_vec4(self.turn.normalize())
            } else {
                Quat::IDENTITY
            },
            size: self.size,
        }
    }
}

impl Track {
    fn joint(&self) -> usize {
        self.joint as usize
    }
}

impl Clip {
    fn stances(&self, seconds: f32, rest: &[Affine3A]) -> Vec<Option<Stance>> {
        let mut stances = vec![None; rest.len()];

        for track in &self.tracks {
            let joint = track.joint();
            let stance = stances[joint].get_or_insert_with(|| Stance::of(&rest[joint]));

            track.poses(seconds, stance);
        }

        stances
    }
}

impl Rig {
    pub(super) fn rest(&self) -> Vec<Affine3A> {
        self.joints
            .iter()
            .map(|joint| affine_of(&joint.rows))
            .collect()
    }

    pub(super) fn branch(&self, top: usize) -> Vec<bool> {
        let mut is_in_it = vec![false; self.joints.len()];

        for (index, joint) in self.joints.iter().enumerate() {
            is_in_it[index] = index == top
                || joint
                    .under
                    .is_some_and(|under| is_in_it.get(under as usize) == Some(&true));
        }

        is_in_it
    }

    fn blended(
        &self,
        playing: &[Playing],
        rest: &[Affine3A],
        carried: Option<&Carried>,
    ) -> Vec<Option<Stance>> {
        let whole: f32 = playing.iter().map(|one| one.share.max(0.0)).sum();
        let most = whole.max(1.0);

        let played: Vec<(Vec<Option<Stance>>, f32)> = playing
            .iter()
            .filter(|one| one.share > 0.0)
            .filter_map(|one| {
                let mut stances = self.clips.get(one.clip)?.stances(one.seconds, rest);

                if let Some(carried) = carried
                    && let Some(gone) = self.gone(carried, one.clip, one.seconds)
                {
                    self.holds_back(carried.joint, gone, &mut stances, rest);
                }

                Some((stances, one.share / most))
            })
            .collect();

        (0..rest.len())
            .map(|joint| {
                if played.iter().all(|(stances, _)| stances[joint].is_none()) {
                    return None;
                }

                let at_rest = Stance::of(&rest[joint]);
                let blended = played
                    .iter()
                    .fold(Blended::NOTHING, |blended, (stances, share)| {
                        blended.with(stances[joint].unwrap_or(at_rest), *share)
                    });
                let left = 1.0 - blended.share;

                let whole = if left > 0.0 {
                    blended.with(at_rest, left)
                } else {
                    blended
                };

                Some(whole.stance())
            })
            .collect()
    }

    fn lays_over(&self, above: &Above<'_>, rest: &[Affine3A], stances: &mut [Option<Stance>]) {
        let is_moved = above.below.map(|top| self.branch(top));
        let is_moved = |joint: usize| is_moved.as_ref().is_none_or(|is_moved| is_moved[joint]);
        let share = above.share.clamp(0.0, 1.0);

        if !above.adds {
            let over = self.blended(above.playing, rest, None);

            for (joint, over) in over.into_iter().enumerate() {
                if let Some(over) = over.filter(|_| is_moved(joint)) {
                    let under = stances[joint].unwrap_or_else(|| Stance::of(&rest[joint]));
                    let over = over.nudged(above.nudged.get(joint));

                    stances[joint] = Some(under.toward(over, share));
                }
            }

            return;
        }

        for one in above.playing {
            let Some(clip) = self.clips.get(one.clip) else {
                continue;
            };
            let from = above
                .from
                .and_then(|from| self.clips.get(from))
                .unwrap_or(clip);
            let first = from.stances(0.0, rest);
            let now = clip.stances(one.seconds, rest);

            for (joint, (first, now)) in first.into_iter().zip(now).enumerate() {
                if let (Some(first), Some(now), true) = (first, now, is_moved(joint)) {
                    let under = stances[joint].unwrap_or_else(|| Stance::of(&rest[joint]));
                    let now = now.nudged(above.nudged.get(joint));

                    stances[joint] = Some(under.with_what_changed(first, now, share * one.share));
                }
            }
        }
    }

    pub fn stances_in(&self, clip: &Clip, seconds: f32) -> Vec<Stance> {
        let rest = self.rest();

        clip.stances(seconds, &rest)
            .into_iter()
            .zip(&rest)
            .map(|(stance, rest)| stance.unwrap_or_else(|| Stance::of(rest)))
            .collect()
    }

    pub fn stands_by(&self, stances: &[Stance]) -> Vec<Affine3A> {
        self.hung_together(stances.iter().map(|stance| stance.transform()))
    }

    pub fn stances_by(&self, stands: &[Affine3A]) -> Vec<Stance> {
        self.joints
            .iter()
            .zip(stands)
            .map(|(joint, own)| {
                let above = joint
                    .under
                    .and_then(|under| stands.get(under as usize))
                    .map_or(Affine3A::IDENTITY, Affine3A::inverse);

                Stance::of(&(above * *own))
            })
            .collect()
    }

    pub fn stands(&self, playing: &[Playing]) -> Vec<Affine3A> {
        self.stands_under(playing, &[], None)
    }

    pub fn posed(&self, playing: &[Playing], carried: Option<&Carried>) -> Vec<(Vec3, Quat)> {
        let rest = self.rest();

        self.blended(playing, &rest, carried)
            .into_iter()
            .zip(&rest)
            .map(|(stance, rest)| {
                let stance = stance.unwrap_or_else(|| Stance::of(rest));

                (stance.place, stance.turn)
            })
            .collect()
    }

    pub fn stands_under(
        &self,
        playing: &[Playing],
        above: &[Above<'_>],
        carried: Option<&Carried>,
    ) -> Vec<Affine3A> {
        self.stands_nudged(playing, &[], above, carried)
    }

    pub fn stands_nudged(
        &self,
        playing: &[Playing],
        nudged: &[Nudge],
        above: &[Above<'_>],
        carried: Option<&Carried>,
    ) -> Vec<Affine3A> {
        let rest = self.rest();
        let mut stances = self.blended(playing, &rest, carried);

        for (joint, nudge) in nudged.iter().enumerate().take(stances.len()) {
            let stance = stances[joint].unwrap_or_else(|| Stance::of(&rest[joint]));

            stances[joint] = Some(stance.nudged(Some(nudge)));
        }

        for above in above.iter().filter(|above| above.share > 0.0) {
            self.lays_over(above, &rest, &mut stances);
        }

        self.hung_together(
            stances
                .into_iter()
                .zip(&rest)
                .map(|(stance, rest)| stance.map_or(*rest, Stance::transform)),
        )
    }

    pub(super) fn hung_together(&self, own: impl IntoIterator<Item = Affine3A>) -> Vec<Affine3A> {
        let mut stands: Vec<Affine3A> = Vec::with_capacity(self.joints.len());

        for (joint, own) in self.joints.iter().zip(own) {
            let above = joint
                .under
                .and_then(|under| stands.get(under as usize))
                .copied()
                .unwrap_or(Affine3A::IDENTITY);

            stands.push(above * own);
        }

        stands
    }
}
