use glam::{DVec2, DVec3};

use crate::rail::Rail;

const METRES_BETWEEN_STATIONS: f64 = 1.5;
const MOST_STATIONS: usize = 4096;
const STATIONS_OF_A_STRETCH: usize = 16;
const FLATTEST_WAY: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    pub at: DVec3,
    pub aside: DVec2,
    pub gone: f64,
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

impl Station {
    pub fn beside(&self, metres: f64) -> DVec3 {
        self.at + DVec3::new(self.aside.x, 0.0, self.aside.y) * metres
    }
}

impl Course {
    pub fn through(points: &[DVec3], wide: f64, deep: f64) -> Option<Self> {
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
            });
        }

        if metres < FLATTEST_WAY || stations.iter().any(|one| one.aside == DVec2::ZERO) {
            return None;
        }

        let half = wide * 0.5;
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

        Some(Self {
            stations,
            stretches,
            half,
            deep,
            least: least - DVec3::new(half, deep, half),
            most: most + DVec3::new(half, 0.0, half),
        })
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

        if aside.abs() > self.half {
            return None;
        }

        let goes = to.at - from.at;
        let length = flat(goes).length();

        let falls = goes.y / length.max(FLATTEST_WAY);

        Some(Running {
            height: from.at.y + goes.y * share,
            toward: goes.normalize_or_zero(),
            slope: flat(goes).normalize_or_zero() * falls,
            aside: aside / self.half,
        })
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec2, DVec3};

    use super::Course;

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
