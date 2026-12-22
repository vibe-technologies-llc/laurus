use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Vec2, Vec3};

use super::{Built, Paint, painted};

const WIDEST_BEVEL: f32 = 0.03;
const SHARE_BEVELLED: f32 = 0.2;
const THICKEST_TOP: f32 = 0.16;
const SHARE_OF_A_TOP: f32 = 0.4;
const SIDES: u32 = 64;
const ROWS_OF_A_BEVEL: u32 = 3;
const AXES: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub size: [f32; 3],
    pub is_round: bool,
    pub colour: [u8; 3],
    pub top: Option<[u8; 3]>,
    pub glows: f32,
}

fn bevel_of(size: Vec3) -> f32 {
    WIDEST_BEVEL.min(size.min_element() * SHARE_BEVELLED)
}

fn outward(built: &mut Built, corners: [u32; 3]) {
    let [a, b, c] = corners.map(|corner| built.places[corner as usize]);
    let faces = built.normals[corners[0] as usize]
        + built.normals[corners[1] as usize]
        + built.normals[corners[2] as usize];

    let [a_first, second, third] = corners;

    built
        .indices
        .extend(if (b - a).cross(c - a).dot(faces) > 0.0 {
            [a_first, second, third]
        } else {
            [a_first, third, second]
        });
}

fn slab(built: &mut Built, size: Vec3, above: f32) {
    let half = size / 2.0;
    let bevel = bevel_of(size);
    let first = built.places.len() as u32;

    let signs = |corner: u32| {
        Vec3::from_array([0, 1, 2].map(|axis| if corner >> axis & 1 == 0 { -1.0 } else { 1.0 }))
    };
    let at = |corner: u32, axis: u32| first + corner * 3 + axis;

    for corner in 0..8 {
        let signs = signs(corner);

        for axis in AXES {
            let place = signs * (half - Vec3::splat(bevel) + axis * bevel);
            let [right, up] = if axis.y > 0.5 {
                [place.x, place.z]
            } else {
                [place.x + place.z, place.y]
            };

            built.corner(place + Vec3::Y * above, axis * signs, Vec2::new(right, up));
        }
    }

    for axis in 0..3 {
        let [one, other] = [1 << ((axis + 1) % 3), 1 << ((axis + 2) % 3)];

        for side in [0, 1 << axis] {
            let [a, b, c, d] = [0, one, one | other, other].map(|corner| at(side | corner, axis));

            outward(built, [a, b, c]);
            outward(built, [a, c, d]);
        }

        let beside = (axis + 1) % 3;

        for edge in 0..4 {
            let corner = (edge & 1) << axis | (edge >> 1) << beside;
            let along = 1 << ((axis + 2) % 3);

            let [a, b, c, d] = [
                at(corner, axis),
                at(corner | along, axis),
                at(corner | along, beside),
                at(corner, beside),
            ];

            outward(built, [a, b, c]);
            outward(built, [a, c, d]);
        }
    }

    for corner in 0..8 {
        outward(built, [0, 1, 2].map(|axis| at(corner, axis)));
    }
}

fn drum(built: &mut Built, size: Vec3, above: f32) {
    let half = size.y / 2.0;
    let bevel = bevel_of(size);

    let rim = |is_above: bool| {
        (0..=ROWS_OF_A_BEVEL).map(move |row| {
            let turned = row as f32 / ROWS_OF_A_BEVEL as f32 * FRAC_PI_2;
            let (out, up) = if is_above {
                turned.sin_cos()
            } else {
                let (up, out) = turned.sin_cos();

                (out, -up)
            };
            let level = if is_above { half - bevel } else { bevel - half };

            (
                Vec2::new(-bevel + out * bevel, level + up * bevel),
                Vec2::new(out, up),
            )
        })
    };
    let profile: Vec<(Vec2, Vec2)> = rim(true).chain(rim(false)).collect();
    let first = built.places.len() as u32;
    let around = |side: u32| {
        let (x, z) = (side as f32 / SIDES as f32 * TAU).sin_cos();

        Vec3::new(x, 0.0, z)
    };
    let wide = Vec3::new(size.x / 2.0, 0.0, size.z / 2.0);

    for (place, normal) in &profile {
        for side in 0..=SIDES {
            let out = around(side);
            let at = out * (wide + place.x) + Vec3::Y * (place.y + above);

            built.corner(
                at,
                (out * normal.x + Vec3::Y * normal.y).normalize(),
                Vec2::new(side as f32 / SIDES as f32 * size.x * 3.0, place.y),
            );
        }
    }

    let across = SIDES + 1;

    for row in 0..profile.len() as u32 - 1 {
        for side in 0..SIDES {
            let corner = first + row * across + side;

            outward(built, [corner, corner + 1, corner + across + 1]);
            outward(built, [corner, corner + across + 1, corner + across]);
        }
    }

    for (up, y) in [(Vec3::Y, half), (Vec3::NEG_Y, -half)] {
        let middle = built.corner(Vec3::Y * (y + above), up, Vec2::ZERO);

        for side in 0..=SIDES {
            let out = around(side) * (wide - bevel);

            built.corner(out + Vec3::Y * (y + above), up, Vec2::new(out.x, out.z));
        }

        for side in 0..SIDES {
            outward(built, [middle, middle + 1 + side, middle + 2 + side]);
        }
    }
}

impl Block {
    pub fn as_glb(&self) -> Vec<u8> {
        let size = Vec3::from(self.size);
        let shaped = |size: Vec3, above: f32| {
            let mut built = Built::default();

            if self.is_round {
                drum(&mut built, size, above);
            } else {
                slab(&mut built, size, above);
            }

            built
        };
        let whole = |colour: [u8; 3]| Paint {
            colour,
            glows: self.glows,
        };

        let Some(top) = self.top else {
            return painted("block", &[(shaped(size, 0.0), whole(self.colour))]);
        };

        let thick = THICKEST_TOP.min(size.y * SHARE_OF_A_TOP);
        let below = size.with_y(size.y - thick);

        painted(
            "block",
            &[
                (
                    shaped(below, -thick / 2.0),
                    Paint {
                        colour: self.colour,
                        glows: 0.0,
                    },
                ),
                (
                    shaped(size.with_y(thick), (size.y - thick) / 2.0),
                    whole(top),
                ),
            ],
        )
    }
}
