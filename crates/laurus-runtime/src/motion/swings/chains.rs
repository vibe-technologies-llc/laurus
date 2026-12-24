use std::{collections::VecDeque, iter::successors, ops::Range, sync::Arc};

use glam::{Affine3A, Quat, Vec3};
use laurus_asset::Rig;
use laurus_physics::MOST_BONES_OF_A_TRAIL;

use crate::motion::Swing;

const SHORTEST_AS_A_SHARE_OF_THE_SKELETON: f32 = 1e-4;
const SHARE_OF_THE_ONE_ABOVE_AN_END_GOES_ON: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tail {
    Joint(usize),
    Beyond(Vec3),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bone {
    pub joint: usize,
    above: Option<usize>,
    tail: Tail,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Strand {
    pub said: usize,
    pub bones: Range<usize>,
    on: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moved {
    pub turned: Quat,
    from: Vec3,
    to: Vec3,
}

#[derive(Clone, Copy)]
pub struct Stood<'a> {
    pub was: &'a [Affine3A],
    pub is: &'a [Affine3A],
    pub share: f32,
}

#[derive(Debug)]
pub struct Chains {
    pub said: Vec<Swing>,
    pub strands: Vec<Strand>,
    rig: Arc<Rig>,
    bones: Vec<Bone>,
    rest: Vec<Affine3A>,
    goes_with: Vec<Option<usize>>,
}

struct Begins {
    said: usize,
    joint: usize,
    on: Option<usize>,
}

struct Skeleton {
    above: Vec<Option<usize>>,
    below: Vec<Vec<usize>>,
    long: Vec<f32>,
    shortest: f32,
}

pub fn turn(stands: &Affine3A) -> Quat {
    stands.to_scale_rotation_translation().1.normalize()
}

impl Moved {
    pub const NOWHERE: Self = Self {
        turned: Quat::IDENTITY,
        from: Vec3::ZERO,
        to: Vec3::ZERO,
    };

    pub fn at(&self, point: Vec3) -> Vec3 {
        self.to + self.turned * (point - self.from)
    }

    fn of(&self, stands: &Affine3A) -> Affine3A {
        Affine3A::from_translation(self.to)
            * Affine3A::from_quat(self.turned)
            * Affine3A::from_translation(-self.from)
            * *stands
    }
}

impl<'a> Stood<'a> {
    pub const fn still(is: &'a [Affine3A]) -> Self {
        Self {
            was: is,
            is,
            share: 1.0,
        }
    }

    pub fn point(&self, joint: usize, within: Vec3) -> Vec3 {
        let is = self.is[joint].transform_point3(within);

        if self.share >= 1.0 {
            return is;
        }

        self.was[joint]
            .transform_point3(within)
            .lerp(is, self.share)
    }

    pub fn turn(&self, joint: usize) -> Quat {
        let is = turn(&self.is[joint]);

        if self.share >= 1.0 {
            return is;
        }

        turn(&self.was[joint]).slerp(is, self.share).normalize()
    }
}

impl Skeleton {
    fn of(rig: &Rig, rest: &[Affine3A]) -> Self {
        let count = rig.joints.len();
        let are_of_it = rig.are_of_a_skeleton();
        let above: Vec<Option<usize>> = rig
            .joints
            .iter()
            .map(|joint| joint.under.map(|under| under as usize))
            .collect();
        let mut below = vec![Vec::new(); count];
        let mut long = vec![0.0_f32; count];

        for (joint, above) in above.iter().enumerate() {
            if let Some(above) = above.filter(|_| are_of_it[joint]) {
                below[above].push(joint);
            }
        }

        for joint in (0..count).rev() {
            if let Some(above) = above[joint].filter(|_| are_of_it[joint]) {
                let apart = rest[joint].translation.distance(rest[above].translation);

                long[above] = long[above].max(long[joint] + apart);
            }
        }

        let spreads = rest
            .iter()
            .map(|stand| stand.translation.length())
            .fold(0.0, f32::max);

        Self {
            above,
            below,
            long,
            shortest: spreads * SHORTEST_AS_A_SHARE_OF_THE_SKELETON,
        }
    }

    fn goes_on_to(&self, joint: usize, rest: &[Affine3A]) -> Option<usize> {
        let far = |below: usize| {
            self.long[below] + rest[below].translation.distance(rest[joint].translation)
        };

        self.below[joint]
            .iter()
            .copied()
            .rev()
            .max_by(|one, other| far(*one).total_cmp(&far(*other)))
    }

    fn between(&self, joint: usize, to: usize) -> Option<Vec<usize>> {
        let mut way: Vec<usize> = successors(Some(to), |joint| self.above[*joint])
            .take_while(|at| *at != joint)
            .collect();

        let is_below = way
            .last()
            .map_or(to, |last| self.above[*last].unwrap_or(to))
            == joint;

        way.push(joint);
        way.reverse();

        is_below.then_some(way)
    }

    fn all_below(&self, joint: usize, rest: &[Affine3A]) -> Vec<usize> {
        successors(Some(joint), |joint| self.goes_on_to(*joint, rest)).collect()
    }

    fn beyond(&self, joint: usize, rest: &[Affine3A]) -> Option<Vec3> {
        let on = Vec3::from(rest[joint].translation - rest[self.above[joint]?].translation)
            * SHARE_OF_THE_ONE_ABOVE_AN_END_GOES_ON;

        (on.length() > self.shortest).then(|| rest[joint].inverse().transform_vector3(on))
    }
}

impl Chains {
    pub fn of(rig: &Arc<Rig>, said: Vec<Swing>) -> Self {
        let rest = rig.stands(&[]);
        let skeleton = Skeleton::of(rig, &rest);
        let mut chains = Self {
            strands: Vec::new(),
            rig: Arc::clone(rig),
            bones: Vec::new(),
            goes_with: vec![None; rig.joints.len()],
            said,
            rest,
        };

        for said in 0..chains.said.len() {
            chains.hangs(&skeleton, said);
        }

        for joint in 0..chains.goes_with.len() {
            if chains.goes_with[joint].is_none() {
                chains.goes_with[joint] =
                    skeleton.above[joint].and_then(|above| chains.goes_with[above]);
            }
        }

        chains
    }

    fn hangs(&mut self, skeleton: &Skeleton, said: usize) {
        let swing = &self.said[said];
        let Some(joint) = self.rig.joint_named(&swing.joint) else {
            tracing::warn!(
                joint = swing.joint,
                "a swing names a joint its model has not"
            );

            return;
        };
        let to = Some(&swing.to)
            .filter(|to| !to.is_empty())
            .and_then(|to| self.rig.joint_named(to));
        let ends_at = to.and_then(|to| skeleton.between(joint, to));

        if ends_at.is_none() && !swing.to.is_empty() {
            tracing::warn!(
                joint = swing.joint,
                to = swing.to,
                "a swing ends at no joint below the one it begins at, so all below it swings"
            );
        }

        let mut waiting = VecDeque::from([Begins {
            said,
            joint,
            on: None,
        }]);

        while let Some(begins) = waiting.pop_front() {
            let way = ends_at
                .clone()
                .unwrap_or_else(|| skeleton.all_below(begins.joint, &self.rest));
            let branches = self.strung(skeleton, &begins, &way);

            if ends_at.is_none() {
                waiting.extend(branches);
            }
        }
    }

    fn strung(&mut self, skeleton: &Skeleton, begins: &Begins, way: &[usize]) -> Vec<Begins> {
        let first = self.bones.len();
        let mut branches = Vec::new();

        for (place, joint) in way.iter().copied().enumerate() {
            if self.goes_with[joint].is_some() {
                break;
            }

            let next = way
                .get(place + 1)
                .copied()
                .or_else(|| skeleton.goes_on_to(joint, &self.rest));
            let tail = match next {
                Some(next) => {
                    let apart = self.rest[next]
                        .translation
                        .distance(self.rest[joint].translation);

                    (apart > skeleton.shortest).then_some(Tail::Joint(next))
                }

                None => skeleton.beyond(joint, &self.rest).map(Tail::Beyond),
            };
            let has_room = self.bones.len() - first < MOST_BONES_OF_A_TRAIL;

            if let Some(tail) = tail.filter(|_| has_room) {
                self.bones.push(Bone {
                    joint,
                    above: skeleton.above[joint],
                    tail,
                });
            }

            self.goes_with[joint] = if self.bones.len() > first {
                Some(self.bones.len() - 1)
            } else {
                begins.on
            };

            branches.extend(
                skeleton.below[joint]
                    .iter()
                    .copied()
                    .filter(|below| Some(*below) != next)
                    .map(|below| Begins {
                        said: begins.said,
                        joint: below,
                        on: self.goes_with[joint],
                    }),
            );
        }

        if self.bones.len() > first {
            self.strands.push(Strand {
                said: begins.said,
                bones: first..self.bones.len(),
                on: begins.on,
            });
        }

        branches
    }

    pub fn are_said_as(&self, rig: &Arc<Rig>, said: &[&Swing]) -> bool {
        Arc::ptr_eq(&self.rig, rig)
            && self.said.len() == said.len()
            && self
                .said
                .iter()
                .zip(said)
                .all(|(was, is)| was.joint == is.joint && was.to == is.to)
    }

    pub fn swings(&self, joint: usize) -> bool {
        self.goes_with[joint].is_some()
    }

    pub fn rest(&self) -> &[Affine3A] {
        &self.rest
    }

    pub fn joints_of(&self, strand: usize) -> impl Iterator<Item = usize> {
        self.bones[self.strands[strand].bones.clone()]
            .iter()
            .map(|bone| bone.joint)
    }

    pub fn how_long(&self, strand: usize) -> f32 {
        let rest = Stood::still(&self.rest);

        self.bones[self.strands[strand].bones.clone()]
            .iter()
            .map(|bone| bone.along(&rest).length())
            .sum()
    }

    pub fn begins(&self, strand: usize, moved: &[Moved]) -> Moved {
        self.strands[strand]
            .on
            .and_then(|on| moved.get(on).copied())
            .unwrap_or(Moved::NOWHERE)
    }

    pub fn begins_at(&self, strand: usize, stood: &Stood<'_>) -> Vec3 {
        self.bones[self.strands[strand].bones.start].begins_at(stood)
    }

    pub fn turned_since_rest(&self, strand: usize, stood: &Stood<'_>) -> Quat {
        self.bones[self.strands[strand].bones.start]
            .above
            .map_or(Quat::IDENTITY, |above| {
                stood.turn(above) * turn(&self.rest[above]).inverse()
            })
    }

    pub fn alongs(&self, strand: usize, stood: &Stood<'_>, begins: &Moved) -> Vec<Vec3> {
        self.bones[self.strands[strand].bones.clone()]
            .iter()
            .map(|bone| begins.turned * bone.along(stood))
            .collect()
    }

    pub fn bends(
        &self,
        strand: usize,
        stood: &Stood<'_>,
        begins: &Moved,
        turns: &[Quat],
    ) -> Vec<Quat> {
        let mut before = begins.turned;

        self.bones[self.strands[strand].bones.clone()]
            .iter()
            .zip(turns)
            .map(|(bone, turned)| {
                let above = bone.turned_above(stood);
                let bent = above.inverse() * before.inverse() * *turned * above;

                before = *turned;
                bent.normalize()
            })
            .collect()
    }

    pub fn turns(
        &self,
        strand: usize,
        stood: &Stood<'_>,
        begins: &Moved,
        bends: impl IntoIterator<Item = Quat>,
    ) -> Vec<Quat> {
        let mut turned = begins.turned;

        self.bones[self.strands[strand].bones.clone()]
            .iter()
            .zip(bends)
            .map(|(bone, bend)| {
                let above = bone.turned_above(stood);

                turned = (turned * above * bend * above.inverse()).normalize();
                turned
            })
            .collect()
    }

    pub fn moves(
        &self,
        strand: usize,
        stood: &Stood<'_>,
        begins: &Moved,
        turns: &[Quat],
        moved: &mut Vec<Moved>,
    ) {
        let mut to = begins.at(self.begins_at(strand, stood));

        for (bone, turned) in self.bones[self.strands[strand].bones.clone()]
            .iter()
            .zip(turns)
        {
            moved.push(Moved {
                turned: *turned,
                from: bone.begins_at(stood),
                to,
            });
            to += *turned * bone.along(stood);
        }
    }

    pub fn lays(&self, stands: &[Affine3A], moved: &[Moved]) -> Vec<Affine3A> {
        stands
            .iter()
            .zip(&self.goes_with)
            .map(|(stands, goes_with)| {
                goes_with
                    .and_then(|bone| moved.get(bone))
                    .map_or(*stands, |moved| moved.of(stands))
            })
            .collect()
    }
}

impl Bone {
    fn begins_at(&self, stood: &Stood<'_>) -> Vec3 {
        stood.point(self.joint, Vec3::ZERO)
    }

    fn along(&self, stood: &Stood<'_>) -> Vec3 {
        let ends_at = match self.tail {
            Tail::Joint(next) => stood.point(next, Vec3::ZERO),
            Tail::Beyond(within) => stood.point(self.joint, within),
        };

        ends_at - self.begins_at(stood)
    }

    fn turned_above(&self, stood: &Stood<'_>) -> Quat {
        self.above.map_or(Quat::IDENTITY, |above| stood.turn(above))
    }
}
