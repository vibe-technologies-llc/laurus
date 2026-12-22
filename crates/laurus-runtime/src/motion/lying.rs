use glam::{Affine3A, Quat, Vec3};
use laurus_asset::Rig;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum Lying {
    #[default]
    Standing,
    Limp(Vec<Affine3A>),
    Rising(Rising),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Rising {
    pub from: Vec<Affine3A>,
    pub seconds: f32,
    pub over: f32,
}

fn smooth(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);

    share * share * (3.0 - 2.0 * share)
}

fn own_of(rig: &Rig, stands: &[Affine3A], joint: usize) -> Affine3A {
    let above = rig.joints[joint]
        .under
        .and_then(|under| stands.get(under as usize));

    above.map_or(stands[joint], |above| above.inverse() * stands[joint])
}

fn between(from: &Affine3A, to: &Affine3A, share: f32) -> Affine3A {
    let (from_size, from_turned, from_at) = from.to_scale_rotation_translation();
    let (to_size, to_turned, to_at) = to.to_scale_rotation_translation();

    Affine3A::from_scale_rotation_translation(
        from_size.lerp(to_size, share),
        Quat::slerp(from_turned.normalize(), to_turned.normalize(), share).normalize(),
        Vec3::lerp(from_at, to_at, share),
    )
}

pub(super) fn risen(rig: &Rig, from: &[Affine3A], to: &[Affine3A], share: f32) -> Vec<Affine3A> {
    let joints = rig.joints.len();

    if from.len() != joints || to.len() != joints {
        return to.to_vec();
    }

    let share = smooth(share);
    let mut stands: Vec<Affine3A> = Vec::with_capacity(joints);

    for joint in 0..joints {
        let own = between(&own_of(rig, from, joint), &own_of(rig, to, joint), share);
        let above = rig.joints[joint]
            .under
            .and_then(|under| stands.get(under as usize));

        stands.push(above.map_or(own, |above| *above * own));
    }

    stands
}

impl Lying {
    pub(super) fn goes_on(&mut self, passed: f32) {
        if let Self::Rising(rising) = self {
            rising.seconds += passed;

            if rising.seconds >= rising.over {
                *self = Self::Standing;
            }
        }
    }
}
