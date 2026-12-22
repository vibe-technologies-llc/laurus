use glam::Vec3;
use laurus_core::{Morph, PackedShift, Shift};

use super::leaning;

const NOT_MOVED: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moved {
    pub place: Vec3,
    pub normal: Vec3,
    pub tangent: Vec3,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moves {
    corners: Vec<u32>,
    by: Vec<Moved>,
}

pub type OfAMorph = (u32, PackedShift);

#[derive(Clone, Default)]
pub struct Shifted {
    ends: Vec<u32>,
    held: Vec<OfAMorph>,
}

pub struct Spread<'a> {
    pub places: &'a [[f32; 3]],
    pub normals: &'a [Vec3],
    pub at: &'a [[f32; 2]],
}

fn turned_about(normals: [Vec3; 2], tangents: [Vec3; 2]) -> f32 {
    let [rest, normal] = normals;
    let [from, to] = tangents;

    let from = from.reject_from_normalized(rest);

    let [from, to] = [from, to].map(|tangent| tangent.reject_from_normalized(normal));

    normal.dot(from.cross(to)).atan2(from.dot(to))
}

impl Moved {
    fn is_anything(&self) -> bool {
        *self != Self::default()
    }
}

impl Moves {
    pub fn of(all: impl IntoIterator<Item = Moved>) -> Self {
        let (corners, by) = (0..)
            .zip(all)
            .filter(|(_, moved)| moved.is_anything())
            .unzip();

        Self { corners, by }
    }

    pub fn unshared(&self, corners: usize, indices: &[u32]) -> Self {
        let mut slots = vec![NOT_MOVED; corners];

        for (slot, corner) in (0..).zip(&self.corners) {
            slots[*corner as usize] = slot;
        }

        let (corners, by) = (0..)
            .zip(indices)
            .filter_map(|(corner, index)| {
                let slot = slots[*index as usize];

                Some((corner, *self.by.get(slot as usize)?))
            })
            .unzip();

        Self { corners, by }
    }

    pub const fn bytes(&self) -> usize {
        size_of_val(self.by.as_slice())
    }

    fn all(&self, corners: usize) -> Vec<Moved> {
        let mut all = vec![Moved::default(); corners];

        for (corner, by) in self.corners.iter().zip(&self.by) {
            all[*corner as usize] = *by;
        }

        all
    }

    fn places(all: &[Moved], places: &[[f32; 3]]) -> Vec<[f32; 3]> {
        all.iter()
            .zip(places)
            .map(|(moved, place)| (Vec3::from(*place) + moved.place).to_array())
            .collect()
    }

    pub fn with_flat_normals(&self, places: &[[f32; 3]], normals: &[Vec3]) -> Self {
        let mut all = self.all(places.len());

        let moved = leaning::flat_normals(&Self::places(&all, places));

        for ((moves, normal), moved) in all.iter_mut().zip(normals).zip(moved) {
            moves.normal = moved - *normal;
        }

        Self::of(all)
    }

    pub fn with_tangents(&self, spread: &Spread<'_>, tangents: &[[f32; 4]]) -> Self {
        let mut all = self.all(spread.places.len());

        let normals: Vec<Vec3> = all
            .iter()
            .zip(spread.normals)
            .map(|(moved, normal)| (*normal + moved.normal).normalize_or(*normal))
            .collect();

        let moved = leaning::tangents(&Self::places(&all, spread.places), &normals, spread.at);

        for ((moves, tangent), moved) in all.iter_mut().zip(tangents).zip(moved) {
            let [tangent, moved] = [*tangent, moved].map(|[x, y, z, _]| Vec3::new(x, y, z));

            moves.tangent = moved - tangent;
        }

        Self::of(all)
    }

    pub fn as_a_morph(&self, normals: &[Vec3], tangents: Option<&[[f32; 4]]>) -> Morph {
        let shifts: Vec<(u32, Shift)> = self
            .corners
            .iter()
            .zip(&self.by)
            .map(|(corner, moved)| {
                let index = *corner as usize;
                let normal = normals.get(index).copied().unwrap_or(Vec3::Y);
                let leans = (normal + moved.normal).normalize_or(normal);

                let turn = tangents
                    .and_then(|tangents| tangents.get(index))
                    .filter(|_| moved.tangent != Vec3::ZERO)
                    .map_or(0.0, |[x, y, z, _]| {
                        let tangent = Vec3::new(*x, *y, *z);

                        turned_about([normal, leans], [tangent, tangent + moved.tangent])
                    });

                (
                    *corner,
                    Shift {
                        place: moved.place.to_array(),
                        normal: moved.normal.to_array(),
                        turn,
                    },
                )
            })
            .collect();

        Morph::of(&shifts)
    }
}

impl Shifted {
    pub fn each_corner_of(corners: usize, morphs: &[Morph]) -> Self {
        let mut ends = vec![0_u32; corners];

        for corner in morphs.iter().flat_map(|morph| &morph.corners) {
            ends[*corner as usize] += 1;
        }

        let mut end = 0;

        for corner in &mut ends {
            end += *corner;
            *corner = end;
        }

        let mut held = vec![OfAMorph::default(); end as usize];
        let mut next = ends.clone();

        for (number, morph) in morphs.iter().enumerate().rev() {
            for (corner, shift) in morph.corners.iter().zip(&morph.shifts) {
                let next = &mut next[*corner as usize];

                *next -= 1;
                held[*next as usize] = (number as u32, *shift);
            }
        }

        Self { ends, held }
    }

    pub fn of_corner(&self, corner: usize) -> &[OfAMorph] {
        let end = |corner: usize| self.ends.get(corner).map_or(0, |end| *end as usize);
        let from = corner.checked_sub(1).map_or(0, end);

        self.held.get(from..end(corner)).unwrap_or_default()
    }

    pub fn go_together(&self, one: usize, other: usize) -> bool {
        let [one, other] = [one, other].map(|corner| {
            self.of_corner(corner)
                .iter()
                .map(|(number, [first, second, _])| (*number, *first, *second as u16))
                .filter(|(_, first, last)| (*first, *last) != (0, 0))
        });

        one.eq(other)
    }

    pub fn takes(&mut self, shifts: &[OfAMorph]) {
        self.held.extend_from_slice(shifts);
        self.ends.push(self.held.len() as u32);
    }

    pub const fn is_empty(&self) -> bool {
        self.held.is_empty()
    }
}
