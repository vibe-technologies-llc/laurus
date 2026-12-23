use glam::{DVec2, DVec3};

use crate::{rail::Rail, sea::smoothly};

pub mod rapids;

const METRES_BETWEEN_STATIONS: f64 = 1.5;
const MOST_STATIONS: usize = 4096;
const STATIONS_OF_A_STRETCH: usize = 16;
const FLATTEST_WAY: f64 = 1e-6;
const TUCKED_UNDER: f64 = 0.02;
const LEAST_DEEP_TO_MEET: f64 = 1.0;
const TURNS_ABOUT_A_BEND_WITHIN: f64 = 5.0;
const AS_FAR_AS_THE_NEAREST_WITHIN: f64 = 0.2;
const LEVELS_ACROSS_OVER: f64 = 0.25;
const SLOWER_AT_THE_BANKS: f64 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way<'a> {
    pub points: &'a [DVec3],
    pub wide: f64,
    pub deep: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bank {
    pub away: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    pub at: DVec3,
    pub aside: DVec2,
    pub gone: f64,
    pub banks: [Bank; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Course {
    pub stations: Vec<Station>,
    stretches: Vec<[DVec2; 2]>,
    pub half: f64,
    pub deep: f64,
    least: DVec3,
    most: DVec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Running {
    pub height: f64,
    pub toward: DVec3,
    pub slope: DVec2,
    pub aside: f64,
}

fn flat(of: DVec3) -> DVec2 {
    DVec2::new(of.x, of.z)
}

pub fn as_fast_as_the_middle(share: f64) -> f64 {
    1.0 - SLOWER_AT_THE_BANKS * share * share
}

const fn bank_toward(aside: f64) -> usize {
    (aside > 0.0) as usize
}

impl Station {
    pub fn aside_at(&self, share: f64) -> f64 {
        self.banks[bank_toward(share)].away * share
    }

    pub fn beside(&self, metres: f64) -> DVec3 {
        let bank = &self.banks[bank_toward(metres)];
        let rises = (bank.height - self.at.y) * (metres.abs() / bank.away.max(FLATTEST_WAY));

        self.at + DVec3::new(self.aside.x, 0.0, self.aside.y) * metres + DVec3::Y * rises
    }
}

pub fn courses(ways: &[Way<'_>]) -> Vec<Option<Course>> {
    let alone: Vec<Option<Course>> = ways
        .iter()
        .map(|way| Course::alone(way.points, way.wide, way.deep))
        .collect();

    alone
        .iter()
        .enumerate()
        .map(|(number, course)| {
            let others: Vec<&Course> = alone
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != number)
                .filter_map(|(_, other)| other.as_ref())
                .collect();

            Some(course.clone()?.joined_to(&others).between_its_banks())
        })
        .collect()
}

impl Course {
    pub fn through(points: &[DVec3], wide: f64, deep: f64) -> Option<Self> {
        courses(&[Way { points, wide, deep }]).pop().flatten()
    }

    fn alone(points: &[DVec3], wide: f64, deep: f64) -> Option<Self> {
        if points.len() < 2
            || points.iter().any(|point| !point.is_finite())
            || !(wide > 0.0 && deep > 0.0)
        {
            return None;
        }

        let rail = Rail::through(points, false);
        let metres = rail.metres();
        let stretches = (metres / METRES_BETWEEN_STATIONS)
            .ceil()
            .clamp(1.0, (MOST_STATIONS - 1) as f64);

        let mut stations: Vec<Station> = Vec::with_capacity(stretches as usize + 1);
        let mut toward = DVec2::ZERO;
        let mut falls_to = f64::INFINITY;

        for station in 0..=stretches as usize {
            let share = station as f64 / stretches;
            let on = rail.at(share)?;

            toward = flat(on.leads).try_normalize().unwrap_or(toward);
            falls_to = falls_to.min(on.at.y);
            stations.push(Station {
                at: on.at.with_y(falls_to),
                aside: DVec2::new(-toward.y, toward.x),
                gone: metres * share,
                banks: [Bank {
                    away: wide * 0.5,
                    height: falls_to,
                }; 2],
            });
        }

        if metres < FLATTEST_WAY || stations.iter().any(|one| one.aside == DVec2::ZERO) {
            return None;
        }

        Some(Self::over(stations, wide * 0.5, deep))
    }

    fn over(stations: Vec<Station>, half: f64, deep: f64) -> Self {
        let stretches = (0..stations.len() - 1)
            .step_by(STATIONS_OF_A_STRETCH)
            .map(|first| {
                let end = (first + STATIONS_OF_A_STRETCH + 1).min(stations.len());
                let places = stations[first..end].iter().map(|station| flat(station.at));

                [
                    places.clone().fold(DVec2::INFINITY, DVec2::min) - half,
                    places.fold(DVec2::NEG_INFINITY, DVec2::max) + half,
                ]
            })
            .collect();
        let least = stations
            .iter()
            .map(|station| station.at)
            .fold(DVec3::INFINITY, DVec3::min);
        let most = stations
            .iter()
            .map(|station| station.at)
            .fold(DVec3::NEG_INFINITY, DVec3::max);

        Self {
            stations,
            stretches,
            half,
            deep,
            least: least - DVec3::new(half, deep, half),
            most: most + DVec3::new(half, 0.0, half),
        }
    }

    fn met_at(&self, place: DVec3, deep: f64) -> Option<f64> {
        let height = self.at(flat(place))?.height;
        let within = self.deep.max(deep).max(LEAST_DEEP_TO_MEET);

        ((height - place.y).abs() <= within).then_some(height - TUCKED_UNDER)
    }

    fn joined_to(self, others: &[&Self]) -> Self {
        let met: Vec<Option<f64>> = self
            .stations
            .iter()
            .map(|station| {
                others
                    .iter()
                    .filter_map(|other| other.met_at(station.at, self.deep))
                    .max_by(f64::total_cmp)
            })
            .collect();
        let Some(leaves) = met.iter().position(Option::is_none) else {
            return self;
        };
        let enters = met.len() - met.iter().rev().take_while(|met| met.is_some()).count();

        if leaves == 0 && enters == met.len() {
            return self;
        }

        let mut heights: Vec<f64> = self.stations.iter().map(|station| station.at.y).collect();

        for (station, met) in met.iter().enumerate() {
            if let Some(met) = met.filter(|_| station < leaves || station >= enters) {
                heights[station] = met;
            }
        }

        let backs_up_to = heights.get(enters).copied().unwrap_or(f64::NEG_INFINITY);
        let mut falls_to = f64::INFINITY;

        for (station, height) in heights.iter_mut().enumerate() {
            let least = if station < enters {
                backs_up_to
            } else {
                f64::NEG_INFINITY
            };

            falls_to = height.max(least).min(falls_to);
            *height = falls_to;
        }

        let stations = self
            .stations
            .into_iter()
            .zip(heights)
            .map(|(station, height)| Station {
                at: station.at.with_y(height),
                banks: station.banks.map(|bank| Bank { height, ..bank }),
                ..station
            })
            .collect();

        Self::over(stations, self.half, self.deep)
    }

    fn within(&self, metres: f64, of: DVec2) -> impl Iterator<Item = &Station> {
        self.stretches
            .iter()
            .enumerate()
            .filter(move |(_, [least, most])| {
                let beyond = metres - self.half;

                of.cmpge(*least - beyond).all() && of.cmple(*most + beyond).all()
            })
            .flat_map(|(stretch, _)| {
                let first = stretch * STATIONS_OF_A_STRETCH;
                let is_the_last = stretch + 1 == self.stretches.len();

                let end = if is_the_last {
                    self.stations.len()
                } else {
                    first + STATIONS_OF_A_STRETCH
                };

                self.stations[first..end].iter()
            })
    }

    fn bank_of(&self, station: &Station, side: f64) -> Bank {
        let from = flat(station.at);
        let toward = station.aside * side;
        let runs_beside = |other: &&Station| {
            (other.gone - station.gone).abs() < self.half * TURNS_ABOUT_A_BEND_WITHIN
                || (other.at.y - station.at.y).abs() <= self.deep.max(self.half)
        };

        let away = self
            .within(2.0 * self.half, from)
            .filter(runs_beside)
            .filter_map(|other| {
                let apart = flat(other.at) - from;
                let along = apart.dot(toward);

                (along > FLATTEST_WAY).then(|| apart.length_squared() / (2.0 * along))
            })
            .fold(self.half, f64::min);

        if away >= self.half {
            return Bank {
                away,
                height: station.at.y,
            };
        }

        let middle = from + toward * away;

        let (whole, weighed) = self
            .within(2.0 * self.half, middle)
            .filter(runs_beside)
            .map(|other| {
                let farther = (flat(other.at).distance(middle) / away.max(FLATTEST_WAY) - 1.0)
                    / AS_FAR_AS_THE_NEAREST_WITHIN;

                ((-farther * farther).exp(), other.at.y)
            })
            .fold((0.0, 0.0), |(whole, weighed), (weighs, height)| {
                (whole + weighs, weighed + weighs * height)
            });

        let level = weighed / whole;
        let bends = smoothly(0.0, LEVELS_ACROSS_OVER, 1.0 - away / self.half);

        Bank {
            away,
            height: station.at.y + (level - station.at.y) * bends,
        }
    }

    fn between_its_banks(self) -> Self {
        let stations = self
            .stations
            .iter()
            .map(|station| Station {
                banks: [-1.0, 1.0].map(|side| self.bank_of(station, side)),
                ..*station
            })
            .collect();

        Self { stations, ..self }
    }

    pub const fn bounds(&self) -> [DVec3; 2] {
        [self.least, self.most]
    }

    pub fn at(&self, place: DVec2) -> Option<Running> {
        if place.x < self.least.x
            || place.y < self.least.z
            || place.x > self.most.x
            || place.y > self.most.z
        {
            return None;
        }

        self.stretches
            .iter()
            .enumerate()
            .filter(|(_, [least, most])| place.cmpge(*least).all() && place.cmple(*most).all())
            .flat_map(|(stretch, _)| {
                let first = stretch * STATIONS_OF_A_STRETCH;
                let end = (first + STATIONS_OF_A_STRETCH + 1).min(self.stations.len());

                self.stations[first..end].windows(2)
            })
            .filter_map(|pair| self.between(&pair[0], &pair[1], place))
            .max_by(|one, other| one.height.total_cmp(&other.height))
    }

    pub fn height_nearest_to(&self, place: DVec3) -> Option<f64> {
        self.at(flat(place))
            .map(|running| running.height)
            .or_else(|| {
                self.stations
                    .iter()
                    .min_by(|one, other| {
                        let [one, other] =
                            [one, other].map(|station| station.at.distance_squared(place));

                        one.total_cmp(&other)
                    })
                    .map(|station| station.at.y)
            })
    }

    fn between(&self, from: &Station, to: &Station, place: DVec2) -> Option<Running> {
        let reach = self.half + from.at.distance(to.at);

        if flat(from.at).distance_squared(place) > reach * reach {
            return None;
        }

        let past = |station: &Station| (place - flat(station.at)).perp_dot(station.aside);
        let (behind, ahead) = (past(from), -past(to));

        if behind < 0.0 || ahead < 0.0 || behind + ahead <= 0.0 {
            return None;
        }

        let share = behind / (behind + ahead);
        let middle = flat(from.at).lerp(flat(to.at), share);
        let across = from.aside.lerp(to.aside, share).normalize_or(from.aside);

        let aside = (place - middle).dot(across);
        let bank = bank_toward(aside);
        let [near, far] = [from, to].map(|station| station.banks[bank]);

        let reaches = near.away + (far.away - near.away) * share;

        if aside.abs() > reaches {
            return None;
        }

        let rises = [(near, from), (far, to)].map(|(bank, station)| bank.height - station.at.y);
        let tilts = (rises[0] + (rises[1] - rises[0]) * share) / reaches.max(FLATTEST_WAY);

        let goes = to.at - from.at;
        let length = flat(goes).length();

        let falls = goes.y / length.max(FLATTEST_WAY);

        Some(Running {
            height: from.at.y + goes.y * share + tilts * aside.abs(),
            toward: goes.normalize_or_zero(),
            slope: flat(goes).normalize_or_zero() * falls + across * (tilts * aside.signum()),
            aside: aside / reaches.max(FLATTEST_WAY),
        })
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec2, DVec3};

    use super::{Course, Way, courses};

    const DOWN: [DVec3; 4] = [
        DVec3::new(0.0, 10.0, 0.0),
        DVec3::new(20.0, 7.0, 3.0),
        DVec3::new(38.0, 7.2, -10.0),
        DVec3::new(60.0, 0.0, -12.0),
    ];

    #[test]
    fn a_river_never_runs_up_whatever_its_points_say() {
        let river = Course::through(&DOWN, 6.0, 1.0).expect("a river");

        assert!(
            river
                .stations
                .is_sorted_by(|one, other| one.at.y >= other.at.y)
        );
        assert_eq!(river.stations[0].at, DOWN[0]);
        assert!((river.stations.last().expect("an end").at.y).abs() < 1e-9);
    }

    #[test]
    fn water_stands_between_the_banks_and_runs_down_along_them() {
        let river = Course::through(&DOWN, 6.0, 1.0).expect("a river");

        for pair in river.stations.windows(2) {
            let middle = pair[0].at.lerp(pair[1].at, 0.5);
            let at = DVec2::new(middle.x, middle.z);
            let aside = pair[0].aside.lerp(pair[1].aside, 0.5).normalize();
            let running = river.at(at).expect("the middle of it");

            assert!((running.height - middle.y).abs() < 0.02, "{running:?}");
            assert!(running.aside.abs() < 0.01);
            assert!(running.toward.dot(pair[1].at - pair[0].at) > 0.0);
            assert!(river.at(at + aside * 2.9).is_some());
            assert!(river.at(at + aside * 3.2).is_none());
        }
    }

    fn a_hairpin() -> Vec<DVec3> {
        [
            [0.0, 9.0, 0.0],
            [20.0, 8.0, 0.0],
            [40.0, 7.0, 0.5],
            [46.0, 6.6, 3.0],
            [48.0, 6.3, 6.0],
            [46.0, 6.0, 9.0],
            [40.0, 5.6, 11.5],
            [20.0, 4.6, 12.0],
            [0.0, 3.6, 18.0],
        ]
        .map(DVec3::from_array)
        .to_vec()
    }

    #[test]
    fn a_bend_sharper_than_half_the_width_does_not_fold_and_has_one_height_at_each_place() {
        let river = Course::through(&a_hairpin(), 16.0, 3.0).expect("a river");
        let mut trimmed = 0;

        for pair in river.stations.windows(2) {
            let [from, to] = [pair[0], pair[1]];

            let onward = DVec2::new(to.at.x - from.at.x, to.at.z - from.at.z);

            for share in [-1.0, 1.0] {
                let [here, there] = [from, to].map(|one| one.beside(one.aside_at(share)));

                let goes = DVec2::new(there.x - here.x, there.z - here.z);

                assert!(goes.dot(onward) > -0.05, "{goes} against {onward}");
                assert!((there.y - here.y).abs() < 0.45, "{here} to {there}");

                trimmed += usize::from(from.aside_at(share).abs() < 7.9);
            }
        }

        assert!(trimmed > 20, "{trimmed}");

        for place in [
            DVec2::new(36.0, 6.0),
            DVec2::new(30.0, 6.0),
            DVec2::new(41.0, 6.0),
        ] {
            let heights: Vec<f64> = [-0.05, 0.05]
                .map(|aside| river.at(place + DVec2::Y * aside).expect("water").height)
                .to_vec();

            assert!((heights[0] - heights[1]).abs() < 0.12, "{heights:?}");
        }
    }

    const MAIN: [DVec3; 3] = [
        DVec3::new(0.0, 5.0, 0.0),
        DVec3::new(50.0, 4.0, 0.0),
        DVec3::new(100.0, 3.0, 0.0),
    ];

    fn way(points: &[DVec3]) -> Way<'_> {
        Way {
            points,
            wide: 8.0,
            deep: 1.0,
        }
    }

    #[test]
    fn a_river_that_runs_into_another_ends_just_under_its_face_and_never_runs_up() {
        for ends_at in [3.2, 4.6] {
            let beside = [
                DVec3::new(20.0, 7.0, 40.0),
                DVec3::new(35.0, 5.5, 20.0),
                DVec3::new(50.0, ends_at, 0.0),
            ];

            let laid = courses(&[way(&MAIN), way(&beside)]);
            let [main, beside] = [&laid[0], &laid[1]].map(|one| one.as_ref().expect("a river"));

            assert_eq!(*main, Course::through(&MAIN, 8.0, 1.0).expect("a river"));
            assert!(
                beside
                    .stations
                    .is_sorted_by(|one, other| one.at.y >= other.at.y)
            );

            for station in &beside.stations {
                let at = DVec2::new(station.at.x, station.at.z);

                if let Some(over) = main.at(at) {
                    assert!(
                        (0.0..0.08).contains(&(over.height - station.at.y)),
                        "{over:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_river_that_parts_from_another_leaves_it_at_its_height() {
        let parts = [
            DVec3::new(40.0, 4.6, 0.0),
            DVec3::new(60.0, 4.2, 6.0),
            DVec3::new(90.0, 2.0, 30.0),
        ];

        let laid = courses(&[way(&parts), way(&MAIN)]);
        let [parts, main] = [&laid[0], &laid[1]].map(|one| one.as_ref().expect("a river"));

        let leaves = parts
            .stations
            .iter()
            .position(|station| main.at(DVec2::new(station.at.x, station.at.z)).is_none())
            .expect("it leaves");
        let [last, next] = [leaves - 1, leaves].map(|station| parts.stations[station]);
        let left = main
            .at(DVec2::new(last.at.x, last.at.z))
            .expect("still in it")
            .height;

        assert!(leaves > 4);
        assert!(
            (0.0..0.03).contains(&(left - last.at.y)),
            "{left} and {last:?}"
        );
        assert!(
            (0.0..0.15).contains(&(last.at.y - next.at.y)),
            "{last:?} to {next:?}"
        );
        assert!(
            parts
                .stations
                .is_sorted_by(|one, other| one.at.y >= other.at.y)
        );
    }

    #[test]
    fn a_river_far_over_another_does_not_meet_it() {
        let over = [DVec3::new(50.0, 14.0, -30.0), DVec3::new(50.0, 13.0, 30.0)];

        let laid = courses(&[way(&MAIN), way(&over)]);

        assert_eq!(laid[1], Course::through(&over, 8.0, 1.0));
    }

    #[test]
    fn what_cannot_be_a_river_is_none() {
        let one = [DVec3::ONE];
        let equal = [DVec3::ONE; 3];
        let straight_down = [DVec3::Y * 9.0, DVec3::ZERO];
        let nowhere = [DVec3::ZERO, DVec3::NAN];

        for points in [&one[..], &equal, &straight_down, &nowhere] {
            assert_eq!(Course::through(points, 4.0, 1.0), None);
        }

        assert_eq!(Course::through(&DOWN, 0.0, 1.0), None);
    }
}
