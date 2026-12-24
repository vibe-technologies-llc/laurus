use std::{
    collections::BTreeMap,
    f32::consts::FRAC_PI_2,
    fmt::{self, Display, Formatter},
    iter::successors,
};

use glam::{Affine3A, Quat, Vec3};

use super::Rig;

const DEGREES_WITHIN_ONE_POSE: f32 = 15.0;
const MOST_DEGREES_APART: f32 = 120.0;
const LEAST_AGREED_ON_FACING: f32 = 0.5;
const LEAST_ASIDE: f32 = 1e-3;

#[derive(Clone, Debug, PartialEq)]
pub enum Unpaired {
    NoNameInCommon,
    FacesNoOneWay,
    HangsOtherwise { joint: String },
    PointsElsewhere { joint: String, degrees: f32 },
    HangsFromAnUnpaired { joint: String },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pair {
    pub with: usize,
    pub into_their_pose: Quat,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pairing {
    pub(super) faces: Quat,
    pub(super) pairs: Vec<Option<Pair>>,
    pub unpaired: Vec<Unpaired>,
}

struct Bone {
    own: Vec3,
    theirs: Vec3,
    is_in_another_pose: bool,
}

struct Both<'a> {
    own: &'a Rig,
    theirs: &'a Rig,
    own_rest: Vec<Affine3A>,
    their_rest: Vec<Affine3A>,
    named: Vec<Option<usize>>,
}

impl Display for Unpaired {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoNameInCommon => write!(formatter, "no two joints have one name"),

            Self::FacesNoOneWay => write!(
                formatter,
                "the joints of one name stand otherwise around the middle, whichever way it is turned"
            ),

            Self::HangsOtherwise { joint } => write!(
                formatter,
                "`{joint}` is over a joint in one and under it in the other"
            ),

            Self::PointsElsewhere { joint, degrees } => {
                write!(formatter, "`{joint}` points {degrees:.0} degrees elsewhere")
            }

            Self::HangsFromAnUnpaired { joint } => {
                write!(formatter, "`{joint}` hangs from one that is not paired")
            }
        }
    }
}

fn plain(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_lowercase()
}

fn at(stands: &[Affine3A], joint: usize) -> Vec3 {
    stands[joint].translation.into()
}

fn degrees_between(one: Vec3, other: Vec3) -> f32 {
    one.angle_between(other).to_degrees()
}

impl Rig {
    fn all_above(&self, joint: usize) -> impl Iterator<Item = usize> {
        let above = |joint: usize| self.joints[joint].under.map(|under| under as usize);

        successors(above(joint), move |joint| above(*joint))
    }

    pub(super) fn is_above(&self, top: usize, joint: usize) -> bool {
        self.all_above(joint).any(|above| above == top)
    }

    pub fn paired_with(&self, theirs: &Self) -> Pairing {
        let mut both = Both::named_alike(self, theirs);
        let nothing = |unpaired| Pairing {
            faces: Quat::IDENTITY,
            pairs: vec![None; self.joints.len()],
            unpaired: vec![unpaired],
        };

        if both.named.iter().all(Option::is_none) {
            return nothing(Unpaired::NoNameInCommon);
        }

        let mut unpaired = both.without_what_hangs_otherwise();
        let Some(faces) = both.faces() else {
            return nothing(Unpaired::FacesNoOneWay);
        };

        let pairs = both.pairs(faces, &mut unpaired);

        Pairing {
            faces,
            pairs,
            unpaired,
        }
    }
}

impl<'a> Both<'a> {
    fn named_alike(own: &'a Rig, theirs: &'a Rig) -> Self {
        let known: BTreeMap<String, usize> = theirs
            .joints
            .iter()
            .enumerate()
            .rev()
            .map(|(index, joint)| (plain(&joint.name), index))
            .collect();

        Self {
            own,
            theirs,
            own_rest: own.hung_together(own.rest()),
            their_rest: theirs.hung_together(theirs.rest()),
            named: own
                .joints
                .iter()
                .map(|joint| known.get(&plain(&joint.name)).copied())
                .collect(),
        }
    }

    fn name(&self, joint: usize) -> String {
        self.own.joints[joint].name.clone()
    }

    fn without_what_hangs_otherwise(&mut self) -> Vec<Unpaired> {
        let mut unpaired = Vec::new();

        for joint in 0..self.named.len() {
            let hangs_otherwise = self.named[joint].is_some_and(|with| {
                self.own
                    .all_above(joint)
                    .filter_map(|above| self.named[above])
                    .any(|above| self.theirs.is_above(with, above))
            });

            if hangs_otherwise {
                self.named[joint] = None;
                unpaired.push(Unpaired::HangsOtherwise {
                    joint: self.name(joint),
                });
            }
        }

        unpaired
    }

    fn faces(&self) -> Option<Quat> {
        let places: Vec<[Vec3; 2]> = self
            .named
            .iter()
            .enumerate()
            .filter_map(|(own, theirs)| {
                Some([at(&self.own_rest, own), at(&self.their_rest, (*theirs)?)])
            })
            .collect();
        let middle = places
            .iter()
            .fold([Vec3::ZERO; 2], |sum, [own, theirs]| {
                [sum[0] + *own, sum[1] + *theirs]
            })
            .map(|sum| sum / places.len().max(1) as f32);

        let [mut ahead, mut aside, mut flat, mut whole] = [0.0_f32; 4];

        for [own, theirs] in &places {
            let [own, theirs] = [*own - middle[0], *theirs - middle[1]];

            ahead += own.x * theirs.x + own.z * theirs.z;
            aside += own.x * theirs.z - own.z * theirs.x;
            flat += own.with_y(0.0).length() * theirs.with_y(0.0).length();
            whole += own.length() * theirs.length();
        }

        if flat <= whole * LEAST_ASIDE {
            return Some(Quat::IDENTITY);
        }

        if ahead.hypot(aside) < flat * LEAST_AGREED_ON_FACING {
            return None;
        }

        let turned = aside.atan2(ahead);
        let squarely = (turned / FRAC_PI_2).round() * FRAC_PI_2;

        Some(Quat::from_rotation_y(
            if (turned - squarely).to_degrees().abs() < DEGREES_WITHIN_ONE_POSE {
                squarely
            } else {
                turned
            },
        ))
    }

    fn bones(&self, below: &[Vec<usize>], joint: usize, with: usize, faces: Quat) -> Vec<Bone> {
        let end = |first: usize| {
            let mut end = first;

            while let [next] = below[end][..] {
                end = next;
            }

            end
        };
        let toward = |child: usize| {
            let their_child = self.named[child]?;
            let own = at(&self.own_rest, child) - at(&self.own_rest, joint);
            let theirs = faces * (at(&self.their_rest, their_child) - at(&self.their_rest, with));

            let is_long_enough = own.try_normalize().is_some() && theirs.try_normalize().is_some();

            (is_long_enough && self.theirs.is_above(with, their_child)).then_some([own, theirs])
        };

        let mut bones: Vec<Bone> = below[joint]
            .iter()
            .filter_map(|child| {
                let [own, theirs] = toward(*child)?;

                let [own_end, their_end] = toward(end(*child)).unwrap_or([own, theirs]);

                Some(Bone {
                    own,
                    theirs,
                    is_in_another_pose: degrees_between(own, theirs) > DEGREES_WITHIN_ONE_POSE
                        && degrees_between(own_end, their_end) > DEGREES_WITHIN_ONE_POSE,
                })
            })
            .collect();

        bones.sort_by(|one, other| other.own.length().total_cmp(&one.own.length()));
        bones
    }

    fn pairs(&self, faces: Quat, unpaired: &mut Vec<Unpaired>) -> Vec<Option<Pair>> {
        let nearest_above: Vec<Option<usize>> = (0..self.named.len())
            .map(|joint| {
                self.own
                    .all_above(joint)
                    .find(|above| self.named[*above].is_some())
            })
            .collect();
        let mut below = vec![Vec::new(); self.named.len()];

        for (joint, above) in nearest_above.iter().enumerate() {
            if let Some(above) = above.filter(|_| self.named[joint].is_some()) {
                below[above].push(joint);
            }
        }

        let mut pairs: Vec<Option<Pair>> = Vec::with_capacity(self.named.len());

        for (joint, with) in self.named.iter().enumerate() {
            let Some(with) = *with else {
                pairs.push(None);

                continue;
            };

            let mut bones = self.bones(&below, joint, with, faces);

            let apart = bones
                .first()
                .map(|bone| degrees_between(bone.own, bone.theirs));

            bones.retain(|bone| degrees_between(bone.own, bone.theirs) <= MOST_DEGREES_APART);

            let into_their_pose = match (apart, nearest_above[joint]) {
                (None, None) => Some(Quat::IDENTITY),

                (None, Some(above)) => {
                    let above = pairs[above].map(|pair| pair.into_their_pose);

                    if above.is_none() {
                        unpaired.push(Unpaired::HangsFromAnUnpaired {
                            joint: self.name(joint),
                        });
                    }

                    above
                }

                (Some(degrees), _) if bones.is_empty() => {
                    unpaired.push(Unpaired::PointsElsewhere {
                        joint: self.name(joint),
                        degrees,
                    });

                    None
                }

                (Some(_), _) => Some(from_one_pose_into_the_other(&bones)),
            };

            pairs.push(into_their_pose.map(|into_their_pose| Pair {
                with,
                into_their_pose,
            }));
        }

        pairs
    }
}

fn from_one_pose_into_the_other(bones: &[Bone]) -> Quat {
    let [longest, others @ ..] = bones else {
        return Quat::IDENTITY;
    };

    if !bones.iter().any(|bone| bone.is_in_another_pose) {
        return Quat::IDENTITY;
    }

    let along = longest.theirs.normalize();
    let swung = Quat::from_rotation_arc(longest.own.normalize(), along);

    let [mut ahead, mut aside] = [0.0; 2];

    for bone in others {
        let own = (swung * bone.own).reject_from_normalized(along);
        let theirs = bone.theirs.reject_from_normalized(along);

        ahead += own.dot(theirs);
        aside += along.dot(own.cross(theirs));
    }

    let evidence = LEAST_ASIDE * longest.own.length() * longest.theirs.length();

    if ahead.hypot(aside) > evidence {
        Quat::from_axis_angle(along, aside.atan2(ahead)) * swung
    } else {
        swung
    }
}
