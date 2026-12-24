use std::collections::BTreeMap;

use glam::Vec3;

use super::polygon::facing;

const FOLDED_FROM_DEGREES: f32 = 40.0;
const MOST_COMPARED_ROUND_A_PLACE: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Smoothing {
    Flat,
    Group(u32),
    WhereItHardlyFolds,
}

pub struct Faces<'a> {
    pub places: &'a [Vec3],
    pub corners: &'a [u32],
    pub ends: &'a [u32],
    pub smoothing: &'a [Smoothing],
}

#[derive(Clone, Copy)]
struct Meeting {
    face: u32,
    angle: f32,
}

pub fn angle_at(before: Vec3, at: Vec3, after: Vec3) -> f32 {
    let [one, other] = [before - at, after - at].map(|way| way.normalize_or_zero());

    one.cross(other).length().atan2(one.dot(other))
}

impl Faces<'_> {
    fn each(&self) -> impl Iterator<Item = (usize, &[u32])> {
        let begins = [0].into_iter().chain(self.ends.iter().copied());

        begins
            .zip(self.ends)
            .map(|(from, to)| &self.corners[from as usize..*to as usize])
            .enumerate()
    }

    fn facings(&self) -> Vec<Vec3> {
        let mut around = Vec::new();

        self.each()
            .map(|(_, corners)| {
                around.clear();
                around.extend(corners.iter().map(|place| self.places[*place as usize]));

                facing(&around).normalize_or_zero()
            })
            .collect()
    }

    fn meetings(&self) -> (Vec<u32>, Vec<Meeting>) {
        let mut begins = vec![0_u32; self.places.len() + 1];

        for place in self.corners {
            begins[*place as usize + 1] += 1;
        }

        for at in 1..begins.len() {
            begins[at] += begins[at - 1];
        }

        let mut next = begins.clone();
        let mut meetings = vec![
            Meeting {
                face: 0,
                angle: 0.0
            };
            self.corners.len()
        ];

        for (face, corners) in self.each() {
            let count = corners.len();
            let place = |at: usize| self.places[corners[at % count] as usize];

            for (at, corner) in corners.iter().enumerate() {
                let slot = &mut next[*corner as usize];

                meetings[*slot as usize] = Meeting {
                    face: face as u32,
                    angle: angle_at(place(at + count - 1), place(at), place(at + 1)),
                };
                *slot += 1;
            }
        }

        (begins, meetings)
    }

    fn round_crowded_places(
        &self,
        facings: &[Vec3],
        begins: &[u32],
        meetings: &[Meeting],
    ) -> BTreeMap<(u32, Smoothing), Vec3> {
        let mut sums = BTreeMap::new();
        let crowded = (0..self.places.len() as u32).filter(|place| {
            let [from, to] = [0, 1].map(|more| begins[*place as usize + more] as usize);

            to - from > MOST_COMPARED_ROUND_A_PLACE
        });

        for place in crowded {
            let [from, to] = [0, 1].map(|more| begins[place as usize + more] as usize);

            for Meeting { face, angle } in &meetings[from..to] {
                *sums
                    .entry((place, self.smoothing[*face as usize]))
                    .or_insert(Vec3::ZERO) += facings[*face as usize] * *angle;
            }
        }

        sums
    }

    pub fn normals(&self) -> Vec<Vec3> {
        let facings = self.facings();
        let (begins, meetings) = self.meetings();

        let crowded = self.round_crowded_places(&facings, &begins, &meetings);
        let hardly = FOLDED_FROM_DEGREES.to_radians().cos();

        let mut normals = Vec::with_capacity(self.corners.len());

        for (face, corners) in self.each() {
            let own = facings[face];
            let smoothing = self.smoothing[face];

            for place in corners {
                let [from, to] = [0, 1].map(|more| begins[*place as usize + more] as usize);

                let meet = &meetings[from..to];

                let goes_with = |other: usize| match smoothing {
                    Smoothing::Flat => false,
                    Smoothing::Group(_) => self.smoothing[other] == smoothing,

                    Smoothing::WhereItHardlyFolds => {
                        self.smoothing[other] == smoothing && facings[other].dot(own) >= hardly
                    }
                };
                let sum: Vec3 = match crowded.get(&(*place, smoothing)) {
                    _ if smoothing == Smoothing::Flat => Vec3::ZERO,
                    Some(sum) => *sum,

                    None => meet
                        .iter()
                        .filter(|meeting| goes_with(meeting.face as usize))
                        .map(|meeting| facings[meeting.face as usize] * meeting.angle)
                        .sum(),
                };

                normals.push(sum.try_normalize().unwrap_or(own.normalize_or(Vec3::Y)));
            }
        }

        normals
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::{Faces, Smoothing};

    const TENT: [Vec3; 6] = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(1.0, 1.0, 1.0),
        Vec3::new(1.0, 1.0, 0.0),
        Vec3::new(2.0, 0.0, 1.0),
        Vec3::new(2.0, 0.0, 0.0),
    ];

    fn at_the_ridge(places: &[Vec3], smoothing: [Smoothing; 2]) -> [Vec3; 2] {
        let normals = Faces {
            places,
            corners: &[0, 1, 2, 3, 3, 2, 4, 5],
            ends: &[4, 8],
            smoothing: &smoothing,
        }
        .normals();

        [normals[3], normals[4]]
    }

    #[test]
    fn a_ridge_is_smooth_where_a_group_or_a_gentle_fold_says_so_and_sharp_elsewhere() {
        let steep = TENT;
        let gentle = TENT.map(|place| place * Vec3::new(1.0, 0.2, 1.0));
        let is_smooth = |places: &[Vec3], smoothing| {
            let [one, other] = at_the_ridge(places, smoothing);

            (one - Vec3::Y).length() < 1e-5 && (other - Vec3::Y).length() < 1e-5
        };

        assert!(is_smooth(&steep, [Smoothing::Group(3); 2]));
        assert!(is_smooth(&gentle, [Smoothing::WhereItHardlyFolds; 2]));

        for sharp in [
            [Smoothing::Flat; 2],
            [Smoothing::Group(1), Smoothing::Group(2)],
            [Smoothing::Group(1), Smoothing::Flat],
            [Smoothing::WhereItHardlyFolds; 2],
        ] {
            let [one, other] = at_the_ridge(&steep, sharp);

            assert!((one - Vec3::new(-0.707, 0.707, 0.0)).length() < 1e-3);
            assert!((other - Vec3::new(0.707, 0.707, 0.0)).length() < 1e-3);
        }
    }
}
