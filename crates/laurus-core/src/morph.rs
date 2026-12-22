use std::f32::consts::PI;

use crate::Corner;

pub const WORDS_OF_A_SHIFT: usize = 3;

const MOST_OF_A_PLACE: f32 = i16::MAX as f32;
const MOST_OF_TWELVE_BITS: f32 = 2047.0;
const TWELVE_BITS: u64 = 0xFFF;

pub type PackedShift = [u32; WORDS_OF_A_SHIFT];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shift {
    pub place: [f32; 3],
    pub normal: [f32; 3],
    pub turn: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Morph {
    pub farthest: f32,
    pub tilts_at_most: f32,
    pub corners: Vec<u32>,
    pub shifts: Vec<PackedShift>,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit_or(of: [f32; 3], other: [f32; 3]) -> [f32; 3] {
    let length = dot(of, of).sqrt();

    if length.is_finite() && length > 0.0 {
        of.map(|part| part / length)
    } else {
        other
    }
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn largest(of: impl IntoIterator<Item = [f32; 3]>) -> f32 {
    of.into_iter()
        .flatten()
        .filter(|part| part.is_finite())
        .fold(0.0, |most, part| most.max(part.abs()))
}

fn stepped(part: f32, most: f32, steps: f32) -> i32 {
    let share = part / most;

    if share.is_finite() {
        (share.clamp(-1.0, 1.0) * steps).round() as i32
    } else {
        0
    }
}

const fn twelve_bits_of(packed: u64, from: usize) -> f32 {
    let shifted = (packed << (64 - 12 - from)) as i64;

    (shifted >> (64 - 12)) as f32
}

impl Shift {
    pub fn packed(&self, farthest: f32, tilts_at_most: f32) -> PackedShift {
        let [x, y, z] = self
            .place
            .map(|part| stepped(part, farthest, MOST_OF_A_PLACE) as u16);
        let normal = self
            .normal
            .map(|part| stepped(part, tilts_at_most, MOST_OF_TWELVE_BITS));
        let turn = stepped(self.turn, PI, MOST_OF_TWELVE_BITS);

        let leaning = normal
            .into_iter()
            .chain([turn])
            .enumerate()
            .fold(0, |all, (index, part)| {
                all | (part as u64 & TWELVE_BITS) << (index * 12)
            });

        [
            u32::from(x) | u32::from(y) << 16,
            u32::from(z) | (leaning as u32) << 16,
            (leaning >> 16) as u32,
        ]
    }

    pub fn unpacked(packed: PackedShift, farthest: f32, tilts_at_most: f32) -> Self {
        let [first, second, third] = packed;
        let place = |bits: u32| f32::from(bits as u16 as i16) / MOST_OF_A_PLACE * farthest;

        let leaning = u64::from(second >> 16) | u64::from(third) << 16;
        let part = |index: usize| twelve_bits_of(leaning, index * 12) / MOST_OF_TWELVE_BITS;

        Self {
            place: [place(first), place(first >> 16), place(second)],
            normal: [0, 1, 2].map(|axis| part(axis) * tilts_at_most),
            turn: part(3) * PI,
        }
    }
}

impl Shift {
    #[must_use]
    pub fn and(&self, other: &Self, weight: f32) -> Self {
        let with = |one: [f32; 3], other: [f32; 3]| {
            [0, 1, 2].map(|axis: usize| one[axis] + other[axis] * weight)
        };

        Self {
            place: with(self.place, other.place),
            normal: with(self.normal, other.normal),
            turn: self.turn + other.turn * weight,
        }
    }

    pub fn moves(&self, corner: &Corner) -> Corner {
        let leaning = [0, 1, 2].map(|axis| corner.normal[axis] + self.normal[axis]);
        let normal = unit_or(leaning, corner.normal);
        let [x, y, z, handed] = corner.tangent;

        let along = [x, y, z];
        let out_of_it = dot(along, normal);

        let along = unit_or(
            [0, 1, 2].map(|axis| along[axis] - normal[axis] * out_of_it),
            along,
        );
        let aside = cross(normal, along);
        let (sine, cosine) = self.turn.sin_cos();

        let [x, y, z] = [0, 1, 2].map(|axis| along[axis] * cosine + aside[axis] * sine);

        Corner {
            position: [0, 1, 2].map(|axis| corner.position[axis] + self.place[axis]),
            normal,
            tangent: [x, y, z, handed],
            at: corner.at,
        }
    }
}

impl Morph {
    pub fn of(shifts: &[(u32, Shift)]) -> Self {
        let farthest = largest(shifts.iter().map(|(_, shift)| shift.place));
        let tilts_at_most = largest(shifts.iter().map(|(_, shift)| shift.normal));

        let (corners, shifts) = shifts
            .iter()
            .map(|(corner, shift)| (*corner, shift.packed(farthest, tilts_at_most)))
            .filter(|(_, shift)| *shift != [0; WORDS_OF_A_SHIFT])
            .unzip();

        Self {
            farthest,
            tilts_at_most,
            corners,
            shifts,
        }
    }

    pub const fn is_still(&self) -> bool {
        self.corners.is_empty()
    }

    pub fn each(&self) -> impl Iterator<Item = (u32, Shift)> {
        self.corners
            .iter()
            .zip(&self.shifts)
            .map(|(corner, shift)| {
                (
                    *corner,
                    Shift::unpacked(*shift, self.farthest, self.tilts_at_most),
                )
            })
    }

    pub fn is_for(&self, corners: usize) -> bool {
        self.corners.len() == self.shifts.len()
            && self.corners.is_sorted_by(|one, next| one < next)
            && self
                .corners
                .last()
                .is_none_or(|last| (*last as usize) < corners)
            && [self.farthest, self.tilts_at_most]
                .iter()
                .all(|most| most.is_finite() && *most >= 0.0)
    }

    pub fn bytes(&self) -> usize {
        size_of_val(&self.corners[..]) + size_of_val(&self.shifts[..])
    }
}

#[cfg(test)]
mod tests {
    use super::{Morph, PI, Shift};
    use crate::Corner;

    fn shifts() -> Vec<(u32, Shift)> {
        (0..200_u8)
            .map(|step| {
                let along = f32::from(step) / 199.0 * 2.0 - 1.0;

                (
                    u32::from(step) * 3,
                    Shift {
                        place: [along * 0.3, -along * 0.02, (along * 9.0).sin() * 0.1],
                        normal: [-along, along * 0.5, (along * 5.0).cos()],
                        turn: along * PI,
                    },
                )
            })
            .collect()
    }

    #[test]
    fn a_shift_comes_back_within_a_step_of_what_it_was() {
        let shifts = shifts();
        let morph = Morph::of(&shifts);

        assert_eq!(morph.corners.len(), shifts.len());
        assert!(morph.is_for(598) && !morph.is_for(597));

        for ((corner, was), (of, is)) in shifts.iter().zip(morph.each()) {
            let near = |one: [f32; 3], other: [f32; 3], step: f32| {
                one.iter()
                    .zip(other)
                    .all(|(one, other)| (one - other).abs() <= step)
            };

            assert_eq!(*corner, of);
            assert!(near(was.place, is.place, 0.3 / 32_767.0), "{was:?} {is:?}");
            assert!(near(was.normal, is.normal, 1.0 / 2047.0), "{was:?} {is:?}");
            assert!((was.turn - is.turn).abs() < PI / 2047.0, "{was:?} {is:?}");
        }
    }

    #[test]
    fn what_shifts_say_between_them_moves_a_corner_and_leaves_its_frame_square() {
        let corner = Corner {
            position: [1.0, 2.0, 3.0],
            normal: [0.0, 0.0, 1.0],
            tangent: [1.0, 0.0, 0.0, -1.0],
            at: [0.25, 0.5],
        };
        let leans = Shift {
            place: [0.0, 0.0, 2.0],
            normal: [1.0, 0.0, 0.0],
            turn: 0.0,
        };
        let turns = Shift {
            place: [4.0, 0.0, 0.0],
            normal: [0.0; 3],
            turn: PI,
        };
        let near = |one: &[f32], other: &[f32]| {
            one.iter()
                .zip(other)
                .all(|(one, other)| (one - other).abs() < 1e-6)
        };

        let both = Shift::default().and(&leans, 1.0).and(&turns, 0.5);
        let moved = both.moves(&corner);
        let half = 0.5_f32.sqrt();

        assert!(near(&moved.position, &[3.0, 2.0, 5.0]), "{moved:?}");
        assert!(near(&moved.normal, &[half, 0.0, half]), "{moved:?}");
        assert!(near(&moved.tangent, &[0.0, 1.0, 0.0, -1.0]), "{moved:?}");
        assert_eq!(moved.at, corner.at);
        assert_eq!(Shift::default().moves(&corner), corner);
    }

    #[test]
    fn a_corner_a_morph_does_not_move_is_not_kept_by_it() {
        let moved = Shift {
            place: [0.0, 1.0, 0.0],
            ..Shift::default()
        };
        let hardly = Shift {
            place: [1e-6, 0.0, 0.0],
            ..Shift::default()
        };

        let morph = Morph::of(&[(0, Shift::default()), (4, moved), (7, hardly)]);
        let still = Morph::of(&[(3, Shift::default())]);

        assert_eq!(morph.corners, [4]);
        assert!(!morph.is_still());
        assert!(still.is_still() && still.is_for(0));
    }

    #[test]
    fn what_is_not_finite_moves_nothing() {
        let morph = Morph::of(&[(
            0,
            Shift {
                place: [f32::NAN, f32::INFINITY, 2.0],
                normal: [f32::NEG_INFINITY; 3],
                turn: f32::NAN,
            },
        )]);

        let (_, shift) = morph.each().next().expect("one that moves");

        assert_eq!(shift.place, [0.0, 0.0, 2.0]);
        assert_eq!(shift.normal, [0.0; 3]);
        assert!(shift.turn.abs() < f32::EPSILON);
    }
}
