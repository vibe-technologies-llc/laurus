use glam::DVec2;

pub(super) const MOST_SAMPLES: usize = 256;

const FLATTEST: f64 = 1e-9;
const FAR_OUTSIDE: f64 = 1e4;
const WITHIN: f64 = -1e-9;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Laid {
    at: Vec<DVec2>,
    first: Vec<usize>,
    least: DVec2,
    across: DVec2,
    triangles: Vec<[usize; 3]>,
    rim: Vec<[usize; 2]>,
    line: Vec<usize>,
    along: DVec2,
}

fn turns_left(one: DVec2, two: DVec2, three: DVec2) -> f64 {
    (two - one).perp_dot(three - one)
}

fn is_in_the_circle_through(corners: [DVec2; 3], point: DVec2) -> bool {
    let [one, two, three] = corners.map(|corner| corner - point);
    let lifted = |corner: DVec2| corner.length_squared();

    let inside = one.x * (two.y * lifted(three) - lifted(two) * three.y)
        - one.y * (two.x * lifted(three) - lifted(two) * three.x)
        + lifted(one) * (two.x * three.y - two.y * three.x);
    let turn = turns_left(corners[0], corners[1], corners[2]);

    inside * turn.signum() > FLATTEST
}

fn triangulated(points: &[DVec2]) -> Vec<[usize; 3]> {
    let count = points.len();

    if count < 3 {
        return Vec::new();
    }

    let mut all = points.to_vec();

    all.extend([
        DVec2::new(-3.0 * FAR_OUTSIDE, -FAR_OUTSIDE),
        DVec2::new(3.0 * FAR_OUTSIDE, -FAR_OUTSIDE),
        DVec2::new(0.0, 3.0 * FAR_OUTSIDE),
    ]);

    let mut triangles = vec![[count, count + 1, count + 2]];

    for (point, at) in points.iter().enumerate() {
        let (bad, good): (Vec<[usize; 3]>, Vec<[usize; 3]>) = triangles
            .into_iter()
            .partition(|triangle| is_in_the_circle_through(triangle.map(|one| all[one]), *at));

        let edges: Vec<[usize; 2]> = bad
            .iter()
            .flat_map(|[one, two, three]| [[*one, *two], [*two, *three], [*three, *one]])
            .collect();
        let is_shared = |edge: &[usize; 2]| {
            edges
                .iter()
                .filter(|other| {
                    (other[0] == edge[0] && other[1] == edge[1])
                        || (other[0] == edge[1] && other[1] == edge[0])
                })
                .count()
                > 1
        };

        triangles = good;
        triangles.extend(
            edges
                .iter()
                .filter(|edge| !is_shared(edge))
                .map(|[one, two]| [*one, *two, point]),
        );
    }

    triangles
        .into_iter()
        .filter(|triangle| triangle.iter().all(|corner| *corner < count))
        .filter(|triangle| {
            turns_left(all[triangle[0]], all[triangle[1]], all[triangle[2]]).abs() > FLATTEST
        })
        .map(|[one, two, three]| {
            if turns_left(all[one], all[two], all[three]) < 0.0 {
                [one, three, two]
            } else {
                [one, two, three]
            }
        })
        .collect()
}

fn rim_of(triangles: &[[usize; 3]]) -> Vec<[usize; 2]> {
    let edges: Vec<[usize; 2]> = triangles
        .iter()
        .flat_map(|[one, two, three]| [[*one, *two], [*two, *three], [*three, *one]])
        .collect();

    edges
        .iter()
        .filter(|edge| !edges.contains(&[edge[1], edge[0]]))
        .copied()
        .collect()
}

fn nearest_on(one: DVec2, two: DVec2, point: DVec2) -> f64 {
    let toward = two - one;
    let far = toward.length_squared();

    if far > 0.0 {
        ((point - one).dot(toward) / far).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

impl Laid {
    pub(super) fn of(samples: &[[f32; 2]], is_flat: bool) -> Self {
        let samples = &samples[..samples.len().min(MOST_SAMPLES)];
        let raw: Vec<DVec2> = samples
            .iter()
            .map(|[x, y]| DVec2::new(f64::from(*x), if is_flat { 0.0 } else { f64::from(*y) }))
            .collect();

        let least = raw.iter().copied().reduce(DVec2::min).unwrap_or_default();
        let most = raw.iter().copied().reduce(DVec2::max).unwrap_or_default();

        let across = (most - least).map(|span| if span > FLATTEST { span } else { 1.0 });

        let at: Vec<DVec2> = raw.iter().map(|point| (*point - least) / across).collect();
        let first: Vec<usize> = (0..at.len())
            .map(|sample| {
                at[..sample]
                    .iter()
                    .position(|before| before.distance_squared(at[sample]) <= FLATTEST)
                    .unwrap_or(sample)
            })
            .collect();

        let distinct: Vec<usize> = (0..at.len())
            .filter(|sample| first[*sample] == *sample)
            .collect();
        let points: Vec<DVec2> = distinct.iter().map(|sample| at[*sample]).collect();

        let triangles: Vec<[usize; 3]> = triangulated(&points)
            .into_iter()
            .map(|triangle| triangle.map(|corner| distinct[corner]))
            .collect();
        let rim = rim_of(&triangles);

        let origin = points.first().copied().unwrap_or_default();
        let farthest = points
            .iter()
            .copied()
            .max_by(|one, other| {
                one.distance_squared(origin)
                    .total_cmp(&other.distance_squared(origin))
            })
            .unwrap_or_default();

        let along = (farthest - origin).normalize_or_zero();
        let mut line = distinct.clone();

        line.sort_by(|one, other| {
            (at[*one] - origin)
                .dot(along)
                .total_cmp(&(at[*other] - origin).dot(along))
        });

        Self {
            at,
            first,
            least,
            across,
            triangles,
            rim,
            line,
            along,
        }
    }

    pub(super) fn triangles(&self) -> &[[usize; 3]] {
        &self.triangles
    }

    pub(super) fn shares(&self, point: [f32; 2]) -> Vec<(usize, f32)> {
        let point =
            (DVec2::new(f64::from(point[0]), f64::from(point[1])) - self.least) / self.across;
        let point = if point.is_finite() {
            point
        } else {
            DVec2::ZERO
        };

        let mut shares = vec![0.0; self.at.len()];

        let mut give = |sample: usize, share: f64| shares[self.first[sample]] += share.max(0.0);

        if let Some((triangle, weights)) = self.triangle_around(point) {
            for (corner, weight) in triangle.into_iter().zip(weights) {
                give(corner, weight);
            }
        } else if let Some([one, two]) = self.nearest_rim(point) {
            let share = nearest_on(self.at[one], self.at[two], point);

            give(one, 1.0 - share);
            give(two, share);
        } else {
            if let Some((one, two, share)) = self.along_the_line(point) {
                give(one, 1.0 - share);
                give(two, share);
            }
        }

        let whole: f64 = shares.iter().sum();

        shares
            .into_iter()
            .enumerate()
            .filter(|(_, share)| *share > 0.0)
            .map(|(sample, share)| (sample, (share / whole) as f32))
            .collect()
    }

    fn triangle_around(&self, point: DVec2) -> Option<([usize; 3], [f64; 3])> {
        self.triangles.iter().find_map(|triangle| {
            let [one, two, three] = triangle.map(|corner| self.at[corner]);

            let whole = turns_left(one, two, three);

            let weights = [
                turns_left(two, three, point) / whole,
                turns_left(three, one, point) / whole,
                turns_left(one, two, point) / whole,
            ];

            weights
                .iter()
                .all(|weight| *weight >= WITHIN)
                .then_some((*triangle, weights))
        })
    }

    fn nearest_rim(&self, point: DVec2) -> Option<[usize; 2]> {
        self.rim.iter().copied().min_by(|one, other| {
            let far = |[from, to]: [usize; 2]| {
                let share = nearest_on(self.at[from], self.at[to], point);

                self.at[from]
                    .lerp(self.at[to], share)
                    .distance_squared(point)
            };

            far(*one).total_cmp(&far(*other))
        })
    }

    fn along_the_line(&self, point: DVec2) -> Option<(usize, usize, f64)> {
        let origin = self.at[*self.line.first()?];
        let along = |sample: usize| (self.at[sample] - origin).dot(self.along);
        let there = (point - origin).dot(self.along);

        let after = self.line.partition_point(|sample| along(*sample) <= there);
        let last = self.line.len() - 1;

        if after == 0 || after > last {
            let held = self.line[after.min(last)];

            return Some((held, held, 0.0));
        }

        let [one, two] = [self.line[after - 1], self.line[after]];

        let apart = along(two) - along(one);

        Some((
            one,
            two,
            if apart > 0.0 {
                (there - along(one)) / apart
            } else {
                0.0
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::Laid;

    fn shares(samples: &[[f32; 2]], is_flat: bool, at: [f32; 2]) -> Vec<(usize, f32)> {
        Laid::of(samples, is_flat).shares(at)
    }

    fn is_near(found: &[(usize, f32)], wanted: &[(usize, f32)]) -> bool {
        found.len() == wanted.len()
            && found
                .iter()
                .zip(wanted)
                .all(|(one, other)| one.0 == other.0 && (one.1 - other.1).abs() < 1e-5)
    }

    fn whole(shares: &[(usize, f32)]) -> f32 {
        shares.iter().map(|(_, share)| share).sum()
    }

    #[test]
    fn samples_on_a_line_share_by_how_near_the_point_is_to_each() {
        let samples = [[0.0, 0.0], [2.0, 0.0], [6.0, 0.0]];

        assert!(is_near(&shares(&samples, false, [0.0, 0.0]), &[(0, 1.0)]));
        assert!(is_near(
            &shares(&samples, false, [1.0, 0.0]),
            &[(0, 0.5), (1, 0.5)]
        ));
        assert!(is_near(
            &shares(&samples, false, [5.0, 3.0]),
            &[(1, 0.25), (2, 0.75)]
        ));
        assert!(is_near(&shares(&samples, false, [60.0, 0.0]), &[(2, 1.0)]));
        assert!(is_near(&shares(&samples, true, [-4.0, 9.0]), &[(0, 1.0)]));
    }

    #[test]
    fn a_plane_of_samples_gives_each_all_at_its_place_and_three_share_between() {
        let samples = [
            [0.0, 0.0],
            [4.0, 0.0],
            [-4.0, 0.0],
            [0.0, 2.0],
            [0.0, -2.0],
            [4.0, 2.0],
        ];

        for (sample, at) in samples.iter().enumerate() {
            assert!(is_near(&shares(&samples, false, *at), &[(sample, 1.0)]));
        }

        let between = shares(&samples, false, [1.0, 0.5]);
        let blended = between.iter().fold([0.0; 2], |sum, (sample, share)| {
            [
                sum[0] + samples[*sample][0] * share,
                sum[1] + samples[*sample][1] * share,
            ]
        });

        assert_eq!(between.len(), 3, "{between:?}");
        assert!((whole(&between) - 1.0).abs() < 1e-6);
        assert!((blended[0] - 1.0).abs() < 1e-5 && (blended[1] - 0.5).abs() < 1e-5);
    }

    #[test]
    fn a_point_outside_the_samples_is_held_to_the_nearest_edge_of_them() {
        let samples = [[0.0, 0.0], [2.0, 0.0], [0.0, 2.0], [2.0, 2.0]];

        let beyond = shares(&samples, false, [1.0, 9.0]);
        let corner = shares(&samples, false, [5.0, -5.0]);

        assert!(is_near(&beyond, &[(2, 0.5), (3, 0.5)]), "{beyond:?}");
        assert!(is_near(&corner, &[(1, 1.0)]), "{corner:?}");
    }

    #[test]
    fn samples_at_one_place_count_as_the_first_of_them() {
        let samples = [[1.0, 1.0], [1.0, 1.0], [3.0, 1.0]];

        assert!(is_near(
            &shares(&samples, false, [2.0, 1.0]),
            &[(0, 0.5), (2, 0.5)]
        ));
        assert!(is_near(
            &shares(&samples[..1], false, [7.0, 7.0]),
            &[(0, 1.0)]
        ));
        assert!(shares(&[], false, [0.0, 0.0]).is_empty());
    }

    #[test]
    fn shares_always_come_to_one_wherever_the_point_is() {
        let samples = [
            [0.0, 0.0],
            [1.5, 0.2],
            [5.0, -0.4],
            [-1.0, 3.0],
            [0.3, -2.0],
            [4.0, 4.0],
            [2.0, 1.0],
        ];
        let laid = Laid::of(&samples, false);

        for x in -10..=10 {
            for y in -10..=10 {
                let shares = laid.shares([x as f32 * 0.7, y as f32 * 0.6]);

                assert!((whole(&shares) - 1.0).abs() < 1e-5, "{x} {y} {shares:?}");
                assert!(shares.iter().all(|(_, share)| *share > 0.0));
            }
        }
    }
}
