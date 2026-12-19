use std::f32::consts::{PI, TAU};

use glam::{Affine3A, Quat, Vec3};

use super::{
    Rig, affine_of,
    posing::{Stance, turn},
};

const LEAST_TURN: f32 = 1e-5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gone {
    pub along: Vec3,
    pub turned: f32,
}

fn the_short_way(angle: f32) -> f32 {
    if angle.abs() <= PI {
        angle
    } else {
        (angle + PI).rem_euclid(TAU) - PI
    }
}

fn about_the_upright(turned: Quat) -> f32 {
    let angle = the_short_way(2.0 * turned.y.atan2(turned.w));

    if angle.abs() < LEAST_TURN { 0.0 } else { angle }
}

impl Gone {
    fn turn(self) -> Quat {
        Quat::from_rotation_y(self.turned)
    }

    #[must_use]
    pub fn then(self, next: Self) -> Self {
        Self {
            along: self.along + self.turn() * next.along,
            turned: the_short_way(self.turned + next.turned),
        }
    }

    #[must_use]
    pub fn back(self) -> Self {
        Self {
            along: -(self.turn().inverse() * self.along),
            turned: -self.turned,
        }
    }

    #[must_use]
    pub fn rounds(self, rounds: i32) -> Self {
        let mut left = rounds.unsigned_abs();
        let mut twice = if rounds < 0 { self.back() } else { self };
        let mut whole = Self::default();

        while left > 0 {
            if left % 2 == 1 {
                whole = whole.then(twice);
            }

            twice = twice.then(twice);
            left /= 2;
        }

        whole
    }
}

impl Rig {
    pub fn where_a_clip_has(&self, joint: usize, clip: usize, seconds: f32) -> Option<Affine3A> {
        let clip = self.clips.get(clip)?;
        let mut chain = Vec::new();
        let mut next = Some(joint);

        while let Some(joint) = next {
            let held = self.joints.get(joint)?;

            chain.push((joint, Stance::of(&affine_of(&held.rows))));
            next = held.under.map(|under| under as usize);
        }

        for track in &clip.tracks {
            if let Some((_, stance)) = chain
                .iter_mut()
                .find(|(joint, _)| *joint == track.joint as usize)
            {
                track.poses(seconds, stance);
            }
        }

        Some(
            chain
                .into_iter()
                .rev()
                .fold(Affine3A::IDENTITY, |above, (_, own)| {
                    above * own.transform()
                }),
        )
    }

    pub fn has_gone(&self, joint: usize, clip: usize, seconds: f32) -> Option<Gone> {
        let first = self.where_a_clip_has(joint, clip, 0.0)?;
        let now = self.where_a_clip_has(joint, clip, seconds)?;

        let began = Vec3::from(first.translation).with_y(0.0);
        let by = Vec3::from(now.translation - first.translation).with_y(0.0);

        let turned = about_the_upright(turn(&now) * turn(&first).inverse());

        Some(Gone {
            along: by + (began - Quat::from_rotation_y(turned) * began),
            turned,
        })
    }

    pub(super) fn holds_back(
        &self,
        joint: usize,
        gone: Gone,
        stances: &mut [Option<Stance>],
        rest: &[Affine3A],
    ) {
        if gone == Gone::default() {
            return;
        }

        let under = |joint: usize| self.joints[joint].under.map(|under| under as usize);
        let own = |joint: usize, stances: &[Option<Stance>]| {
            stances[joint].unwrap_or_else(|| Stance::of(&rest[joint]))
        };

        let mut above = Affine3A::IDENTITY;
        let mut next = under(joint);

        while let Some(joint) = next {
            above = own(joint, stances).transform() * above;
            next = under(joint);
        }

        let back = gone.back();
        let mut stance = own(joint, stances);

        let at = back.turn() * above.transform_point3(stance.place) + back.along;
        let turned_above = turn(&above);

        stance.place = above.inverse().transform_point3(at);
        stance.turn =
            (turned_above.inverse() * back.turn() * turned_above * stance.turn).normalize();

        stances[joint] = Some(stance);
    }
}
