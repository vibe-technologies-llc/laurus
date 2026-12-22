use std::sync::Arc;

use glam::{Vec2, Vec3};
use rayon::prelude::*;

use crate::terrain::{Ground, Heights, Lay};

const FINEST_SPACING: f32 = 0.15;
const MOST_ACROSS: f32 = 512.0;
const FEWEST_ACROSS: f32 = 2.0;
const STEEPEST_IN_SPACINGS: f32 = 2.0;
const INSIDE_BY: f32 = 0.02;
const SAMPLES_FILLED_PAST_AN_EDGE: u32 = 3;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Underfoot {
    pub triangles: Vec<[Vec3; 3]>,
    pub is_filled: bool,
}

#[derive(Clone, Copy)]
struct Span {
    least: f32,
    most: f32,
    is_filled: bool,
}

struct Raster {
    size: Vec3,
    spacing: f32,
    across: [u32; 2],
}

impl Raster {
    fn over(size: Vec3) -> Option<Self> {
        let widest = size.x.max(size.z);
        let is_a_box = size.is_finite() && size.min_element() > 0.0;

        let spacing = (widest / MOST_ACROSS)
            .max(FINEST_SPACING)
            .min(size.x.min(size.z) / FEWEST_ACROSS);
        let quads = |side: f32| (side / spacing).round().max(FEWEST_ACROSS) as u32;

        is_a_box.then(|| {
            let wide = quads(size.x);

            Self {
                size,
                spacing: size.x / wide as f32,
                across: [wide + 1, quads(size.z) + 1],
            }
        })
    }

    fn number(&self, x: u32, z: u32) -> usize {
        (z * self.across[0] + x) as usize
    }

    fn samples(&self) -> usize {
        (self.across[0] * self.across[1]) as usize
    }

    fn at(&self, x: u32, z: u32) -> Vec2 {
        Vec2::new(x as f32, z as f32) * self.spacing - Vec2::new(self.size.x, self.size.z) * 0.5
    }

    fn each_sample_of(&self, triangle: &[Vec3; 3], told: &mut impl FnMut(usize, f32)) {
        let [one, two, three] = triangle.map(|corner| Vec2::new(corner.x, corner.z));

        let twice = (two - one).perp_dot(three - one);

        if twice.abs() <= f32::EPSILON {
            return;
        }

        let half = Vec2::new(self.size.x, self.size.z) * 0.5;
        let between = |corner: Vec2| (corner + half) / self.spacing;
        let least = between(one.min(two).min(three)).ceil().max(Vec2::ZERO);
        let last = Vec2::new(self.across[0] as f32, self.across[1] as f32) - 1.0;

        let most = between(one.max(two).max(three)).floor().min(last);

        if !least.cmple(most).all() {
            return;
        }

        for z in least.y as u32..=most.y as u32 {
            for x in least.x as u32..=most.x as u32 {
                let at = self.at(x, z);
                let [first, second] = [
                    (two - at).perp_dot(three - at) / twice,
                    (three - at).perp_dot(one - at) / twice,
                ];

                let third = 1.0 - first - second;

                if first.min(second).min(third) >= 0.0 {
                    let [one, two, three] = triangle.map(|corner| corner.y);

                    told(
                        self.number(x, z),
                        one * first + two * second + three * third,
                    );
                }
            }
        }
    }

    fn spans_of(&self, surface: &Underfoot) -> Vec<(usize, Span)> {
        let mut found: Vec<(usize, Span)> = Vec::new();

        for triangle in &surface.triangles {
            self.each_sample_of(triangle, &mut |sample, height| {
                found.push((
                    sample,
                    Span {
                        least: height,
                        most: height,
                        is_filled: surface.is_filled,
                    },
                ));
            });
        }

        if !surface.is_filled {
            return found;
        }

        found.sort_by_key(|(sample, _)| *sample);
        found.dedup_by(|(next, span), (sample, whole)| {
            let is_same = next == sample;

            if is_same {
                whole.least = whole.least.min(span.least);
                whole.most = whole.most.max(span.most);
            }

            is_same
        });

        found
    }

    fn top_of(&self, spans: &[Span]) -> Option<f32> {
        let is_inside = |height: f32| {
            spans.iter().any(|span| {
                span.is_filled && span.least < height + INSIDE_BY && span.most > height + INSIDE_BY
            })
        };

        spans
            .iter()
            .map(|span| span.most)
            .filter(|height| (0.0..=self.size.y).contains(height) && !is_inside(*height))
            .reduce(f32::max)
    }

    fn around(&self, x: u32, z: u32) -> impl Iterator<Item = usize> {
        [(-1, 0), (1, 0), (0, -1), (0, 1)]
            .into_iter()
            .filter_map(move |(right, down)| {
                let [x, z] = [x.checked_add_signed(right)?, z.checked_add_signed(down)?];

                (x < self.across[0] && z < self.across[1]).then(|| self.number(x, z))
            })
    }

    fn each(&self) -> impl Iterator<Item = (u32, u32)> + use<> {
        let [wide, deep] = self.across;

        (0..deep).flat_map(move |z| (0..wide).map(move |x| (x, z)))
    }

    fn bears(&self, tops: &[Option<f32>]) -> Vec<bool> {
        self.each()
            .map(|(x, z)| {
                tops[self.number(x, z)].is_some_and(|top| {
                    self.around(x, z).all(|beside| {
                        tops[beside].is_none_or(|other| {
                            (other - top).abs() <= self.spacing * STEEPEST_IN_SPACINGS
                        })
                    })
                })
            })
            .collect()
    }

    fn filled_past_its_edges(&self, mut tops: Vec<Option<f32>>) -> Vec<f32> {
        for _ in 0..SAMPLES_FILLED_PAST_AN_EDGE {
            tops = self
                .each()
                .map(|(x, z)| {
                    tops[self.number(x, z)]
                        .or_else(|| self.around(x, z).find_map(|beside| tops[beside]))
                })
                .collect();
        }

        tops.into_iter().map(Option::unwrap_or_default).collect()
    }
}

impl Ground {
    #[must_use]
    pub fn sounded(size: Vec3, felt: &[Underfoot]) -> Option<Self> {
        let raster = Raster::over(size)?;

        let mut spans: Vec<Vec<Span>> = vec![Vec::new(); raster.samples()];
        let found: Vec<Vec<(usize, Span)>> = felt
            .par_iter()
            .map(|surface| raster.spans_of(surface))
            .collect();

        for (sample, span) in found.into_iter().flatten() {
            spans[sample].push(span);
        }

        let tops: Vec<Option<f32>> = spans.iter().map(|spans| raster.top_of(spans)).collect();
        let bears = raster.bears(&tops);

        if !bears.contains(&true) {
            return None;
        }

        let tops = raster.filled_past_its_edges(tops);
        let [wide, deep] = raster.across;

        let heights = Heights::made(wide, deep, |x, z| tops[raster.number(x, z)] / size.y);
        let holes = Heights::made(wide, deep, |x, z| {
            if bears[raster.number(x, z)] { 1.0 } else { 0.0 }
        });
        let lay = Lay {
            across: size.x,
            rises: size.y,
            aside: Vec2::ZERO,
        };

        let mut ground = Self::of(Arc::new(heights), lay, &[]);

        ground.bears = Some(Arc::new(holes));

        Some(ground)
    }

    pub fn is_sounded_as(&self, other: &Self) -> bool {
        self.lay() == other.lay() && self.heights() == other.heights() && self.bears == other.bears
    }
}

#[cfg(test)]
mod tests {
    use glam::{Vec2, Vec3};

    use super::Underfoot;
    use crate::terrain::{Covering, Ground, Grown, Sowing};

    const BOX: Vec3 = Vec3::new(12.0, 6.0, 8.0);

    fn block(least: Vec3, most: Vec3) -> Underfoot {
        let corner = |x: usize, y: usize, z: usize| {
            let pick = |least: f32, most: f32, which: usize| [least, most][which];

            Vec3::new(
                pick(least.x, most.x, x),
                pick(least.y, most.y, y),
                pick(least.z, most.z, z),
            )
        };
        let level = |y: usize| {
            [
                [corner(0, y, 0), corner(1, y, 0), corner(1, y, 1)],
                [corner(0, y, 0), corner(1, y, 1), corner(0, y, 1)],
            ]
        };

        Underfoot {
            triangles: [level(0), level(1)].concat(),
            is_filled: true,
        }
    }

    fn sown_over(felt: &[Underfoot]) -> Vec<Grown> {
        let ground = Ground::sounded(BOX, felt).expect("something to stand on");
        let sowing = Sowing {
            a_square_metre: 20.0,
            sizes: [1.0, 1.0],
            leans: 0.0,
            sinks: 0.0,
            gathers: 0.0,
            number: 1,
            grows: Covering {
                flattest: 0.0,
                steepest: 90.0,
                lowest: None,
                highest: None,
                painted: None,
            },
        };

        ground.grown_between(&sowing, Vec2::splat(-10.0), Vec2::splat(10.0))
    }

    #[test]
    fn what_is_sown_in_a_box_stands_on_what_is_solid_in_it_and_nowhere_else() {
        let floor = block(Vec3::new(-3.0, -1.0, -10.0), Vec3::new(10.0, 1.0, 10.0));
        let table = block(Vec3::new(0.0, 0.5, -1.0), Vec3::new(2.0, 2.0, 1.0));
        let up_through_the_top = block(Vec3::new(3.0, 0.0, -1.0), Vec3::new(5.0, 9.0, 1.0));

        let grown = sown_over(&[floor, table, up_through_the_top]);

        let is_over = |at: Vec3, [from, to]: [f32; 2]| {
            (from..to).contains(&at.x) && (-1.0..1.0).contains(&at.z)
        };
        let share = |[from, to]: [f32; 2]| {
            let over = grown.iter().filter(|one| is_over(one.at, [from, to]));

            over.count() as f32 / ((to - from) * 2.0 * 20.0)
        };

        assert!(grown.iter().all(|one| one.at.x > -3.0));
        assert!(grown.iter().all(|one| !is_over(one.at, [3.0, 5.0])));
        assert!(
            (share([0.2, 1.8]) - 0.9).abs() < 0.15,
            "{}",
            share([0.2, 1.8])
        );

        for one in &grown {
            let wanted = if is_over(one.at, [0.0, 2.0]) {
                2.0
            } else {
                1.0
            };

            assert!((one.at.y - wanted).abs() < 1e-3, "{one:?}");
        }
    }

    #[test]
    fn nothing_solid_or_no_box_is_no_ground() {
        let above = block(Vec3::new(-9.0, 7.0, -9.0), Vec3::new(9.0, 8.0, 9.0));
        let floor = block(Vec3::new(-9.0, 0.0, -9.0), Vec3::new(9.0, 1.0, 9.0));

        assert!(Ground::sounded(BOX, &[]).is_none());
        assert!(Ground::sounded(BOX, &[above]).is_none());

        for size in [Vec3::ZERO, Vec3::NAN, Vec3::new(1.0, 1.0, f32::INFINITY)] {
            assert!(Ground::sounded(size, std::slice::from_ref(&floor)).is_none());
        }
    }

    #[test]
    fn of_two_floors_over_one_another_the_upper_in_the_box_bears() {
        let open = |height: f32| Underfoot {
            is_filled: false,
            ..block(Vec3::new(-9.0, height, -9.0), Vec3::new(9.0, height, 9.0))
        };

        let grown = sown_over(&[open(1.0), open(3.0), open(7.0)]);

        assert!(grown.len() > 1000);
        assert!(grown.iter().all(|one| (one.at.y - 3.0).abs() < 1e-3));
    }
}
