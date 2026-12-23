#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use glam::{DVec2, Vec2, Vec3, Vec3Swizzles};
use laurus_core::Through;

use super::{Cutting, Hewn, Uncut, cells::Cornered, fanned, hewn_in_levels, solid::Solid};
use crate::model::{BreaksInto, Chip, InLevels as _, Touch};

const SAMPLES_ALONG_THE_LONGER_SIDE: u32 = 192;
const SAMPLES_A_SQUARE_IS_ACROSS: u32 = 8;
const LEAST_SHARE_A_TRIANGLE_IS_ACROSS: f64 = 1e-9;

struct Shown {
    least: DVec2,
    step: DVec2,
    samples: [u32; 2],
    is_seen: Vec<bool>,
}

pub struct Cutout {
    corners: Vec<DVec2>,
    triangles: Vec<[u32; 3]>,
    shown: Option<Shown>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlatChip {
    pub middle: [f32; 2],
    pub reach: [[f32; 2]; 2],
    pub square_metres: f32,
    pub corners: Vec<[f32; 2]>,
    pub triangles: Vec<[u32; 3]>,
    pub outline: Vec<[f32; 2]>,
    pub breaks_into: u32,
    borders: Vec<Border>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Border {
    chip: u32,
    metres: f32,
}

#[derive(Clone, Default)]
struct Held {
    samples: u32,
    square_metres: f64,
    summed: DVec2,
    rows: BTreeMap<u32, [DVec2; 2]>,
    borders: BTreeMap<u32, f64>,
}

fn each_of([across, high]: [u32; 2]) -> impl Iterator<Item = [u32; 2]> {
    (0..high).flat_map(move |up| (0..across).map(move |right| [right, up]))
}

fn wide([right, up]: [u32; 2]) -> DVec2 {
    DVec2::new(f64::from(right), f64::from(up))
}

impl Shown {
    fn over(
        [least, most]: [DVec2; 2],
        samples: [u32; 2],
        shows: impl Fn([f32; 2]) -> bool,
    ) -> Self {
        let is_seen = each_of(samples)
            .map(|at| {
                let share = (wide(at) + DVec2::splat(0.5)) / wide(samples);

                shows(share.as_vec2().to_array())
            })
            .collect();

        Self {
            least,
            step: (most - least) / wide(samples),
            samples,
            is_seen,
        }
    }

    fn number_of(&self, [right, up]: [u32; 2]) -> Option<usize> {
        let [across, high] = self.samples;

        (right < across && up < high).then_some((up * across + right) as usize)
    }

    fn sees(&self, at: [u32; 2]) -> bool {
        self.number_of(at)
            .is_some_and(|number| self.is_seen[number])
    }

    fn sees_at(&self, at: DVec2) -> bool {
        let at = (at - self.least) / self.step;

        self.sees(at.to_array().map(|along| along as u32))
    }

    fn middle_of(&self, at: [u32; 2]) -> DVec2 {
        self.least + (wide(at) + DVec2::splat(0.5)) * self.step
    }

    fn squares(&self) -> (Vec<DVec2>, Vec<[u32; 3]>) {
        let squares = self
            .samples
            .map(|along| along.div_ceil(SAMPLES_A_SQUARE_IS_ACROSS));
        let [across, high] = squares.map(|along| along + 1);
        let from = |square: [u32; 2]| square.map(|along| along * SAMPLES_A_SQUARE_IS_ACROSS);

        let shows_any = |square: [u32; 2]| {
            let [right, up] = from(square);

            each_of([SAMPLES_A_SQUARE_IS_ACROSS; 2])
                .any(|[by_right, by_up]| self.sees([right + by_right, up + by_up]))
        };
        let corners = each_of([across, high])
            .map(|corner| self.least + wide(from(corner)).min(wide(self.samples)) * self.step)
            .collect();
        let triangles = each_of(squares)
            .filter(|square| shows_any(*square))
            .flat_map(|[right, up]| {
                let first = up * across + right;
                let above = first + across;

                [[first, first + 1, above + 1], [first, above + 1, above]]
            })
            .collect();

        (corners, triangles)
    }

    fn held_by(&self, pieces: &[Hewn], whole: Option<&Hewn>) -> Vec<Held> {
        let nearest = |at: [u32; 2]| {
            let away = |piece: &Hewn| piece.site.xy().distance_squared(self.middle_of(at));

            (0..pieces.len())
                .min_by(|one, other| away(&pieces[*one]).total_cmp(&away(&pieces[*other])))
        };
        let is_of_the_whole = |at: [u32; 2]| {
            whole.is_none_or(|whole| whole.room.holds(self.middle_of(at).extend(0.0)))
        };

        let holders: Vec<Option<usize>> = each_of(self.samples)
            .map(|at| {
                (self.sees(at) && is_of_the_whole(at))
                    .then(|| nearest(at))
                    .flatten()
            })
            .collect();
        let holder = |at: [u32; 2]| holders[self.number_of(at)?];
        let mut held = vec![Held::default(); pieces.len()];

        for at in each_of(self.samples) {
            let Some(own) = holder(at) else {
                continue;
            };
            let [right, up] = at;
            let middle = self.middle_of(at);

            held[own].takes_a_sample(up, middle, self.step.element_product());

            for (beside, metres) in [
                ([right + 1, up], self.step.y),
                ([right, up + 1], self.step.x),
            ] {
                if let Some(other) = holder(beside).filter(|other| *other != own) {
                    for (one, other) in [(own, other), (other, own)] {
                        *held[one].borders.entry(other as u32).or_default() += metres;
                    }
                }
            }
        }

        held
    }

    fn held_in_levels(&self, hewn: &[Hewn]) -> Vec<Held> {
        let first = hewn.of_the_whole().len();

        let of_the_pieces = hewn
            .iter()
            .enumerate()
            .filter(|(_, whole)| whole.breaks_into > 0)
            .flat_map(|(number, whole)| {
                let mut held = self.held_by(&hewn[hewn.pieces_of(number)], Some(whole));

                for held in &mut held {
                    held.borders.clear();
                }

                held
            });

        self.held_by(&hewn[..first], None)
            .into_iter()
            .chain(of_the_pieces)
            .collect()
    }
}

impl Held {
    fn takes_a_sample(&mut self, row: u32, middle: DVec2, square_metres: f64) {
        self.samples += 1;
        self.square_metres += square_metres;
        self.summed += middle;
        self.rows.entry(row).or_insert([middle; 2])[1] = middle;
    }

    fn is_drawn_out(&self) -> bool {
        let mut ends = self.rows.values().flatten().map(|end| end.x);

        let first = ends.next();

        self.rows.len() > 1 && ends.any(|end| Some(end) != first)
    }
}

impl Border {
    fn all(borders: &BTreeMap<u32, f64>) -> Vec<Self> {
        borders
            .iter()
            .map(|(chip, metres)| Self {
                chip: *chip,
                metres: *metres as f32,
            })
            .collect()
    }
}

impl BreaksInto for FlatChip {
    fn breaks_into(&self) -> u32 {
        self.breaks_into
    }
}

impl FlatChip {
    fn hewn(hewn: &Hewn, (fronts, metres_deep): (usize, f64), held: Option<&Held>) -> Self {
        let drawn: Vec<&Vec<Cornered>> = hewn
            .outside
            .iter()
            .filter(|(side, _)| *side < fronts)
            .map(|(_, polygon)| polygon)
            .collect();
        let corners = || drawn.iter().flat_map(|polygon| polygon.iter());
        let [least, most] = corners().fold(
            [DVec2::INFINITY, DVec2::NEG_INFINITY],
            |[least, most], corner| [least.min(corner.at.xy()), most.max(corner.at.xy())],
        );

        let (square_metres, moment) = drawn.iter().flat_map(|polygon| fanned(polygon)).fold(
            (0.0, DVec2::ZERO),
            |(all, moment), corners| {
                let [a, b, c] = corners.map(|corner| corner.at.xy() - least);

                let own = (b - a).perp_dot(c - a) / 2.0;

                (all + own, moment + (a + b + c) * (own / 3.0))
            },
        );
        let of_the_outline = || {
            let borders = hewn
                .touches
                .iter()
                .map(|(chip, square_metres)| (*chip as u32, square_metres / metres_deep))
                .collect();

            (
                least + moment / square_metres,
                square_metres,
                corners().map(|corner| corner.at.xy()).collect(),
                Border::all(&borders),
            )
        };

        let (middle, square_metres, outline, borders): (DVec2, f64, Vec<DVec2>, Vec<Border>) = held
            .map_or_else(of_the_outline, |held| {
                (
                    held.summed / f64::from(held.samples),
                    held.square_metres,
                    held.rows.values().flatten().copied().collect(),
                    Border::all(&held.borders),
                )
            });
        let about = |at: DVec2| (at - middle).as_vec2().to_array();

        let mut first = 0;

        let triangles = drawn
            .iter()
            .flat_map(|polygon| {
                let own = first;

                first += polygon.len() as u32;

                (1..polygon.len() as u32 - 1)
                    .map(move |corner| [own, own + corner, own + corner + 1])
            })
            .collect();

        Self {
            middle: middle.as_vec2().to_array(),
            reach: [least, most].map(|corner| corner.as_vec2().to_array()),
            square_metres: square_metres as f32,
            corners: corners().map(|corner| about(corner.at.xy())).collect(),
            triangles,
            outline: outline.into_iter().map(about).collect(),
            breaks_into: hewn.breaks_into,
            borders,
        }
    }

    pub fn as_deep_as(&self, metres: f32) -> Chip {
        let [right, up] = self.middle;
        let [[left, low], [far, high]] = self.reach;

        Chip {
            middle: [right, up, 0.0],
            reach: [[left, low, -metres / 2.0], [far, high, metres / 2.0]],
            cubic_metres: self.square_metres * metres,
            placings: 0,
            touches: self
                .borders
                .iter()
                .map(|border| Touch {
                    chip: border.chip,
                    square_metres: border.metres * metres,
                })
                .collect(),
            breaks_into: self.breaks_into,
        }
    }
}

fn reach_of(corners: &[DVec2]) -> [DVec2; 2] {
    corners.iter().fold(
        [DVec2::INFINITY, DVec2::NEG_INFINITY],
        |[least, most], corner| [least.min(*corner), most.max(*corner)],
    )
}

impl Cutout {
    pub fn outlined(corners: &[[f32; 2]], triangles: &[[u32; 3]]) -> Self {
        let corners: Vec<DVec2> = corners
            .iter()
            .map(|corner| Vec2::from(*corner).as_dvec2())
            .collect();
        let [least, most] = reach_of(&corners);

        let nothing = (most - least).length_squared() * LEAST_SHARE_A_TRIANGLE_IS_ACROSS;

        let triangles = triangles
            .iter()
            .filter_map(|triangle| {
                let [a, b, c] = triangle.map(|corner| corners.get(corner as usize).copied());

                let twice = (b? - a?).perp_dot(c? - a?);
                let [first, second, third] = *triangle;

                (twice.abs() > nothing).then_some(if twice > 0.0 {
                    [first, second, third]
                } else {
                    [first, third, second]
                })
            })
            .collect();

        Self {
            corners,
            triangles,
            shown: None,
        }
    }

    pub fn pictured(reach: [[f32; 2]; 2], shows: impl Fn([f32; 2]) -> bool) -> Self {
        let [least, most] = reach.map(|corner| Vec2::from(corner).as_dvec2());

        let across = most - least;
        let share = across / across.max_element();

        let samples = (share * f64::from(SAMPLES_ALONG_THE_LONGER_SIDE))
            .to_array()
            .map(|along| (along.ceil() as u32).clamp(1, SAMPLES_ALONG_THE_LONGER_SIDE));
        let shown = Shown::over([least, most], samples, shows);

        if shown.is_seen.iter().all(|is_seen| *is_seen) {
            let [[left, low], [right, high]] = reach;

            return Self::outlined(
                &[[left, low], [right, low], [right, high], [left, high]],
                &[[0, 1, 2], [0, 2, 3]],
            );
        }

        let (corners, triangles) = shown.squares();

        Self {
            corners,
            triangles,
            shown: Some(shown),
        }
    }

    pub fn in_pieces(&self, cutting: Cutting) -> Result<Vec<FlatChip>, Uncut> {
        if self.triangles.is_empty() {
            return Err(Uncut::HasNoInside);
        }

        let [least, most] = reach_of(&self.corners);

        let metres_deep = (most - least).max_element();
        let cutting = cutting.seen_through(Through::along(Vec3::Z));

        let solid = Solid::drawn_out(&self.corners, &self.triangles, metres_deep)?;
        let hewn = hewn_in_levels(&solid, cutting, |whole, at| match (&self.shown, whole) {
            (Some(shown), _) => {
                shown.sees_at(at.xy()) && whole.is_none_or(|whole| whole.room.holds(at))
            }

            (None, Some(whole)) => whole.holds(&solid, at),
            (None, None) => solid.holds(at),
        })?;
        let held = self.shown.as_ref().map(|shown| shown.held_in_levels(&hewn));

        Ok(hewn
            .iter()
            .enumerate()
            .map(|(number, hewn)| {
                let held = held
                    .as_ref()
                    .map(|held| &held[number])
                    .filter(|held| held.is_drawn_out());

                FlatChip::hewn(hewn, (self.triangles.len(), metres_deep), held)
            })
            .collect())
    }
}
