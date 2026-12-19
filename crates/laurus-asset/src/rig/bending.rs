use glam::{Affine3A, Quat, Vec3};

use super::Rig;

const TOO_SHORT: f32 = 1e-5;
const NEVER_QUITE_STRAIGHT: f32 = 1e-3;

fn place(stands: &Affine3A) -> Vec3 {
    stands.translation.into()
}

fn turn(stands: &Affine3A) -> Quat {
    stands.to_scale_rotation_translation().1.normalize()
}

fn arc(from: Vec3, to: Vec3) -> Quat {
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

    pub fn moves_along(&self, stands: &mut [Affine3A], joint: usize, by: Vec3) {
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

    pub fn reaches(
        &self,
        stands: &mut [Affine3A],
        joint: usize,
        to: Vec3,
        turned: Option<Quat>,
        share: f32,
    ) {
        let above = |joint: usize| self.joints.get(joint)?.under.map(|under| under as usize);
        let Some(middle) = above(joint) else {
            return;
        };

        let Some(top) = above(middle) else {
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
        let aside = (bent - ahead * bent.dot(ahead))
            .try_normalize()
            .unwrap_or_else(|| ahead.any_orthonormal_vector());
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
