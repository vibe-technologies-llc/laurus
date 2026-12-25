use std::iter::successors;

use glam::{Affine3A, Quat, Vec3};

use super::{Rig, posing::turn};

const TOO_SHORT: f32 = 1e-5;
const NEVER_QUITE_STRAIGHT: f32 = 1e-3;
const LEAST_BEND_WITH_A_SIDE: f32 = 1e-2;
const WHERE_IT_WAS: f32 = 1e-5;
const ON_THE_LINE: f32 = 0.05;
const PLAINLY_OFF_THE_LINE: f32 = 0.25;
const TIMES_A_SHARED_TURN_IS_SET_RIGHT: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sole {
    pub joint: usize,
    pub moved: Vec3,
    pub turned: Quat,
}

pub(super) fn place(stands: &Affine3A) -> Vec3 {
    stands.translation.into()
}

fn pointed_toward(rest: Vec3, toward: Vec3, ahead: Vec3, upper: f32, share: f32) -> Vec3 {
    let off = toward.reject_from_normalized(ahead);
    let along = ((off.length() / upper - ON_THE_LINE) / (PLAINLY_OFF_THE_LINE - ON_THE_LINE))
        .clamp(0.0, 1.0);
    let weighs = along * along * (3.0 - 2.0 * along) * share;

    let Some(wanted) = off.try_normalize().filter(|_| weighs > 0.0) else {
        return rest;
    };

    let way_round = ahead.cross(rest) * (weighs * (1.0 - weighs) * (1.0 - rest.dot(wanted)));

    (rest.lerp(wanted, weighs) + way_round)
        .try_normalize()
        .unwrap_or(rest)
}

pub(super) fn arc(from: Vec3, to: Vec3) -> Quat {
    match (from.try_normalize(), to.try_normalize()) {
        (Some(from), Some(to)) => Quat::from_rotation_arc(from, to),
        _ => Quat::IDENTITY,
    }
}

impl Rig {
    pub fn turns(&self, stands: &mut [Affine3A], joint: usize, by: Quat) {
        let Some(at) = stands.get(joint).map(place) else {
            return;
        };
        let about = Affine3A::from_translation(at)
            * Affine3A::from_quat(by)
            * Affine3A::from_translation(-at);

        for (stands, is_moved) in stands.iter_mut().zip(self.branch(joint)) {
            if is_moved {
                *stands = about * *stands;
            }
        }
    }

    pub fn opens(&self, stands: &mut [Affine3A], joint: usize, by: f32) {
        let since_rest = self
            .joints
            .get(joint)
            .and_then(|jaw| jaw.under)
            .and_then(|head| {
                let rest = self.hung_together(self.rest());
                let head = head as usize;

                Some(turn(stands.get(head)?) * turn(rest.get(head)?).inverse())
            })
            .unwrap_or(Quat::IDENTITY);

        self.turns(
            stands,
            joint,
            Quat::from_axis_angle((since_rest * Vec3::X).normalize(), by),
        );
    }

    pub(super) fn moves_along(&self, stands: &mut [Affine3A], joint: usize, by: Vec3) {
        for (stands, is_moved) in stands.iter_mut().zip(self.branch(joint)) {
            if is_moved {
                stands.translation += glam::Vec3A::from(by);
            }
        }
    }

    pub fn turn_to_see(
        &self,
        stands: &[Affine3A],
        joint: usize,
        ahead_at_rest: Vec3,
        at: Vec3,
        most: f32,
    ) -> Option<Quat> {
        let now = stands.get(joint)?;
        let rest = self.hung_together(self.rest());

        let ahead = turn(now) * turn(rest.get(joint)?).inverse() * ahead_at_rest;
        let (axis, angle) = arc(ahead, at - place(now)).to_axis_angle();

        Some(Quat::from_axis_angle(axis, angle.min(most.max(0.0))))
    }

    pub fn points(&self, stands: &mut [Affine3A], joint: usize, toward: Vec3, share: f32) {
        let Some(stands_at) = stands.get(joint) else {
            return;
        };
        let (at, turned) = (place(stands_at), turn(stands_at));

        self.reaches(stands, joint, at, Some(turned), share, Some(toward));
    }

    pub fn hung_from_among(&self, joint: usize, among: &[usize]) -> Vec<usize> {
        let mut found: Vec<usize> = successors(self.above(joint), |joint| self.above(*joint))
            .take(self.joints.len())
            .filter(|above| among.contains(above))
            .collect();

        found.reverse();
        found
    }

    pub fn turn_to_see_along(
        &self,
        stands: &[Affine3A],
        joint: usize,
        along: &[usize],
        ahead_at_rest: Vec3,
        at: Vec3,
        most: f32,
    ) -> Option<Quat> {
        let alone = self.turn_to_see(stands, joint, ahead_at_rest, at, most)?;

        if along.is_empty() {
            return Some(alone);
        }

        let chain: Vec<Vec3> = along
            .iter()
            .chain([&joint])
            .map(|joint| stands.get(*joint).map(place))
            .collect::<Option<_>>()?;

        let now = stands.get(joint)?;
        let rest = self.hung_together(self.rest());

        let ahead = turn(now) * turn(rest.get(joint)?).inverse() * ahead_at_rest;

        (0..TIMES_A_SHARED_TURN_IS_SET_RIGHT).try_fold(alone, |whole, _| {
            let each = Quat::IDENTITY.slerp(whole, 1.0 / chain.len() as f32);
            let mut moved = chain.clone();

            for pivot in 0..along.len() {
                let about = moved[pivot];

                for point in &mut moved[pivot + 1..] {
                    *point = about + each * (*point - about);
                }
            }

            let (axis, angle) = arc(ahead, at - moved[along.len()]).to_axis_angle();

            Some(Quat::from_axis_angle(axis, angle.min(most.max(0.0))))
        })
    }

    pub fn turns_along(&self, stands: &mut [Affine3A], joint: usize, along: &[usize], by: Quat) {
        if along.is_empty() {
            self.turns(stands, joint, by);

            return;
        }

        let each = Quat::IDENTITY.slerp(by, 1.0 / (along.len() + 1) as f32);

        for turning in along.iter().chain([&joint]) {
            self.turns(stands, *turning, each);
        }
    }

    fn any_side_of(&self, ahead: Vec3) -> Vec3 {
        let within_its_plane = (!self.pieces.is_empty())
            .then(|| Vec3::Z.cross(ahead).try_normalize())
            .flatten();

        within_its_plane.unwrap_or_else(|| ahead.any_orthonormal_vector())
    }

    fn side_it_bends_at_rest(&self, stands: &[Affine3A], bones: [usize; 3]) -> Option<Vec3> {
        let rest = self.hung_together(self.rest());

        let [top, middle, end] = bones.map(|joint| place(&rest[joint]));

        let along = (end - top).try_normalize()?;
        let since_rest = |joint: usize| turn(&stands[joint]) * turn(&rest[joint]).inverse();

        let bend = (middle - top).reject_from_normalized(along);

        if bend.length() > top.distance(middle) * LEAST_BEND_WITH_A_SIDE {
            return Some(since_rest(bones[0]) * bend);
        }

        let toe = self
            .child_of(bones[2])
            .map(|toe| (place(&rest[toe]) - end).reject_from_normalized(along))?;

        (toe.length() > top.distance(end) * LEAST_BEND_WITH_A_SIDE)
            .then(|| since_rest(bones[0]) * toe)
    }

    pub fn treads(
        &self,
        stands: &mut [Affine3A],
        hips: Option<usize>,
        let_down: Vec3,
        soles: &[Sole],
    ) {
        let as_they_were: Vec<Affine3A> = soles.iter().map(|sole| stands[sole.joint]).collect();

        if let Some(hips) = hips
            && let_down != Vec3::ZERO
        {
            self.moves_along(stands, hips, let_down);
        }

        for (sole, was) in soles.iter().zip(as_they_were) {
            let to = place(&was) + sole.moved;
            let far = to.distance(place(&stands[sole.joint]));
            let high = to.length().max(place(&was).length());

            if far > high * WHERE_IT_WAS {
                let turned = sole.turned * turn(&was);

                self.reaches(stands, sole.joint, to, Some(turned), 1.0, None);
            } else if sole.turned != Quat::IDENTITY {
                self.turns(stands, sole.joint, sole.turned);
            }
        }
    }

    pub fn what_legs_hang_from(&self, feet: &[usize]) -> Option<usize> {
        let above = |joint: usize| self.joints.get(joint)?.under.map(|under| under as usize);
        let all_above = |foot: usize| {
            let leg = above(foot).and_then(above);

            successors(leg.and_then(above), |joint| above(*joint))
        };

        let (first, others) = feet.split_first()?;

        all_above(*first).find(|joint| {
            others
                .iter()
                .all(|foot| all_above(*foot).any(|above| above == *joint))
        })
    }

    pub fn child_of(&self, joint: usize) -> Option<usize> {
        self.joints
            .iter()
            .position(|held| held.under == Some(joint as u32))
    }

    pub fn height_at_rest(&self, joint: usize) -> Option<f32> {
        self.hung_together(self.rest())
            .get(joint)
            .map(|stands| stands.translation.y)
    }

    pub fn reaches(
        &self,
        stands: &mut [Affine3A],
        joint: usize,
        to: Vec3,
        turned: Option<Quat>,
        share: f32,
        toward: Option<Vec3>,
    ) {
        let Some(middle) = self.above(joint) else {
            return;
        };

        let Some(top) = self.above(middle) else {
            return;
        };
        let as_it_was = turn(&stands[joint]);

        let [from, bend, end] = [top, middle, joint].map(|joint| place(&stands[joint]));
        let to = end.lerp(to, share);

        let (upper, lower) = (from.distance(bend), bend.distance(end));

        if upper < TOO_SHORT || lower < TOO_SHORT || from.distance(to) < TOO_SHORT {
            return;
        }

        let far = from.distance(to).clamp(
            (upper - lower).abs() + NEVER_QUITE_STRAIGHT * upper,
            (upper + lower) * (1.0 - NEVER_QUITE_STRAIGHT),
        );
        let ahead = (to - from).normalize();
        let turned_there = arc(end - from, ahead);

        let bent = turned_there * (bend - from);
        let aside = Some(bent.reject_from_normalized(ahead))
            .filter(|aside| aside.length() > upper * LEAST_BEND_WITH_A_SIDE)
            .or_else(|| {
                let side =
                    turned_there * self.side_it_bends_at_rest(stands, [top, middle, joint])?;

                Some(side.reject_from_normalized(ahead))
            })
            .and_then(Vec3::try_normalize)
            .unwrap_or_else(|| self.any_side_of(ahead));
        let aside = toward.map_or(aside, |toward| {
            pointed_toward(aside, toward - from, ahead, upper, share)
        });
        let along = (upper * upper + far * far - lower * lower) / (2.0 * far);
        let out = (upper * upper - along * along).max(0.0).sqrt();

        self.turns(
            stands,
            top,
            arc(bent, ahead * along + aside * out) * turned_there,
        );

        let [bend, end] = [middle, joint].map(|joint| place(&stands[joint]));

        self.turns(stands, middle, arc(end - bend, from + ahead * far - bend));

        if let Some(turned) = turned {
            let now = turn(&stands[joint]);
            let wanted = as_it_was.slerp(turned, share);

            self.turns(stands, joint, wanted * now.inverse());
        }
    }
}
