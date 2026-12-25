use std::{f32::consts::TAU, ops::Range};

use glam::{DVec3, Mat3, Quat, Vec3};
use laurus_core::{Besides, Corner, Grid, Hold};
use laurus_render::{Loader, MaterialId, MeshId, Pose, Shape};

pub const SEGMENTS: [u16; 4] = [8, 16, 32, 64];

const APART_AT_REST: f32 = 2.0;
const SIDES: [(f32, u16); 4] = [(0.015, 8), (0.05, 12), (0.15, 16), (f32::INFINITY, 24)];
const BITS_OF_A_COUNT_KEPT: u32 = 4;
const MOST_TIMES: f64 = 4096.0;
pub const PARTS_OF_A_PICTURE: u8 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Round {
    pub segments: u16,
    pub sides: u16,
    pub times_along: u16,
    pub times_round: u16,
    pub begins: u8,
}

pub struct Rings<'a> {
    pub at: &'a [DVec3],
    pub wide: &'a [f32],
}

pub fn sides_of(metres_thick: f32) -> u16 {
    SIDES
        .iter()
        .find(|(most, _)| metres_thick <= *most)
        .map_or(SIDES[0].1, |(_, sides)| *sides)
}

pub fn times_as_told(times: f64) -> u16 {
    let times = times.round().clamp(1.0, MOST_TIMES) as u16;
    let dropped = (u16::BITS - times.leading_zeros()).saturating_sub(BITS_OF_A_COUNT_KEPT);

    (times >> dropped) << dropped
}

fn corner_at(along: f32, [across, up]: [f32; 2]) -> [f32; 3] {
    [along, across, up]
}

impl Round {
    fn ring(self, ring: u16) -> Vec<Corner> {
        let share = f32::from(ring) / f32::from(self.segments);

        (0..=self.sides)
            .map(|side| {
                let round = f32::from(side) / f32::from(self.sides);
                let (up, across) = (round * TAU).sin_cos();

                Corner {
                    position: corner_at(f32::from(ring) * APART_AT_REST, [across, up]),
                    normal: corner_at(0.0, [across, up]),
                    tangent: [0.0, -up, across, 1.0],
                    at: [
                        round * f32::from(self.times_round),
                        share * f32::from(self.times_along)
                            + f32::from(self.begins) / f32::from(PARTS_OF_A_PICTURE),
                    ],
                }
            })
            .collect()
    }

    fn end(self, ring: u16, faces: f32) -> Vec<Corner> {
        let along = f32::from(ring) * APART_AT_REST;
        let as_one_covers = f32::from(self.times_round) / TAU;

        let faced = |at: [f32; 2]| Corner {
            position: corner_at(along, at),
            normal: [faces, 0.0, 0.0],
            tangent: [0.0, 1.0, 0.0, faces],
            at: at.map(|at| at * as_one_covers),
        };

        std::iter::once(faced([0.0; 2]))
            .chain((0..self.sides).map(|side| {
                let (up, across) = (f32::from(side) / f32::from(self.sides) * TAU).sin_cos();

                faced([across, up])
            }))
            .collect()
    }

    fn corners(self) -> Vec<(Corner, u16)> {
        let held = |ring: u16| move |corner: Corner| (corner, ring);
        let last = self.segments;

        (0..=last)
            .flat_map(|ring| self.ring(ring).into_iter().map(held(ring)))
            .chain(self.end(0, -1.0).into_iter().map(held(0)))
            .chain(self.end(last, 1.0).into_iter().map(held(last)))
            .collect()
    }

    fn indices(self) -> Vec<u32> {
        let [segments, sides] = [self.segments, self.sides].map(u32::from);
        let row = sides + 1;

        let round = (0..segments).flat_map(move |ring| {
            (0..sides).flat_map(move |side| {
                let near = ring * row + side;
                let far = near + row;

                [near, near + 1, far, far, near + 1, far + 1]
            })
        });
        let first = (segments + 1) * row;
        let last = first + row;
        let fan = move |middle: u32, turns: bool| {
            (0..sides).flat_map(move |side| {
                let [one, other] = [side, (side + 1) % sides].map(|side| middle + 1 + side);

                if turns {
                    [middle, one, other]
                } else {
                    [middle, other, one]
                }
            })
        };

        round
            .chain(fan(first, false))
            .chain(fan(last, true))
            .collect()
    }

    pub fn laid(self, loader: &mut Loader, material: MaterialId) -> laurus_render::Result<MeshId> {
        let half = f32::from(self.segments) * APART_AT_REST * 0.5;
        let grid = Grid {
            centre: [half, 0.0, 0.0],
            half: half.max(1.0),
        };

        let corners = self.corners();
        let packed: Vec<u8> = corners
            .iter()
            .flat_map(|(corner, _)| grid.packed(corner))
            .collect();
        let holds: Vec<u8> = corners
            .iter()
            .flat_map(|(_, ring)| Hold::strongest([(*ring, 1.0)]).packed())
            .collect();

        loader.mesh(&Shape {
            grid,
            corners: &packed,
            indices: &self.indices(),
            material,
            holds: &holds,
            besides: Besides::NOTHING,
            morphs: &[],
        })
    }
}

impl Rings<'_> {
    fn goes(&self, ring: usize) -> Vec3 {
        let [before, after] =
            [ring.saturating_sub(1), (ring + 1).min(self.at.len() - 1)].map(|ring| self.at[ring]);

        (after - before).normalize_or(DVec3::NEG_Y).as_vec3()
    }

    pub fn frames(&self, from: Vec3) -> Vec<Mat3> {
        let first = self.goes(0);
        let begins = Quat::from_rotation_arc(from, first);

        let mut goes = first;
        let mut across = begins * from.any_orthonormal_vector();

        (0..self.at.len())
            .map(|ring| {
                let next = self.goes(ring);

                across = (Quat::from_rotation_arc(goes, next) * across)
                    .reject_from_normalized(next)
                    .try_normalize()
                    .unwrap_or_else(|| next.any_orthonormal_vector());
                goes = next;

                Mat3::from_cols(next, across, next.cross(across))
            })
            .collect()
    }

    pub fn posed(&self, frames: &[Mat3], rings: Range<usize>, about: DVec3) -> Pose {
        Pose::of(rings.enumerate().map(|(own, ring)| {
            let turned = frames[ring] * self.wide[ring];
            let rests = Vec3::X * (own as f32 * APART_AT_REST);

            let moved = (self.at[ring] - about).as_vec3() - turned * rests;
            let [x, y, z] = [turned.row(0), turned.row(1), turned.row(2)];

            [
                x.extend(moved.x).to_array(),
                y.extend(moved.y).to_array(),
                z.extend(moved.z).to_array(),
            ]
        }))
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec3, Vec3};

    use super::{Rings, Round, times_as_told};

    const ROUND: Round = Round {
        segments: 8,
        sides: 6,
        times_along: 3,
        times_round: 1,
        begins: 0,
    };

    #[test]
    fn every_face_of_a_round_looks_out_of_it() {
        let corners = ROUND.corners();
        let indices = ROUND.indices();
        let at = |corner: u32| Vec3::from(corners[corner as usize].0.position);

        assert_eq!(indices.len(), (8 * 6 * 2 + 6 * 2) * 3);

        for [a, b, c] in indices.as_chunks::<3>().0 {
            let faces = (at(*b) - at(*a)).cross(at(*c) - at(*a));
            let normal = [a, b, c]
                .iter()
                .map(|corner| Vec3::from(corners[**corner as usize].0.normal))
                .sum::<Vec3>();

            assert!(faces.dot(normal) > 0.0, "{a} {b} {c}");
        }
    }

    #[test]
    fn a_count_of_times_is_told_by_few_numbers_that_are_near_it() {
        let mut told: Vec<u16> = (1..=1000)
            .map(|times| times_as_told(f64::from(times)))
            .collect();

        for (times, told) in (1..).zip(&told) {
            assert!(
                f64::from(*told) > f64::from(times) * 0.88,
                "{told} for {times}"
            );
        }

        told.dedup();

        assert_eq!(&told[..16], (1..=16).collect::<Vec<u16>>().as_slice());
        assert!(told.len() < 70, "{}", told.len());
        assert_eq!(times_as_told(0.0), 1);
    }

    #[test]
    fn rings_go_along_and_never_twist() {
        let at: Vec<DVec3> = (0..40)
            .map(|ring| {
                let turned = f64::from(ring) * 0.1;

                DVec3::new(turned.sin(), turned * 0.4, 1.0 - turned.cos())
            })
            .collect();
        let rings = Rings {
            at: &at,
            wide: &[0.01; 40],
        };
        let frames = rings.frames(Vec3::NEG_Y);

        for (ring, frame) in frames.iter().enumerate() {
            assert!((frame.determinant() - 1.0).abs() < 1e-3);
            assert!(frame.x_axis.dot(rings.goes(ring)) > 0.999);
        }

        for two in frames.windows(2) {
            assert!(two[0].y_axis.dot(two[1].y_axis) > 0.99);
        }
    }
}
