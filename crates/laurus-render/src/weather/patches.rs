use glam::{DVec3, Mat3, Vec3};

use crate::{eye::in_columns, shaders};

const MOST_PATCHES: usize = shaders::Weather::ZEROED.patch.len();
const LEAST_COMING_IN: f32 = 1e-6;
const DEEPEST_SNOW: f32 = 10.0;
const UNSAID: f32 = -1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    pub at: DVec3,
    pub turned: Mat3,
    pub half: Vec3,
    pub fades: f32,
    pub wet: Option<f32>,
    pub pools: Option<f32>,
    pub lies: Option<f32>,
}

pub(crate) struct Patches {
    pub count: u32,
    pub written: [shaders::Patch; MOST_PATCHES],
    pub left_out: usize,
}

impl Patch {
    pub(crate) fn is_there(&self) -> bool {
        let says_something = self.wet.is_some() || self.pools.is_some() || self.lies.is_some();

        says_something && self.half.cmpgt(Vec3::ZERO).all()
    }

    fn metres_from(&self, eye: DVec3) -> f32 {
        let within = self.turned.transpose() * (eye - self.at).as_vec3();

        (within.abs() - self.half).max(Vec3::ZERO).length()
    }

    fn volume(&self) -> f32 {
        self.half.element_product()
    }

    fn written(&self, eye: DVec3) -> shaders::Patch {
        let within = Mat3::from_diagonal(self.half.recip()) * self.turned.transpose();
        let at = within * (eye - self.at).as_vec3();

        let rows = [0, 1, 2].map(|row| within.row(row).extend(at[row]).to_array());
        let comes_in = (self.fades / self.half).clamp(Vec3::splat(LEAST_COMING_IN), Vec3::ONE);
        let share =
            |said: Option<f32>, most: f32| said.map_or(UNSAID, |said| said.clamp(0.0, most));

        shaders::Patch {
            within_from_world: in_columns(&rows),
            comes_in: comes_in.to_array(),
            wet: share(self.wet, 1.0),
            pools: share(self.pools, 1.0),
            lies: share(self.lies, DEEPEST_SNOW),
        }
    }
}

impl Patches {
    pub fn nearest(patches: &[Patch], eye: DVec3) -> Self {
        let mut there: Vec<&Patch> = patches.iter().filter(|patch| patch.is_there()).collect();

        let left_out = there.len().saturating_sub(MOST_PATCHES);

        if left_out > 0 {
            there.sort_by(|one, other| one.metres_from(eye).total_cmp(&other.metres_from(eye)));
            there.truncate(MOST_PATCHES);
        }

        there.sort_by(|one, other| other.volume().total_cmp(&one.volume()));

        let mut written = [shaders::Patch::ZEROED; MOST_PATCHES];

        for (into, patch) in written.iter_mut().zip(&there) {
            *into = patch.written(eye);
        }

        Self {
            count: there.len() as u32,
            written,
            left_out,
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec3, Mat3, Vec3};

    use super::{MOST_PATCHES, Patch, Patches};

    fn wetted(at: DVec3, half: f32, wet: f32) -> Patch {
        Patch {
            at,
            turned: Mat3::IDENTITY,
            half: Vec3::splat(half),
            fades: 0.5,
            wet: Some(wet),
            pools: None,
            lies: None,
        }
    }

    #[test]
    fn the_largest_patch_comes_first_so_the_smallest_has_the_last_word() {
        let patches = [
            wetted(DVec3::ZERO, 1.0, 0.1),
            wetted(DVec3::ZERO, 4.0, 0.2),
            wetted(DVec3::ZERO, 2.0, 0.3),
        ];

        let written = Patches::nearest(&patches, DVec3::ZERO);

        let wet: Vec<f32> = written.written.iter().take(3).map(|one| one.wet).collect();

        assert_eq!(wet, [0.2, 0.3, 0.1]);
        assert_eq!(written.written[0].pools, -1.0);
    }

    #[test]
    fn of_more_than_can_be_held_those_nearest_by_their_boxes_are_kept() {
        let patches: Vec<Patch> = (0..40)
            .rev()
            .map(|index| {
                wetted(
                    DVec3::X * 100.0 * f64::from(index),
                    1.0,
                    index as f32 / 40.0,
                )
            })
            .collect();
        let silent = Patch {
            wet: None,
            ..wetted(DVec3::ZERO, 1.0, 0.0)
        };

        let written = Patches::nearest(&patches, DVec3::ZERO);

        assert_eq!(written.count as usize, MOST_PATCHES);
        assert_eq!(written.left_out, 40 - MOST_PATCHES);
        assert!(
            written
                .written
                .iter()
                .all(|one| one.wet < MOST_PATCHES as f32 / 40.0)
        );
        assert_eq!(Patches::nearest(&[silent], DVec3::ZERO).count, 0);
    }
}
