use std::iter;

use glam::Vec3;

use super::{met::held_back, weave::Weave};

const METRES_LOOKED_AHEAD: f32 = 0.01;
pub(super) const MOST_LAYERS_NEAR_IN_A_STEP: f32 = 0.04;
const METRES_LAYERS_PART_IN_A_STEP: f32 = 0.004;
const MOST_MET_BY_A_CORNER: usize = 8;
const THREADS_ACROSS_A_CELL: f32 = 2.5;
const SHARE_OF_ITS_REST_AT_WHICH_IT_IS_FOLDED: f32 = 0.7;
const MOST_CELLS_A_CORNER: usize = 4;
const MOST_TIMES_CELLS_GROW: usize = 32;
const SMALLEST_CELL: f32 = 0.01;
const LEAST_OF_A_FACE: f32 = 1e-12;
const LEAST_LIGHTNESS: f32 = 1e-9;
const NOWHERE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Upon {
    corner: u32,
    triangle: u32,
    away: f32,
    side: f32,
    least: f32,
    deepest: f32,
}

#[derive(Clone, Copy)]
pub(super) struct Felt<'a> {
    pub at: &'a [Vec3],
    pub speeds: &'a [Vec3],
    pub lightness: &'a [f32],
    pub weave: &'a Weave,
    pub scale: f32,
    pub thick: f32,
    pub seconds: f32,
    pub farthest_ahead: f32,
}

#[derive(Clone, Copy)]
struct Held {
    at: Vec3,
    corner: u32,
}

pub(super) struct Corners {
    cell: f32,
    least: Vec3,
    across: [usize; 3],
    begins: Vec<u32>,
    held: Vec<Held>,
    drifts: Vec3,
    fastest: f32,
}

struct Nearest {
    on: Vec3,
    shares: [f32; 3],
    is_within: bool,
}

struct Parted {
    toward: Vec3,
    by: f32,
    shares: [f32; 3],
}

fn nearest_on(at: Vec3, [a, b, c]: [Vec3; 3]) -> Nearest {
    let of = |shares: [f32; 3]| Nearest {
        on: a * shares[0] + b * shares[1] + c * shares[2],
        is_within: shares.iter().all(|share| *share > 0.0),
        shares,
    };
    let (ab, ac) = (b - a, c - a);

    let from_a = at - a;
    let (along_b, along_c) = (ab.dot(from_a), ac.dot(from_a));

    if along_b <= 0.0 && along_c <= 0.0 {
        return of([1.0, 0.0, 0.0]);
    }

    let from_b = at - b;
    let (past_b, beside_b) = (ab.dot(from_b), ac.dot(from_b));

    if past_b >= 0.0 && beside_b <= past_b {
        return of([0.0, 1.0, 0.0]);
    }

    let outside_ab = along_b * beside_b - past_b * along_c;

    if outside_ab <= 0.0 && along_b >= 0.0 && past_b <= 0.0 {
        let share = along_b / (along_b - past_b);

        return of([1.0 - share, share, 0.0]);
    }

    let from_c = at - c;
    let (beside_c, past_c) = (ab.dot(from_c), ac.dot(from_c));

    if past_c >= 0.0 && beside_c <= past_c {
        return of([0.0, 0.0, 1.0]);
    }

    let outside_ac = beside_c * along_c - along_b * past_c;

    if outside_ac <= 0.0 && along_c >= 0.0 && past_c <= 0.0 {
        let share = along_c / (along_c - past_c);

        return of([1.0 - share, 0.0, share]);
    }

    let outside_bc = past_b * past_c - beside_c * beside_b;
    let (toward_c, toward_b) = (beside_b - past_b, beside_c - past_c);

    if outside_bc <= 0.0 && toward_c >= 0.0 && toward_b >= 0.0 {
        let share = toward_c / (toward_c + toward_b);

        return of([0.0, 1.0 - share, share]);
    }

    let whole = (outside_ab + outside_ac + outside_bc).recip();
    let [b, c] = [outside_ac * whole, outside_ab * whole];

    of([1.0 - b - c, b, c])
}

fn faces([a, b, c]: [Vec3; 3]) -> Option<Vec3> {
    let faces = (b - a).cross(c - a);

    (faces.length_squared() > LEAST_OF_A_FACE).then(|| faces.normalize())
}

pub(super) fn of_the_triangle(corners: [u32; 3], all: &[Vec3]) -> [Vec3; 3] {
    corners.map(|corner| all[corner as usize])
}

pub(super) fn mean(three: [Vec3; 3]) -> Vec3 {
    three.iter().sum::<Vec3>() / 3.0
}

fn weighed(three: [Vec3; 3], shares: [f32; 3]) -> Vec3 {
    three
        .into_iter()
        .zip(shares)
        .map(|(one, share)| one * share)
        .sum()
}

impl Upon {
    fn parts(&self, at: Vec3, triangle: [Vec3; 3]) -> Option<Parted> {
        let faces = faces(triangle)? * self.side;
        let nearest = nearest_on(at, triangle);
        let out = at - nearest.on;

        let above = out.dot(faces);

        if nearest.is_within {
            let is_met = (-self.deepest..self.least).contains(&above);

            return is_met.then_some(Parted {
                toward: faces,
                by: self.least - above,
                shares: nearest.shares,
            });
        }

        let away = out.length();

        (above >= 0.0 && away < self.least)
            .then(|| out.try_normalize())
            .flatten()
            .map(|toward| Parted {
                toward,
                by: self.least - away,
                shares: nearest.shares,
            })
    }
}

impl Corners {
    pub fn of(felt: &Felt<'_>) -> Self {
        let threads = &felt.weave.threads;
        let along: f32 = threads.iter().map(|thread| thread.length).sum();
        let (least, most) = felt
            .at
            .iter()
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(least, most), at| {
                (least.min(*at), most.max(*at))
            });

        let wide = (along * felt.scale * THREADS_ACROSS_A_CELL / threads.len().max(1) as f32)
            .max(felt.thick)
            .max(SMALLEST_CELL);
        let most_cells = felt.at.len() * MOST_CELLS_A_CORNER;
        let across = |cell: f32| {
            ((most - least) / cell)
                .to_array()
                .map(|cells| cells as usize + 1)
        };

        let fits =
            |cell: &f32| across(*cell).into_iter().fold(1, usize::saturating_mul) <= most_cells;
        let cell = iter::successors(Some(wide), |cell| Some(cell * 1.5))
            .take(MOST_TIMES_CELLS_GROW)
            .find(fits)
            .unwrap_or(f32::INFINITY);

        let drifts = felt.speeds.iter().sum::<Vec3>() / felt.speeds.len() as f32;
        let fastest = felt
            .speeds
            .iter()
            .map(|speed| speed.distance_squared(drifts))
            .fold(0.0, f32::max)
            .sqrt();

        let mut corners = Self {
            cell,
            least,
            across: across(cell),
            begins: Vec::new(),
            held: Vec::new(),
            drifts,
            fastest,
        };

        corners.holds(felt.at);
        corners
    }

    fn holds(&mut self, at: &[Vec3]) {
        let cells: Vec<usize> = at
            .iter()
            .map(|at| self.index_of(self.cell_of(*at)))
            .collect();
        let mut begins = vec![0; self.across.into_iter().product::<usize>() + 1];

        for cell in &cells {
            begins[cell + 1] += 1;
        }

        for cell in 1..begins.len() {
            begins[cell] += begins[cell - 1];
        }

        let mut next = begins.clone();
        let nobody = Held {
            at: Vec3::ZERO,
            corner: 0,
        };

        self.held = vec![nobody; at.len()];
        self.begins = begins;

        for ((cell, at), corner) in cells.into_iter().zip(at).zip(0..) {
            self.held[next[cell] as usize] = Held { at: *at, corner };
            next[cell] += 1;
        }
    }

    fn cell_of(&self, at: Vec3) -> [usize; 3] {
        let cells = ((at - self.least) / self.cell).to_array();

        [0, 1, 2].map(|way| (cells[way] as usize).min(self.across[way] - 1))
    }

    fn index_of(&self, [x, y, z]: [usize; 3]) -> usize {
        (x * self.across[1] + y) * self.across[2] + z
    }

    fn within(&self, [least, most]: [Vec3; 2], mut each: impl FnMut(u32)) {
        if most.cmplt(self.least).any() {
            return;
        }

        let [from, to] = [least, most].map(|end| self.cell_of(end));

        for x in from[0]..=to[0] {
            for y in from[1]..=to[1] {
                let begins = self.begins[self.index_of([x, y, from[2]])] as usize;
                let ends = self.begins[self.index_of([x, y, to[2]]) + 1] as usize;

                for held in &self.held[begins..ends] {
                    if held.at.cmpge(least).all() && held.at.cmple(most).all() {
                        each(held.corner);
                    }
                }
            }
        }
    }
}

fn nearest_few(mut upon: Vec<Upon>) -> Vec<Upon> {
    upon.sort_unstable_by(|one, other| {
        one.corner
            .cmp(&other.corner)
            .then_with(|| one.away.total_cmp(&other.away))
            .then_with(|| one.triangle.cmp(&other.triangle))
    });

    let (mut of, mut met) = (NOWHERE, 0);

    upon.retain(|one| {
        met = if one.corner == of { met + 1 } else { 1 };
        of = one.corner;
        met <= MOST_MET_BY_A_CORNER
    });
    upon
}

impl Felt<'_> {
    fn upon(
        &self,
        corners: &Corners,
        triangles: impl Iterator<Item = (u32, [Vec3; 3], Vec3)>,
        may_meet: impl Fn(u32, u32, Vec3) -> bool,
        least_of: impl Fn(u32, u32) -> f32,
    ) -> Vec<Upon> {
        let mut upon = Vec::new();

        for (index, triangle, speed) in triangles {
            let [a, b, c] = triangle;
            let ahead = self.thick + METRES_LOOKED_AHEAD;
            let farthest =
                ahead + (corners.fastest + speed.distance(corners.drifts)) * self.seconds;

            let farthest = farthest.min(ahead + self.farthest_ahead);
            let reach = [
                a.min(b).min(c) - Vec3::splat(farthest),
                a.max(b).max(c) + Vec3::splat(farthest),
            ];
            let Some(faces) = faces(triangle) else {
                continue;
            };

            let middle = mean(triangle);

            corners.within(reach, |corner| {
                if !may_meet(corner, index, middle) {
                    return;
                }

                let own = corner as usize;
                let from = self.at[own] - a;
                let nears = (self.speeds[own] - speed).length() * self.seconds;
                let above = from.dot(faces);

                if self.lightness[own] == 0.0 || above.abs() > ahead + nears {
                    return;
                }

                let away = nearest_on(self.at[own], triangle).on.distance(self.at[own]);

                if away > ahead + nears {
                    return;
                }

                let least = least_of(corner, index).min(away + METRES_LAYERS_PART_IN_A_STEP);
                let deepest = if self.weave.is_a_strand() {
                    least.max(nears)
                } else {
                    least
                };

                upon.push(Upon {
                    corner,
                    triangle: index,
                    away,
                    side: if above < 0.0 { -1.0 } else { 1.0 },
                    least,
                    deepest,
                });
            });
        }

        nearest_few(upon)
    }

    pub fn upon_itself(&self, corners: &Corners) -> Vec<Upon> {
        let triangles = &self.weave.triangles;

        let own = triangles.iter().zip(0..).map(|(triangle, index)| {
            (
                index,
                of_the_triangle(*triangle, self.at),
                mean(of_the_triangle(*triangle, self.speeds)),
            )
        });

        let is_folded = |corner: u32, triangle: u32, middle: Vec3| {
            let corner = corner as usize;
            let rests =
                self.weave.rest[corner].distance_squared(self.weave.middles[triangle as usize]);
            let is = self.at[corner].distance_squared(middle);

            !triangles[triangle as usize].contains(&(corner as u32))
                && is < rests * (SHARE_OF_ITS_REST_AT_WHICH_IT_IS_FOLDED * self.scale).powi(2)
        };

        self.upon(corners, own, is_folded, |corner, triangle| {
            let rests = self.weave.rest[corner as usize];
            let triangle = of_the_triangle(triangles[triangle as usize], &self.weave.rest);

            let nearest = nearest_on(rests, triangle);

            self.thick.min(nearest.on.distance(rests) * self.scale)
        })
    }

    pub fn upon_another(&self, corners: &Corners, other: &Felt<'_>, from: Vec3) -> Vec<Upon> {
        let triangles = other.weave.triangles.iter().zip(0..);
        let triangles = triangles.map(|(triangle, index)| {
            (
                index,
                of_the_triangle(*triangle, other.at).map(|at| at + from),
                mean(of_the_triangle(*triangle, other.speeds)),
            )
        });

        self.upon(corners, triangles, |_, _, _| true, |_, _| self.thick)
    }
}

fn lightness_of(shares: [f32; 3], corners: [u32; 3], lightness: &[f32]) -> f32 {
    shares
        .into_iter()
        .zip(corners)
        .map(|(share, corner)| share * share * lightness[corner as usize])
        .sum()
}

fn pushes(parted: &Parted, moved: Vec3, friction: f32) -> Vec3 {
    parted.toward * parted.by - held_back(moved, parted.toward, parted.by, friction)
}

pub(super) struct Side<'a> {
    pub at: &'a mut [Vec3],
    pub before: &'a [Vec3],
    pub lightness: &'a [f32],
    pub weave: &'a Weave,
    pub yields: bool,
}

impl Side<'_> {
    pub fn parts_from_itself(&mut self, upon: &[Upon], friction: f32) {
        for upon in upon {
            let corner = upon.corner as usize;
            let triangle = self.weave.triangles[upon.triangle as usize];

            let Some(parted) = upon.parts(self.at[corner], of_the_triangle(triangle, self.at))
            else {
                continue;
            };

            let shares = parted.shares;
            let all = self.lightness[corner] + lightness_of(shares, triangle, self.lightness);

            if all < LEAST_LIGHTNESS {
                continue;
            }

            let moved = self.at[corner] - self.before[corner] - self.moved(triangle, shares);
            let push = pushes(&parted, moved, friction) / all;

            self.at[corner] += push * self.lightness[corner];
            self.is_pushed(triangle, shares, -push);
        }
    }

    pub fn parts_from(&mut self, below: &mut Side<'_>, from: Vec3, upon: &[Upon], friction: f32) {
        for upon in upon {
            let corner = upon.corner as usize;
            let triangle = below.weave.triangles[upon.triangle as usize];
            let stands = of_the_triangle(triangle, below.at).map(|at| at + from);

            let Some(parted) = upon.parts(self.at[corner], stands) else {
                continue;
            };

            let shares = parted.shares;
            let own = if self.yields {
                self.lightness[corner]
            } else {
                0.0
            };
            let its = if below.yields {
                lightness_of(shares, triangle, below.lightness)
            } else {
                0.0
            };

            if own + its < LEAST_LIGHTNESS {
                continue;
            }

            let moved = self.at[corner] - self.before[corner] - below.moved(triangle, shares);
            let push = pushes(&parted, moved, friction) / (own + its);

            self.at[corner] += push * own;

            if below.yields {
                below.is_pushed(triangle, shares, -push);
            }
        }
    }

    fn moved(&self, triangle: [u32; 3], shares: [f32; 3]) -> Vec3 {
        weighed(of_the_triangle(triangle, self.at), shares)
            - weighed(of_the_triangle(triangle, self.before), shares)
    }

    fn is_pushed(&mut self, triangle: [u32; 3], shares: [f32; 3], push: Vec3) {
        for (corner, share) in triangle.into_iter().zip(shares) {
            self.at[corner as usize] += push * (share * self.lightness[corner as usize]);
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::nearest_on;

    #[test]
    fn the_nearest_place_on_a_triangle_is_within_it_on_an_edge_or_at_a_corner() {
        let triangle = [Vec3::ZERO, Vec3::X, Vec3::Y];

        for (at, on, is_within) in [
            (Vec3::new(0.2, 0.3, 0.5), Vec3::new(0.2, 0.3, 0.0), true),
            (Vec3::new(0.5, -1.0, 0.2), Vec3::new(0.5, 0.0, 0.0), false),
            (Vec3::new(-1.0, 0.5, 0.0), Vec3::new(0.0, 0.5, 0.0), false),
            (Vec3::new(1.0, 1.0, 1.0), Vec3::new(0.5, 0.5, 0.0), false),
            (Vec3::new(-1.0, -1.0, 0.0), Vec3::ZERO, false),
            (Vec3::new(3.0, 0.5, 0.0), Vec3::X, false),
            (Vec3::new(0.5, 3.0, 0.0), Vec3::Y, false),
        ] {
            let nearest = nearest_on(at, triangle);

            assert!(nearest.on.distance(on) < 1e-6, "{at}: {}", nearest.on);
            assert_eq!(nearest.is_within, is_within, "{at}");
            assert!((nearest.shares.iter().sum::<f32>() - 1.0).abs() < 1e-6);
        }
    }
}
