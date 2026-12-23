use glam::{DVec3, Mat4, Vec2, Vec3, Vec4};
use laurus_platform::Size;
use laurus_vk::Shared;

use crate::{eye::NEAREST, shaders};

pub(crate) const CASCADES: usize = 4;
pub(crate) const TEXELS_ACROSS_A_CASCADE: u32 = 2048;
const REACH_OF_EACH_CASCADE: [f32; CASCADES] = [6.0, 24.0, 96.0, 384.0];
pub(crate) const TEXELS_TOLD_APART: f32 = 0.5;
const SHARE_OF_A_CASCADE_FADED: f32 = 0.1;
const METRES_A_SHADOW_IS_CAST_FROM: f32 = 1000.0;
const METRES_CAST_BEFORE_A_PLANE: f32 = 3.0;
pub(crate) const MAP: Size = Size {
    width: TEXELS_ACROSS_A_CASCADE,
    height: TEXELS_ACROSS_A_CASCADE,
};

pub(crate) struct Sunward {
    pub frames: [Shared; CASCADES],
    pub cascades: Vec<u8>,
    pub strays: [f32; CASCADES],
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sphere {
    ahead: f32,
    radius: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Axes {
    right: Vec3,
    up: Vec3,
    toward: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Cascaded {
    clip_from_world: Mat4,
    texel: f32,
}

impl Sphere {
    fn about(near: f32, far: f32, tangents: Vec2) -> Self {
        let spread = tangents.length_squared();
        let ahead = ((near + far) * 0.5 * (1.0 + spread)).min(far);

        let reach = |at: f32| ((at - ahead).powi(2) + at * at * spread).sqrt();

        Self {
            ahead,
            radius: reach(near).max(reach(far)),
        }
    }
}

impl Axes {
    fn toward(toward: Vec3) -> Self {
        let toward = toward.normalize_or(Vec3::Y);
        let right = Vec3::Y.cross(toward).try_normalize().unwrap_or(Vec3::X);

        Self {
            right,
            up: toward.cross(right),
            toward,
        }
    }
}

impl Cascaded {
    fn of(sphere: Sphere, eye: DVec3, forward: Vec3, axes: Axes) -> Self {
        let texel = 2.0 * sphere.radius / TEXELS_ACROSS_A_CASCADE as f32;
        let centre = eye + (forward * sphere.ahead).as_dvec3();

        let snapped = |axis: Vec3| {
            let along = centre.dot(axis.as_dvec3());

            (along / f64::from(texel)).floor() * f64::from(texel)
        };
        let held = axes.right.as_dvec3() * snapped(axes.right)
            + axes.up.as_dvec3() * snapped(axes.up)
            + axes.toward.as_dvec3() * centre.dot(axes.toward.as_dvec3());
        let middle = (held - eye).as_vec3();
        let radius = sphere.radius;
        let deep = 2.0 * radius + METRES_A_SHADOW_IS_CAST_FROM;
        let row = |axis: Vec3, over: f32, shift: f32| {
            (axis / over).extend((shift - middle.dot(axis)) / over)
        };

        let clip_from_world = Mat4::from_cols(
            row(axes.right, radius, 0.0),
            row(axes.up, radius, 0.0),
            row(axes.toward, deep, radius),
            Vec4::W,
        )
        .transpose();

        Self {
            clip_from_world,
            texel,
        }
    }

    fn strays(self, is_cut_through: bool) -> f32 {
        if is_cut_through {
            self.texel * TEXELS_TOLD_APART
        } else {
            0.0
        }
    }

    fn written(self, reach: f32, fades_from: f32, strays: f32) -> shaders::Cascade {
        shaders::Cascade {
            clip_from_world: self.clip_from_world.to_cols_array_2d(),
            texel: self.texel,
            reach,
            fades_from,
            strays,
        }
    }
}

fn begun_at(plane: f32) -> f32 {
    (plane - METRES_CAST_BEFORE_A_PLANE).max(0.0)
}

fn cascaded(
    eye: DVec3,
    (forward, tangents, plane): (Vec3, Vec2, f32),
    toward: Vec3,
) -> [Cascaded; CASCADES] {
    let axes = Axes::toward(toward);
    let begun = begun_at(plane);

    std::array::from_fn(|index| {
        let near = index
            .checked_sub(1)
            .map_or(NEAREST, |before| REACH_OF_EACH_CASCADE[before]);
        let sphere = Sphere::about(begun + near, begun + REACH_OF_EACH_CASCADE[index], tangents);

        Cascaded::of(sphere, eye, forward, axes)
    })
}

impl Sunward {
    pub(crate) fn from(
        (frame, what_codes_ask): (&shaders::Frame, &[u8]),
        is_cut_through: bool,
        eye: DVec3,
        seen: (Vec3, Vec2, f32),
        toward: Vec3,
    ) -> Self {
        let cascades = cascaded(eye, seen, toward);
        let begun = begun_at(seen.2);
        let strays = cascades.map(|cascade| cascade.strays(is_cut_through));

        Self {
            strays,
            frames: cascades.map(|cascade| {
                let seen = shaders::Frame {
                    clip_from_world: cascade.clip_from_world.to_cols_array_2d(),
                    size: [MAP.width, MAP.height],
                    ..*frame
                };

                Shared::of(&[&seen.bytes(), what_codes_ask].concat())
            }),
            cascades: cascades
                .iter()
                .zip(REACH_OF_EACH_CASCADE)
                .zip(strays)
                .flat_map(|((cascade, reach), strays)| {
                    cascade
                        .written(
                            begun + reach,
                            begun + reach * (1.0 - SHARE_OF_A_CASCADE_FADED),
                            strays,
                        )
                        .bytes()
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec3, Vec2, Vec3, Vec4Swizzles};

    use super::{
        CASCADES, Cascaded, REACH_OF_EACH_CASCADE, Sphere, TEXELS_ACROSS_A_CASCADE, cascaded,
    };

    const WIDE: Vec2 = Vec2::new(1.07, 0.6);
    const LOW_SUN: Vec3 = Vec3::new(0.6, 0.3, -0.2);

    fn texel_of(cascade: &Cascaded, eye: DVec3, place: DVec3) -> Vec3 {
        let clip = cascade.clip_from_world * (place - eye).as_vec3().extend(1.0);

        ((clip.xy() * 0.5 + 0.5) * TEXELS_ACROSS_A_CASCADE as f32).extend(clip.z)
    }

    #[test]
    fn the_sphere_of_a_cascade_holds_every_corner_of_its_slice_of_the_view() {
        for (near, far) in [(0.02, 6.0), (6.0, 24.0), (96.0, 384.0), (100.0, 101.0)] {
            let sphere = Sphere::about(near, far, WIDE);

            for at in [near, far] {
                for corner in [[1.0, 1.0], [-1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]] {
                    let aside = WIDE * Vec2::from(corner) * at;
                    let from_the_middle = Vec3::new(aside.x, aside.y, at - sphere.ahead);

                    assert!(
                        from_the_middle.length() <= sphere.radius * 1.0001,
                        "{near} to {far}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_step_of_the_eye_moves_the_shadows_by_whole_texels() {
        let forward = Vec3::new(0.3, -0.2, -1.0).normalize();
        let place = DVec3::new(12_345.6, 7.0, -8_765.4);

        for step in [
            DVec3::new(0.013, 0.0, 0.0),
            DVec3::new(-2.71, 0.4, 1.9),
            DVec3::new(0.0, 0.0, 300.25),
        ] {
            let eye = DVec3::new(12_340.0, 2.0, -8_760.0);
            let [before, after] =
                [eye, eye + step].map(|eye| cascaded(eye, (forward, WIDE, 0.0), LOW_SUN));

            for index in 0..CASCADES {
                let moved = texel_of(&after[index], eye + step, place)
                    - texel_of(&before[index], eye, place);

                assert!(
                    (moved.x - moved.x.round()).abs() < 2e-2
                        && (moved.y - moved.y.round()).abs() < 2e-2,
                    "{step} moved cascade {index} by {moved}"
                );
            }
        }
    }

    #[test]
    fn a_flat_view_casts_from_cascades_about_its_plane() {
        let eye = DVec3::new(3.0, 2.0, 1000.0);
        let plane = 1000.0;
        let tangents = Vec2::new(0.009, 0.005);

        let cascades = cascaded(eye, (Vec3::NEG_Z, tangents, plane), LOW_SUN);

        for corner in [[1.0, 1.0], [-1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]] {
            for depth in [-1.0, 0.0, 2.0] {
                let aside = tangents * Vec2::from(corner) * plane;
                let place =
                    eye + DVec3::new(f64::from(aside.x), f64::from(aside.y), -1000.0 + depth);

                let texel = texel_of(&cascades[0], eye, place);

                assert!(
                    texel.x > 0.0
                        && texel.y > 0.0
                        && texel.x < TEXELS_ACROSS_A_CASCADE as f32
                        && texel.y < TEXELS_ACROSS_A_CASCADE as f32
                        && (0.0..=1.0).contains(&texel.z),
                    "{corner:?} {depth} at {texel}"
                );
            }
        }
    }

    #[test]
    fn what_is_nearer_the_sun_is_nearer_in_the_cascade_and_the_slice_lies_within_it() {
        let eye = DVec3::new(-40.0, 3.0, 25.0);
        let forward = Vec3::NEG_Z;

        let cascades = cascaded(eye, (forward, WIDE, 0.0), LOW_SUN);
        let toward = LOW_SUN.normalize();

        for (cascade, reach) in cascades.iter().zip(REACH_OF_EACH_CASCADE) {
            let ahead = eye + (forward * reach * 0.9).as_dvec3();

            let lower = texel_of(cascade, eye, ahead);
            let higher = texel_of(cascade, eye, ahead + (toward * 5.0).as_dvec3());

            assert!(higher.z > lower.z);
            assert!((0.0..=1.0).contains(&lower.z));
            assert!(
                lower.x > 0.0
                    && lower.y > 0.0
                    && lower.x < TEXELS_ACROSS_A_CASCADE as f32
                    && lower.y < TEXELS_ACROSS_A_CASCADE as f32
            );
        }
    }
}
