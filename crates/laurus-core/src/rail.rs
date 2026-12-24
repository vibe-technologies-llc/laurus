use glam::DVec3;

pub const MOST_POINTS: usize = 256;
const SAMPLES_BETWEEN_POINTS: usize = 32;
const LEAST_KNOT: f64 = 1e-6;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rail {
    walked: Vec<(f64, DVec3)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnARail {
    pub at: DVec3,
    pub leads: DVec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch([DVec3; 4]);

fn between(Stretch([before, from, to, after]): Stretch, share: f64) -> DVec3 {
    let knot = |one: DVec3, other: DVec3| one.distance(other).sqrt().max(LEAST_KNOT);

    let first = knot(before, from);
    let second = first + knot(from, to);
    let last = second + knot(to, after);

    let at = first + (second - first) * share;

    let toward = |one: DVec3, other: DVec3, starts: f64, ends: f64| {
        one.lerp(other, (at - starts) / (ends - starts))
    };

    let one = toward(before, from, 0.0, first);
    let two = toward(from, to, first, second);
    let three = toward(to, after, second, last);

    toward(
        toward(one, two, 0.0, second),
        toward(two, three, first, last),
        first,
        second,
    )
}

impl Stretch {
    pub fn all_through(points: &[DVec3], closes: bool) -> Vec<Self> {
        let count = points.len();

        if count == 0 {
            return Vec::new();
        }

        let closes = closes && count > 2;

        let point = |index: isize| {
            if closes {
                points[index.rem_euclid(count as isize) as usize]
            } else if index < 0 {
                points[0] * 2.0 - points[1]
            } else if index as usize >= count {
                points[count - 1] * 2.0 - points[count - 2]
            } else {
                points[index as usize]
            }
        };
        let stretches = if closes { count } else { count - 1 };

        (0..stretches as isize)
            .map(|stretch| Self([-1, 0, 1, 2].map(|by| point(stretch + by))))
            .collect()
    }

    pub fn at(self, share: f64) -> DVec3 {
        between(self, share)
    }
}

impl Rail {
    pub fn through(points: &[DVec3], closes: bool) -> Self {
        let points = &points[..points.len().min(MOST_POINTS)];
        let Some(first) = points.first() else {
            return Self::default();
        };

        let mut walked = vec![(0.0, *first)];
        let mut far = 0.0;
        let mut was = *first;

        for stretch in Stretch::all_through(points, closes) {
            for sample in 1..=SAMPLES_BETWEEN_POINTS {
                let is = stretch.at(sample as f64 / SAMPLES_BETWEEN_POINTS as f64);

                far += was.distance(is);
                was = is;
                walked.push((far, is));
            }
        }

        Self { walked }
    }

    pub fn metres(&self) -> f64 {
        self.walked.last().map_or(0.0, |(far, _)| *far)
    }

    pub fn drawn(&self) -> impl Iterator<Item = DVec3> {
        self.walked.iter().map(|(_, at)| *at)
    }

    pub fn at(&self, share: f64) -> Option<OnARail> {
        let wanted = self.metres() * share.clamp(0.0, 1.0);

        let after = self
            .walked
            .partition_point(|(far, _)| *far < wanted)
            .clamp(1, self.walked.len().max(2) - 1);
        let (from, was) = *self.walked.get(after - 1)?;
        let Some((to, is)) = self.walked.get(after).copied() else {
            return Some(OnARail {
                at: was,
                leads: DVec3::ZERO,
            });
        };

        let share = if to > from {
            (wanted - from) / (to - from)
        } else {
            0.0
        };

        Some(OnARail {
            at: was.lerp(is, share),
            leads: self
                .leads_at(after - 1)
                .lerp(self.leads_at(after), share)
                .normalize_or_zero(),
        })
    }

    fn leads_at(&self, sample: usize) -> DVec3 {
        let before = sample.saturating_sub(1);
        let beyond = (sample + 1).min(self.walked.len() - 1);

        let leads = self.walked[beyond].1 - self.walked[before].1;

        if leads.length() > LEAST_KNOT {
            leads.normalize()
        } else {
            DVec3::ZERO
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::{MOST_POINTS, Rail};

    const BENT: [DVec3; 4] = [
        DVec3::ZERO,
        DVec3::new(4.0, 1.0, 0.0),
        DVec3::new(5.0, 1.0, -6.0),
        DVec3::new(-3.0, 0.0, -7.0),
    ];

    #[test]
    fn a_rail_goes_through_every_one_of_its_points() {
        let rail = Rail::through(&BENT, false);

        let drawn: Vec<DVec3> = rail.drawn().collect();
        let nearest = |point: DVec3| {
            drawn
                .iter()
                .map(|at| at.distance(point))
                .fold(f64::INFINITY, f64::min)
        };

        assert!(BENT.iter().all(|point| nearest(*point) < 1e-9));
        assert_eq!(rail.at(0.0).expect("a start").at, BENT[0]);
        assert!(rail.at(1.0).expect("an end").at.distance(BENT[3]) < 1e-9);
    }

    #[test]
    fn a_share_of_a_rail_is_a_share_of_its_metres_however_far_apart_its_points_are() {
        let points = [0.0, 1.0, 9.0, 10.0].map(|x| DVec3::X * x);

        let rail = Rail::through(&points, false);

        assert!((rail.metres() - 10.0).abs() < 1e-6);

        for share in [0.0, 0.1, 0.25, 0.5, 0.77, 1.0] {
            let on = rail.at(share).expect("a place");

            assert!(
                on.at.distance(DVec3::X * share * 10.0) < 1e-6,
                "{share} {on:?}"
            );
            assert!(on.leads.distance(DVec3::X) < 1e-6);
        }
    }

    #[test]
    fn a_rail_that_closes_comes_back_to_where_it_left() {
        let open = Rail::through(&BENT, false);
        let closed = Rail::through(&BENT, true);

        assert!(closed.metres() > open.metres() + 5.0);
        assert!(closed.at(1.0).expect("an end").at.distance(BENT[0]) < 1e-9);
    }

    #[test]
    fn a_rail_of_no_points_is_nowhere_and_one_of_one_or_of_equal_ones_stands_still() {
        let one = Rail::through(&BENT[1..2], true);
        let equal = Rail::through(&[BENT[1]; 5], false);

        assert_eq!(Rail::through(&[], false).at(0.5), None);
        assert_eq!(one.at(0.5).expect("a place").at, BENT[1]);
        assert_eq!(equal.at(0.5).expect("a place").at, BENT[1]);
        assert_eq!(equal.at(0.5).expect("a place").leads, DVec3::ZERO);
    }

    #[test]
    fn a_rail_takes_no_more_points_than_it_may() {
        let points: Vec<DVec3> = (0..MOST_POINTS + 50).map(|x| DVec3::X * x as f64).collect();

        let rail = Rail::through(&points, false);

        assert!((rail.metres() - (MOST_POINTS - 1) as f64).abs() < 1e-6);
    }
}
