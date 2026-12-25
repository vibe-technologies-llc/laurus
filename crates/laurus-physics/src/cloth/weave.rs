use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap, HashMap},
    num::NonZeroU16,
};

use glam::Vec3;

use super::upon::{mean, of_the_triangle};

pub const MOST_CORNERS_OF_A_CLOTH: usize = 8192;

const SHARE_OF_THE_REACH_THAT_IS_ONE_CORNER: f32 = 2e-5;
const NOWHERE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum Unwoven {
    #[error("it has no triangles")]
    HasNoTriangles,
    #[error("a corner of it stands nowhere")]
    NotFinite,
    #[error(
        "it has {corners} corners and a cloth has {} at most",
        MOST_CORNERS_OF_A_CLOTH
    )]
    TooManyCorners { corners: usize },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Thread {
    pub between: [u32; 2],
    pub length: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Weave {
    pub(super) rest: Vec<Vec3>,
    pub(super) facing: Vec<Vec3>,
    pub(super) along: Vec<u32>,
    pub(super) areas: Vec<f32>,
    pub(super) triangles: Vec<[u32; 3]>,
    pub(super) strands: Vec<[u32; 2]>,
    pub(super) threads: Vec<Thread>,
    pub(super) slants: Vec<Thread>,
    pub(super) folds: Vec<Thread>,
    pub(super) longest_thread: f32,
    pub(super) middles: Vec<Vec3>,
    stands_for: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Tether {
    pub to: u32,
    pub length: f32,
}

struct Welded {
    rest: Vec<Vec3>,
    stands_for: Vec<u32>,
}

fn welded(points: &[[f32; 3]]) -> Welded {
    let (least, most) = points
        .iter()
        .map(|point| Vec3::from(*point))
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(least, most), at| {
            (least.min(at), most.max(at))
        });

    let near = ((most - least).max_element() * SHARE_OF_THE_REACH_THAT_IS_ONE_CORNER)
        .max(f32::MIN_POSITIVE);
    let cell = near * 2.0;

    let mut rest: Vec<Vec3> = Vec::new();
    let mut cells: HashMap<[i32; 3], Vec<u32>> = HashMap::new();

    let stands_for = points
        .iter()
        .map(|point| {
            let at = Vec3::from(*point);
            let around = |by: f32| {
                ((at - least + by) / cell)
                    .floor()
                    .to_array()
                    .map(|x| x as i32)
            };
            let [low, high] = [around(-near), around(near)];

            for x in low[0]..=high[0] {
                for y in low[1]..=high[1] {
                    for z in low[2]..=high[2] {
                        let known = cells.get(&[x, y, z]).into_iter().flatten();

                        for corner in known {
                            if rest[*corner as usize].distance(at) <= near {
                                return *corner;
                            }
                        }
                    }
                }
            }

            let corner = rest.len() as u32;

            rest.push(at);
            cells.entry(around(0.0)).or_default().push(corner);

            corner
        })
        .collect();

    Welded { rest, stands_for }
}

fn edge(one: u32, other: u32) -> [u32; 2] {
    [one.min(other), one.max(other)]
}

impl Weave {
    pub fn of(points: &[[f32; 3]], triangles: &[[u32; 3]]) -> Result<Self, Unwoven> {
        if !points.as_flattened().iter().all(|part| part.is_finite()) {
            return Err(Unwoven::NotFinite);
        }

        let Welded { rest, stands_for } = welded(points);

        if rest.len() > MOST_CORNERS_OF_A_CLOTH {
            return Err(Unwoven::TooManyCorners {
                corners: rest.len(),
            });
        }

        let corner = |of: u32| stands_for.get(of as usize).copied();
        let triangles: Vec<[u32; 3]> = triangles
            .iter()
            .filter_map(|[a, b, c]| Some([corner(*a)?, corner(*b)?, corner(*c)?]))
            .filter(|[a, b, c]| a != b && b != c && c != a)
            .collect();

        if triangles.is_empty() {
            return Err(Unwoven::HasNoTriangles);
        }

        let mut facing = vec![Vec3::ZERO; rest.len()];
        let mut areas = vec![0.0; rest.len()];
        let mut across: BTreeMap<[u32; 2], Vec<u32>> = BTreeMap::new();

        for [a, b, c] in &triangles {
            let [at, right, up] = [a, b, c].map(|corner| rest[*corner as usize]);

            let faces = (right - at).cross(up - at) * 0.5;

            for corner in [a, b, c] {
                facing[*corner as usize] += faces;
                areas[*corner as usize] += faces.length() / 3.0;
            }

            for (one, other, opposite) in [(a, b, c), (b, c, a), (c, a, b)] {
                across
                    .entry(edge(*one, *other))
                    .or_default()
                    .push(*opposite);
            }
        }

        let long = |one: u32, other: u32| rest[one as usize].distance(rest[other as usize]);
        let thread = |between: [u32; 2]| Thread {
            between,
            length: long(between[0], between[1]),
        };

        let mut along = vec![NOWHERE; rest.len()];
        let mut threads = Vec::new();
        let mut slants = Vec::new();
        let mut folds = Vec::new();

        for ([one, other], opposites) in &across {
            let own = thread([*one, *other]);
            let is_the_longest = |opposite: &u32| {
                long(*one, *opposite) < own.length && long(*other, *opposite) < own.length
            };
            let slants_across_a_square =
                opposites.len() == 2 && opposites.iter().all(is_the_longest);

            if slants_across_a_square {
                slants.push(own);
            } else {
                threads.push(own);
            }

            if let [near, far] = opposites[..]
                && near != far
            {
                folds.push(thread([near, far]));
            }

            for (corner, toward) in [(one, other), (other, one)] {
                let known = &mut along[*corner as usize];

                if *known == NOWHERE {
                    *known = *toward;
                }
            }
        }

        for (corner, along) in along.iter_mut().enumerate() {
            if *along == NOWHERE {
                *along = corner as u32;
            }
        }

        let facing = facing
            .into_iter()
            .map(|faces| faces.normalize_or(Vec3::Z))
            .collect();

        let longest_thread = threads
            .iter()
            .map(|thread: &Thread| thread.length)
            .fold(0.0, f32::max);

        let middles = triangles
            .iter()
            .map(|triangle| mean(of_the_triangle(*triangle, &rest)))
            .collect();

        Ok(Self {
            longest_thread,
            middles,
            rest,
            facing,
            along,
            areas,
            triangles,
            strands: Vec::new(),
            threads,
            slants,
            folds,
            stands_for,
        })
    }

    pub fn strand(strands: NonZeroU16) -> Self {
        let many = u32::from(strands.get());
        let long = 1.0 / many as f32;

        Self::strung_out(
            (0..=many).map(|corner| corner as f32 * long).collect(),
            |[one, other]| long * (other - one) as f32,
        )
    }

    pub fn strand_of(shares: &[f32]) -> Self {
        Self::strung_out(shares.to_vec(), |[one, other]| {
            shares[other as usize] - shares[one as usize]
        })
    }

    fn strung_out(shares: Vec<f32>, apart_along: impl Fn([u32; 2]) -> f32) -> Self {
        let many = shares.len() as u32 - 1;
        let last = many;

        let rest: Vec<Vec3> = shares.into_iter().map(|share| Vec3::X * share).collect();
        let areas = (0..=many)
            .map(|corner| {
                let before = corner
                    .checked_sub(1)
                    .map_or(0.0, |before| apart_along([before, corner]));
                let after = if corner == last {
                    0.0
                } else {
                    apart_along([corner, corner + 1])
                };

                (before + after) * 0.5
            })
            .collect();
        let apart = |many_apart: u32| {
            (many_apart..=last)
                .map(|corner| Thread {
                    between: [corner - many_apart, corner],
                    length: apart_along([corner - many_apart, corner]),
                })
                .collect::<Vec<Thread>>()
        };
        let threads = apart(1);
        let longest_thread = threads
            .iter()
            .map(|thread| thread.length)
            .fold(0.0, f32::max);

        Self {
            facing: vec![Vec3::Z; rest.len()],
            along: (0..=many).map(|corner| (corner + 1).min(last)).collect(),
            areas,
            triangles: Vec::new(),
            strands: threads.iter().map(|thread| thread.between).collect(),
            folds: apart(2),
            threads,
            slants: Vec::new(),
            longest_thread,
            middles: Vec::new(),
            stands_for: (0..=many).collect(),
            rest,
        }
    }

    pub const fn is_a_strand(&self) -> bool {
        !self.strands.is_empty()
    }

    pub(super) const fn measure(&self, scale: f32) -> f32 {
        if self.is_a_strand() {
            scale
        } else {
            scale * scale
        }
    }

    pub fn corners(&self) -> usize {
        self.rest.len()
    }

    pub fn stands_for(&self) -> &[u32] {
        &self.stands_for
    }

    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }

    pub fn at_rest(&self) -> &[Vec3] {
        &self.rest
    }

    pub(super) fn tethered(&self, pinned: &[u32]) -> Vec<Option<Tether>> {
        let mut beside: Vec<Vec<(u32, f32)>> = vec![Vec::new(); self.rest.len()];

        for Thread {
            between: [one, other],
            length,
        } in self.threads.iter().chain(&self.slants)
        {
            beside[*one as usize].push((*other, *length));
            beside[*other as usize].push((*one, *length));
        }

        let mut tethers: Vec<Option<Tether>> = vec![None; self.rest.len()];
        let mut nearest = BinaryHeap::new();

        for corner in pinned {
            tethers[*corner as usize] = Some(Tether {
                to: *corner,
                length: 0.0,
            });
            nearest.push(Reverse((0_u32, *corner)));
        }

        while let Some(Reverse((bits, corner))) = nearest.pop() {
            let Some(tether) = tethers[corner as usize] else {
                continue;
            };

            if tether.length.to_bits() != bits {
                continue;
            }

            for (next, length) in &beside[corner as usize] {
                let reaches = tether.length + length;
                let known = &mut tethers[*next as usize];

                if known.is_none_or(|known| reaches < known.length) {
                    *known = Some(Tether {
                        to: tether.to,
                        length: reaches,
                    });
                    nearest.push(Reverse((reaches.to_bits(), *next)));
                }
            }
        }

        tethers
    }
}

#[cfg(test)]
pub(super) mod tests {
    use glam::Vec3;

    use super::{MOST_CORNERS_OF_A_CLOTH, Unwoven, Weave};

    pub fn sheet(across: u32, down: u32, step: f32) -> Weave {
        let row = across + 1;
        let points: Vec<[f32; 3]> = (0..row * (down + 1))
            .map(|corner| {
                [
                    (corner % row) as f32 * step,
                    -((corner / row) as f32) * step,
                    0.0,
                ]
            })
            .collect();
        let triangles: Vec<[u32; 3]> = (0..across * down)
            .flat_map(|square| {
                let first = square / across * row + square % across;

                [
                    [first, first + row, first + 1],
                    [first + 1, first + row, first + row + 1],
                ]
            })
            .collect();

        Weave::of(&points, &triangles).expect("a sheet")
    }

    #[test]
    fn corners_of_a_mesh_that_stand_in_one_place_are_one_corner_of_the_cloth() {
        let points = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1e-6, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 1e-6],
        ];

        let weave = Weave::of(&points, &[[0, 1, 2], [3, 4, 5]]).expect("a cloth");

        assert_eq!(weave.corners(), 4);
        assert_eq!(weave.stands_for(), [0, 1, 2, 1, 3, 2]);
        assert_eq!(weave.threads.len(), 4);
        assert_eq!(weave.slants.len(), 1);
        assert_eq!(weave.folds.len(), 1);
        assert!((weave.areas.iter().sum::<f32>() - 1.0).abs() < 1e-3);
        assert!(
            weave
                .facing
                .iter()
                .all(|faces| faces.distance(Vec3::Z) < 1e-3)
        );
    }

    #[test]
    fn a_corner_is_tethered_as_far_as_the_threads_go_to_the_nearest_that_is_held() {
        let weave = sheet(4, 1, 0.5);
        let tethers = weave.tethered(&[0]);

        let lengths: Vec<f32> = tethers
            .iter()
            .map(|tether| tether.expect("it hangs together").length)
            .collect();

        assert_eq!(lengths[..5], [0.0, 0.5, 1.0, 1.5, 2.0]);
        assert!(tethers.iter().flatten().all(|tether| tether.to == 0));
        assert!(weave.tethered(&[]).iter().all(Option::is_none));
    }

    #[test]
    fn what_is_no_cloth_is_refused() {
        let many = vec![[0.0, 0.0, 0.0]; 3];
        let row: Vec<[f32; 3]> = (0..=MOST_CORNERS_OF_A_CLOTH)
            .map(|corner| [corner as f32, 0.0, 0.0])
            .collect();

        assert_eq!(Weave::of(&many, &[[0, 1, 2]]), Err(Unwoven::HasNoTriangles));
        assert_eq!(
            Weave::of(&[[f32::NAN, 0.0, 0.0]], &[]),
            Err(Unwoven::NotFinite)
        );
        assert_eq!(
            Weave::of(&row, &[[0, 1, 2]]),
            Err(Unwoven::TooManyCorners {
                corners: MOST_CORNERS_OF_A_CLOTH + 1
            })
        );
    }
}
