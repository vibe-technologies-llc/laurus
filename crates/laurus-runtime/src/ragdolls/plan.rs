use glam::{Quat, Vec3};
use laurus_asset::Rig;
use laurus_physics::Bends;

use super::{Bone, HINGE, SOCKET, STIFF};

const SHARE_OF_THE_HEIGHT_A_LIMB_IS_AT_LEAST: f32 = 0.06;
const SHARE_OF_THE_ONE_ABOVE_AN_END_GOES_ON: f32 = 0.5;
const SHARE_OF_ITS_LENGTH_A_LIMB_IS_ROUND: f32 = 0.25;
const SHARE_OF_WHAT_SPREADS_FROM_IT_A_LIMB_IS_ROUND: f32 = 0.6;
const LEAST_ROUND_AS_A_SHARE_OF_THE_HEIGHT: f32 = 0.03;
const MOST_ROUND_AS_A_SHARE_OF_THE_HEIGHT: f32 = 0.08;
const LEAST_HEIGHT: f32 = 0.1;
const SHARE_OF_THE_LEAST_A_HEAD_REACHES: f32 = 0.25;
const MOST_A_HEAD_IS_ROUND_AS_A_SHARE_OF_THE_HEIGHT: f32 = 0.2;
const LEAST_ACROSS_A_HINGE: f32 = 0.1;
const FRONT: Vec3 = Vec3::Z;
const LIGHTEST_AS_A_SHARE_OF_WHAT_IT_IS_JOINED_TO: f32 = 1.0 / 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Knee,
    Elbow,
    Thigh,
    Arm,
    Collar,
    Neck,
    Hand,
    Foot,
    Toes,
    Trunk,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Weighs {
    Each(f32),
    Together(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Planned {
    pub joint: usize,
    pub under: Option<usize>,
    pub reaches: Vec3,
    pub round: f32,
    pub share: f32,
    pub bends: Bends,
    pub axis: Vec3,
    pub rests_at: Vec3,
    pub rests_turned: Quat,
}

struct Rest {
    at: Vec<Vec3>,
    turned: Vec<Quat>,
    above: Vec<Option<usize>>,
    below: Vec<Vec<usize>>,
    held: Vec<usize>,
    least: f32,
    height: f32,
}

fn plainly(name: &str) -> String {
    name.rsplit(':')
        .next()
        .unwrap_or(name)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|letter| letter.to_ascii_lowercase())
        .collect()
}

fn kind_of(name: &str) -> Kind {
    let name = plainly(name);
    let has = |word: &str| name.contains(word);

    if has("forearm") || has("lowerarm") || has("elbow") {
        Kind::Elbow
    } else if has("thigh") || has("upleg") || has("upperleg") {
        Kind::Thigh
    } else if has("knee") || has("shin") || has("calf") || has("lowerleg") || name.ends_with("leg")
    {
        Kind::Knee
    } else if has("toe") {
        Kind::Toes
    } else if has("foot") || has("ankle") {
        Kind::Foot
    } else if has("hand") || has("wrist") {
        Kind::Hand
    } else if has("clavicle") || has("collar") || has("shoulder") {
        Kind::Collar
    } else if has("arm") {
        Kind::Arm
    } else if has("neck") || has("head") {
        Kind::Neck
    } else {
        Kind::Trunk
    }
}

fn degrees(degrees: f32) -> f64 {
    f64::from(degrees).to_radians()
}

impl Kind {
    const fn swings(self) -> [f32; 2] {
        match self {
            Self::Thigh => [90.0, 40.0],
            Self::Arm => [100.0, 60.0],
            Self::Collar => [20.0, 15.0],
            Self::Neck => [40.0, 45.0],
            Self::Hand => [60.0, 30.0],
            Self::Foot => [40.0, 20.0],
            Self::Toes => [30.0, 10.0],
            Self::Knee | Self::Elbow | Self::Trunk => [25.0, 20.0],
        }
    }

    const fn weighs(self) -> Weighs {
        match self {
            Self::Thigh => Weighs::Each(0.1),
            Self::Knee => Weighs::Each(0.0465),
            Self::Foot => Weighs::Each(0.0145),
            Self::Toes => Weighs::Each(0.003),
            Self::Arm => Weighs::Each(0.028),
            Self::Elbow => Weighs::Each(0.016),
            Self::Hand => Weighs::Each(0.006),
            Self::Collar => Weighs::Each(0.01),
            Self::Neck => Weighs::Together(0.081),
            Self::Trunk => Weighs::Together(0.497),
        }
    }

    const fn is_a_hinge(self) -> bool {
        matches!(self, Self::Knee | Self::Elbow)
    }

    fn bends_toward(self) -> Vec3 {
        if self == Self::Knee { -FRONT } else { FRONT }
    }
}

impl Rest {
    fn of(rig: &Rig, hangs: &[bool]) -> Option<Self> {
        let stands = rig.stands(&[]);
        let count = rig.joints.len().min(stands.len());

        if count == 0 {
            return None;
        }

        let at: Vec<Vec3> = stands[..count]
            .iter()
            .map(|stand| Vec3::from(stand.translation))
            .collect();
        let turned = stands[..count]
            .iter()
            .map(|stand| stand.to_scale_rotation_translation().1.normalize())
            .collect();
        let above: Vec<Option<usize>> = rig.joints[..count]
            .iter()
            .enumerate()
            .map(|(joint, of)| {
                of.under
                    .map(|under| under as usize)
                    .filter(|under| *under < joint)
            })
            .collect();

        let mut below = vec![Vec::new(); count];
        let mut held = vec![1_usize; count];

        let is_hung_on_it = |joint: usize, above: usize| hangs[joint] && !hangs[above];

        for (joint, above) in above.iter().enumerate() {
            if let Some(above) = above.filter(|above| !is_hung_on_it(joint, *above)) {
                below[above].push(joint);
            }
        }

        for joint in (0..count).rev() {
            if let Some(above) = above[joint].filter(|above| !is_hung_on_it(joint, *above)) {
                held[above] += held[joint];
            }
        }

        let [lowest, highest] = at.iter().fold([f32::MAX, f32::MIN], |[low, high], at| {
            [low.min(at.y), high.max(at.y)]
        });

        let height = (highest - lowest).max(LEAST_HEIGHT);

        Some(Self {
            at,
            turned,
            above,
            below,
            held,
            least: height * SHARE_OF_THE_HEIGHT_A_LIMB_IS_AT_LEAST,
            height,
        })
    }

    fn along(&self, joint: usize, toward: Vec3) -> Vec3 {
        (toward - self.at[joint]).normalize_or_zero()
    }

    fn goes_on_to(&self, joint: usize) -> Option<usize> {
        let below = &self.below[joint];

        match (below.as_slice(), self.above[joint]) {
            ([], _) => None,
            ([only], _) => Some(*only),

            (_, Some(above)) => {
                let ahead = self.along(above, self.at[joint]);

                below.iter().copied().max_by(|one, other| {
                    let [one, other] =
                        [one, other].map(|below| self.along(joint, self.at[*below]).dot(ahead));

                    one.total_cmp(&other)
                })
            }

            (_, None) => below
                .iter()
                .copied()
                .rev()
                .max_by_key(|below| self.held[*below]),
        }
    }

    fn end_of(&self, joint: usize) -> Vec3 {
        if let Some(next) = self.goes_on_to(joint) {
            return self.at[next];
        }

        let from_above = self.above[joint]
            .map(|above| (self.at[joint] - self.at[above]) * SHARE_OF_THE_ONE_ABOVE_AN_END_GOES_ON)
            .filter(|on| on.length() > 0.0);

        self.at[joint] + from_above.unwrap_or(Vec3::Y * self.least)
    }

    fn spread_of(&self, joint: usize, end: Vec3) -> f32 {
        let along = self.along(joint, end);

        self.below[joint]
            .iter()
            .map(|below| {
                (self.at[*below] - self.at[joint])
                    .reject_from(along)
                    .length()
            })
            .filter(|spread| spread.is_finite())
            .fold(0.0, f32::max)
    }

    fn may_be_a_limb(&self, joint: usize, length: f32) -> bool {
        let is_a_mover = self.above[joint].is_none() && self.below[joint].len() == 1;

        !is_a_mover && length >= self.least
    }
}

fn bends_of(kind: Kind, said: Option<&Bone>, along: Vec3) -> (Bends, Vec3) {
    let said_hinge = said.is_some_and(|bone| bone.bends == HINGE);
    let said_socket = said.is_some_and(|bone| bone.bends == SOCKET);
    let across = along.cross(kind.bends_toward());

    let is_a_hinge = (said_hinge || kind.is_a_hinge() && !said_socket)
        && across.length() >= LEAST_ACROSS_A_HINGE;

    if is_a_hinge {
        let [least, most] = [
            said.and_then(|bone| bone.least).unwrap_or(-5.0),
            said.and_then(|bone| bone.most).unwrap_or(150.0),
        ];

        return (
            Bends::Hinge {
                least: degrees(least),
                most: degrees(most.max(least)),
            },
            across.normalize(),
        );
    }

    let [leans, twists] = kind.swings();

    (
        Bends::Socket {
            leans: degrees(said.and_then(|bone| bone.leans).unwrap_or(leans)),
            twists: degrees(said.and_then(|bone| bone.twists).unwrap_or(twists)),
        },
        along.try_normalize().unwrap_or(Vec3::Y),
    )
}

pub(super) fn all_below(rig: &Rig, named: &[&str]) -> Vec<bool> {
    let mut below = vec![false; rig.joints.len()];

    for (joint, of) in rig.joints.iter().enumerate() {
        let is_below = of
            .under
            .and_then(|above| below.get(above as usize).copied())
            .unwrap_or(false);

        below[joint] = is_below || named.contains(&of.name.as_str());
    }

    below
}

pub(super) fn planned(rig: &Rig, said: &[Bone], hangs: &[bool]) -> Vec<Planned> {
    let Some(rest) = Rest::of(rig, hangs) else {
        return Vec::new();
    };

    let said_of = |joint: usize| {
        said.iter()
            .find(|bone| bone.joint == rig.joints[joint].name)
    };
    let mut planned: Vec<Planned> = Vec::new();
    let mut limb_of: Vec<Option<usize>> = vec![None; rest.at.len()];
    let mut kinds: Vec<Kind> = Vec::new();

    for joint in 0..rest.at.len() {
        let said = said_of(joint);
        let skull = rig
            .skulls
            .iter()
            .find(|skull| skull.joint as usize == joint);

        let mut end = rest.end_of(joint);

        if let Some(length) = said.and_then(|bone| bone.length) {
            let along = rest.along(joint, end);

            end = rest.at[joint] + along.try_normalize().unwrap_or(Vec3::Y) * length;
        } else if let Some(skull) = skull {
            let up =
                (skull.reaches - skull.round).max(rest.least * SHARE_OF_THE_LEAST_A_HEAD_REACHES);

            end = rest.at[joint] + Vec3::Y * up;
        }

        let length = end.distance(rest.at[joint]);
        let is_a_limb = match said {
            Some(bone) => bone.bends != STIFF,
            None => !hangs[joint] && (skull.is_some() || rest.may_be_a_limb(joint, length)),
        };

        if !is_a_limb {
            continue;
        }

        let under = std::iter::successors(rest.above[joint], |above| rest.above[*above])
            .find_map(|above| limb_of[above]);
        let turned = rest.turned[joint];
        let back = turned.inverse();

        let round = said.and_then(|bone| bone.width).map_or_else(
            || {
                if let Some(skull) = skull {
                    return skull
                        .round
                        .min(rest.height * MOST_A_HEAD_IS_ROUND_AS_A_SHARE_OF_THE_HEIGHT);
                }

                (length * SHARE_OF_ITS_LENGTH_A_LIMB_IS_ROUND)
                    .max(rest.spread_of(joint, end) * SHARE_OF_WHAT_SPREADS_FROM_IT_A_LIMB_IS_ROUND)
                    .clamp(
                        rest.height * LEAST_ROUND_AS_A_SHARE_OF_THE_HEIGHT,
                        rest.height * MOST_ROUND_AS_A_SHARE_OF_THE_HEIGHT,
                    )
            },
            |width| width / 2.0,
        );
        let kind = kind_of(&rig.joints[joint].name);
        let (bends, axis) = bends_of(kind, said, end - rest.at[joint]);
        let (rests_at, rests_turned) = under.map_or((Vec3::ZERO, Quat::IDENTITY), |under| {
            let above: &Planned = &planned[under];
            let above_turned = rest.turned[above.joint].inverse();

            (
                above_turned * (rest.at[joint] - rest.at[above.joint]),
                (above_turned * turned).normalize(),
            )
        });

        limb_of[joint] = Some(planned.len());
        kinds.push(kind);
        planned.push(Planned {
            joint,
            under,
            reaches: back * (end - rest.at[joint]),
            round,
            share: 0.0,
            bends,
            axis: back * axis,
            rests_at,
            rests_turned,
        });
    }

    weighed(&mut planned, &kinds);
    evened(&mut planned);

    let whole: f32 = planned.iter().map(|limb| limb.share).sum();

    if whole > 0.0 {
        for limb in &mut planned {
            limb.share /= whole;
        }
    }

    planned
}

fn weighed(planned: &mut [Planned], kinds: &[Kind]) {
    let long = |limb: &Planned| limb.reaches.length();
    let together = |kind: Kind| -> f32 {
        planned
            .iter()
            .zip(kinds)
            .filter(|(_, other)| **other == kind)
            .map(|(limb, _)| long(limb))
            .sum()
    };
    let wholes: Vec<f32> = kinds.iter().map(|kind| together(*kind)).collect();

    for ((limb, kind), whole) in planned.iter_mut().zip(kinds).zip(wholes) {
        limb.share = match kind.weighs() {
            Weighs::Each(share) => share,
            Weighs::Together(share) if whole > 0.0 => share * long(limb) / whole,
            Weighs::Together(share) => share,
        };
    }
}

fn evened(planned: &mut [Planned]) {
    for _ in 0..planned.len() {
        let mut is_raised = false;

        for limb in 0..planned.len() {
            let Some(under) = planned[limb].under else {
                continue;
            };

            for (light, heavy) in [(limb, under), (under, limb)] {
                let least = planned[heavy].share * LIGHTEST_AS_A_SHARE_OF_WHAT_IT_IS_JOINED_TO;

                if planned[light].share < least {
                    planned[light].share = least;
                    is_raised = true;
                }
            }
        }

        if !is_raised {
            break;
        }
    }
}
