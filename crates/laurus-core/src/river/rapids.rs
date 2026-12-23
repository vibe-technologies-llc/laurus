use std::{
    hash::{Hash, Hasher},
    ops::Range,
};

use glam::{DVec2, DVec3};

use super::{Course, METRES_BETWEEN_STATIONS, Station, as_fast_as_the_middle, flat};
use crate::sea::{shore::Soundings, smoothly};

pub const STATIONS_OF_A_REACH: usize = 64;
const STATIONS_BEFORE: usize = 6;
const STATIONS_AFTER: usize = 2;
const APART: f64 = 0.25;
const HIGHEST_ROCK: f64 = 30.0;
const METRES_BETWEEN_TWO_LEVELS: f64 = 2.0;
const WHITE_FROM: f64 = 0.4;
const WHOLLY_WHITE_FROM: f64 = 2.2;
const FEELS_THE_MIDDLE_BY: f64 = 0.4;
const STRIKES_AHEAD_WITHIN: usize = 3;
const WHERE_IT_STRIKES: f64 = 1.0;
const WHERE_IT_CLOSES_BEHIND: f64 = 0.85;
const WHERE_IT_RUBS: f64 = 0.6;
const LASTS_SECONDS: f64 = 1.3;
const SPREADS_TO_A_SIDE_BY: f64 = 0.1;
const HARDLY_WHITE: u8 = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct Reach {
    pub stations: Vec<Station>,
    pub half: f64,
    pub speed: f64,
    middle: DVec3,
    around: DVec2,
    from: f64,
    metres: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Whitened {
    pub from: DVec2,
    pub apart: f64,
    pub across: usize,
    pub along: usize,
    pub places: Vec<u8>,
}

struct Levels {
    from: DVec2,
    across: usize,
    along: usize,
    heights: Vec<f64>,
}

pub struct Sounding<'a> {
    reach: &'a Reach,
    levels: Levels,
    soundings: Soundings,
}

impl Course {
    pub fn reaches(&self, speed: f64) -> Vec<Reach> {
        let last = self.stations.len() - 1;

        (0..last)
            .step_by(STATIONS_OF_A_REACH)
            .map(|first| {
                let end = (first + STATIONS_OF_A_REACH).min(last);

                self.reach(first..end, speed)
            })
            .collect()
    }

    fn reach(&self, stretch: Range<usize>, speed: f64) -> Reach {
        let from = self.stations[stretch.start].gone;
        let metres = self.stations[stretch.end].gone - from;

        let first = stretch.start.saturating_sub(STATIONS_BEFORE);
        let end = (stretch.end + STATIONS_AFTER + 1).min(self.stations.len());

        let stations = self.stations[first..end].to_vec();
        let places = stations.iter().map(|station| station.at);

        let least = places.clone().fold(DVec3::INFINITY, DVec3::min);
        let most = places.fold(DVec3::NEG_INFINITY, DVec3::max);

        Reach {
            stations,
            half: self.half,
            speed,
            middle: (least + most) * 0.5,
            around: flat(most - least) * 0.5 + self.half + APART,
            from,
            metres,
        }
    }
}

impl Levels {
    fn of(reach: &Reach) -> Self {
        let from = flat(reach.middle) - reach.around;
        let [across, along] = (reach.around * 2.0 / METRES_BETWEEN_TWO_LEVELS)
            .to_array()
            .map(|many| many.ceil() as usize + 1);

        let heights = (0..across * along)
            .map(|place| {
                let at = from
                    + DVec2::new((place % across) as f64, (place / across) as f64)
                        * METRES_BETWEEN_TWO_LEVELS;

                reach.level_nearest(at)
            })
            .collect();

        Self {
            from,
            across,
            along,
            heights,
        }
    }

    fn at(&self, place: DVec2) -> f64 {
        let most = DVec2::new(self.across as f64 - 1.0, self.along as f64 - 1.0);
        let on = ((place - self.from) / METRES_BETWEEN_TWO_LEVELS).clamp(DVec2::ZERO, most);

        let first = on.floor().min(most - 1.0).max(DVec2::ZERO);
        let share = on - first;
        let height = |over: usize, down: usize| {
            let over = (first.x as usize + over).min(self.across - 1);
            let down = (first.y as usize + down).min(self.along - 1);

            self.heights[down * self.across + over]
        };

        let row = |down| height(0, down) + (height(1, down) - height(0, down)) * share.x;

        row(0) + (row(1) - row(0)) * share.y
    }
}

impl Reach {
    pub fn bounds(&self) -> [DVec3; 2] {
        let [lowest, highest] = [f64::min, f64::max].map(|fold| {
            self.stations
                .iter()
                .map(|station| station.at.y)
                .fold(self.middle.y, fold)
        });
        let around = |height: f64, way: f64| {
            DVec3::new(
                self.middle.x + self.around.x * way,
                height,
                self.middle.z + self.around.y * way,
            )
        };

        [
            around(lowest - Soundings::deepest(), -1.0),
            around(highest + HIGHEST_ROCK, 1.0),
        ]
    }

    pub fn signs(&self, hasher: &mut impl Hasher) {
        let of_stations = self.stations.iter().flat_map(|station| {
            [
                station.at.x,
                station.at.y,
                station.at.z,
                station.aside.x,
                station.aside.y,
                station.gone,
            ]
        });

        for part in [self.half, self.speed].into_iter().chain(of_stations) {
            part.to_bits().hash(hasher);
        }
    }

    fn level_nearest(&self, place: DVec2) -> f64 {
        self.stations
            .iter()
            .min_by(|one, other| {
                let [one, other] =
                    [one, other].map(|station| flat(station.at).distance_squared(place));

                one.total_cmp(&other)
            })
            .map_or(self.middle.y, |station| station.at.y)
    }

    pub fn sounded(&self) -> Option<Sounding<'_>> {
        (self.speed > WHITE_FROM).then_some(())?;

        Some(Sounding {
            levels: Levels::of(self),
            soundings: Soundings::as_fine_as(self.around, APART)?,
            reach: self,
        })
    }

    fn place(&self, gone: f64, aside: f64) -> DVec2 {
        let first = self.stations[0].gone;
        let last = self.stations.len() - 1;

        let on = ((gone - first) / self.metres_between()).clamp(0.0, last as f64);
        let station = (on as usize).min(last - 1);

        let share = on - station as f64;
        let [from, to] = [&self.stations[station], &self.stations[station + 1]];

        flat(from.at).lerp(flat(to.at), share)
            + from.aside.lerp(to.aside, share).normalize_or(from.aside) * aside
    }

    fn metres_between(&self) -> f64 {
        let [first, second] = [0, 1].map(|station| self.stations[station].gone);

        (second - first).clamp(f64::MIN_POSITIVE, METRES_BETWEEN_STATIONS)
    }
}

impl Sounding<'_> {
    pub fn meets(&mut self, corners: [DVec3; 3], is_ground: bool) {
        let middle = flat(self.reach.middle);
        let around = self.reach.around;

        let [least, most] = [DVec2::min, DVec2::max].map(|fold| {
            let [a, b, c] = corners.map(|corner| flat(corner) - middle);

            fold(fold(a, b), c)
        });

        if least.cmpgt(around).any() || most.cmplt(-around).any() {
            return;
        }

        self.soundings.meets(
            corners.map(|corner| {
                let place = flat(corner);
                let [x, z] = (place - middle).to_array();

                DVec3::new(x, corner.y - self.levels.at(place), z)
            }),
            is_ground,
        );
    }

    pub fn whitened(&self) -> Option<Whitened> {
        let reach = self.reach;
        let middle = flat(reach.middle);
        let across = (2.0 * reach.half / APART).ceil() as usize + 1;
        let starts = reach.stations[0].gone;

        let before = ((reach.from - starts) / APART).floor() as usize;
        let along = (reach.metres / APART).ceil() as usize + 1;

        let rows = before + along + STRIKES_AHEAD_WITHIN;

        let starts = reach.from - before as f64 * APART;
        let aside_of = |column: usize| column as f64 * APART - reach.half;

        let is_dry: Vec<bool> = (0..rows * across)
            .map(|place| {
                let gone = starts + (place / across) as f64 * APART;
                let at = reach.place(gone, aside_of(place % across));

                self.soundings.is_dry_at(at - middle)
            })
            .collect();

        let mut whitens = vec![0.0; rows * across];

        for row in 0..rows - STRIKES_AHEAD_WITHIN {
            for column in 0..across {
                if is_dry[row * across + column] {
                    continue;
                }

                let runs = as_fast_as_the_middle((aside_of(column) / reach.half).clamp(-1.0, 1.0));
                let speed = reach.speed * runs;
                let strikes = (1..=STRIKES_AHEAD_WITHIN)
                    .filter(|ahead| is_dry[(row + ahead) * across + column])
                    .map(|ahead| WHERE_IT_STRIKES / ahead as f64)
                    .fold(0.0, f64::max);
                let beside = column.saturating_sub(1)..(column + 2).min(across);

                let rubs = beside.clone().any(|beside| is_dry[row * across + beside]);
                let closes = row > 0 && is_dry[(row - 1) * across + column];

                let made = strikes
                    .max(if rubs { WHERE_IT_RUBS } else { 0.0 })
                    .max(if closes { WHERE_IT_CLOSES_BEHIND } else { 0.0 })
                    * smoothly(
                        WHITE_FROM,
                        WHOLLY_WHITE_FROM,
                        reach.speed * runs.max(FEELS_THE_MIDDLE_BY),
                    );
                let came = if row == 0 {
                    0.0
                } else {
                    let whole: f64 = beside
                        .map(|from| {
                            let share = if from == column {
                                1.0 - 2.0 * SPREADS_TO_A_SIDE_BY
                            } else {
                                SPREADS_TO_A_SIDE_BY
                            };

                            share * whitens[(row - 1) * across + from]
                        })
                        .sum();

                    whole * (-APART / (LASTS_SECONDS * speed)).exp()
                };

                whitens[row * across + column] = made.max(came);
            }
        }

        let as_white_as_beside = |row: usize, column: usize| {
            let place = row * across + column;

            if !is_dry[place] {
                return whitens[place];
            }

            (row.saturating_sub(1)..(row + 2).min(rows))
                .flat_map(|row| {
                    (column.saturating_sub(1)..(column + 2).min(across))
                        .map(move |column| row * across + column)
                })
                .map(|beside| whitens[beside])
                .fold(0.0, f64::max)
        };
        let places: Vec<u8> = (before..before + along)
            .flat_map(|row| (0..across).map(move |column| (row, column)))
            .map(|(row, column)| (as_white_as_beside(row, column) * 255.0).round() as u8)
            .collect();

        places
            .iter()
            .any(|white| *white > HARDLY_WHITE)
            .then_some(Whitened {
                from: DVec2::new(-reach.half, reach.from),
                apart: APART,
                across,
                along,
                places,
            })
    }
}

impl Whitened {
    pub fn at(&self, aside: f64, gone: f64) -> f64 {
        let on = (DVec2::new(aside, gone) - self.from) / self.apart;
        let [column, row] = [(on.x, self.across), (on.y, self.along)]
            .map(|(on, many)| on.round().clamp(0.0, many as f64 - 1.0) as usize);

        f64::from(self.places[row * self.across + column]) / 255.0
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::{Reach, Whitened};
    use crate::river::Course;

    const HALF: f64 = 5.0;

    fn a_slab(least: DVec3, most: DVec3) -> Vec<[DVec3; 3]> {
        let at = |x: bool, y: bool, z: bool| {
            let part = |is_most: bool, axis: usize| if is_most { most[axis] } else { least[axis] };

            DVec3::new(part(x, 0), part(y, 1), part(z, 2))
        };
        let faces = [
            [
                at(false, true, false),
                at(false, true, true),
                at(true, true, true),
                at(true, true, false),
            ],
            [
                at(false, false, false),
                at(false, true, false),
                at(true, true, false),
                at(true, false, false),
            ],
            [
                at(false, false, true),
                at(true, false, true),
                at(true, true, true),
                at(false, true, true),
            ],
            [
                at(false, false, false),
                at(false, false, true),
                at(false, true, true),
                at(false, true, false),
            ],
            [
                at(true, false, false),
                at(true, true, false),
                at(true, true, true),
                at(true, false, true),
            ],
        ];

        faces
            .into_iter()
            .flat_map(|[a, b, c, d]| [[a, b, c], [a, c, d]])
            .collect()
    }

    fn down(speed: f64, falls: f64, stands: &[[DVec3; 3]]) -> Vec<Option<Whitened>> {
        let points = [DVec3::Y * 20.0, DVec3::new(200.0, 20.0 - falls, 0.0)];
        let course = Course::through(&points, 2.0 * HALF, 1.0).expect("a river");

        course
            .reaches(speed)
            .iter()
            .map(|reach: &Reach| {
                let mut sounding = reach.sounded()?;

                for corners in stands {
                    sounding.meets(*corners, false);
                }

                sounding.whitened()
            })
            .collect()
    }

    fn a_rock_and_two_banks(falls: f64) -> Vec<[DVec3; 3]> {
        let high = 21.0;
        let rock = a_slab(
            DVec3::new(50.0, 18.0 - falls, -1.0),
            DVec3::new(52.0, high, 1.0),
        );
        let banks = [-7.0, 4.0].map(|z| {
            a_slab(
                DVec3::new(-10.0, 18.0 - falls, z),
                DVec3::new(210.0, high, z + 3.0),
            )
        });

        rock.into_iter()
            .chain(banks.into_iter().flatten())
            .collect()
    }

    #[test]
    fn a_river_is_white_where_it_strikes_a_rock_and_behind_it_and_along_its_banks() {
        for falls in [0.0, 6.0] {
            let white = down(2.5, falls, &a_rock_and_two_banks(falls));
            let near = white[0].as_ref().expect("a rock stands in it");

            assert!(near.at(0.0, 49.7) > 0.5, "{}", near.at(0.0, 49.7));
            assert!(near.at(0.0, 45.0) < 0.05);
            assert!(near.at(0.0, 52.7) > 0.4);
            assert!(near.at(0.0, 53.0) > 1.5 * near.at(0.0, 56.0));
            assert!(near.at(0.0, 62.0) < 0.05);
            assert!(near.at(3.8, 20.0) > 0.05);
            assert!(near.at(2.0, 20.0) < 0.5 * near.at(3.8, 20.0));
        }
    }

    #[test]
    fn a_slow_river_and_one_with_nothing_in_its_way_are_not_white() {
        let slow = down(0.4, 0.0, &a_rock_and_two_banks(0.0));
        let open = down(3.0, 0.0, &[]);

        assert!(slow.iter().chain(&open).all(Option::is_none));
    }

    #[test]
    fn the_foam_of_a_reach_goes_on_in_the_next() {
        let edge = 96.0;
        let rock = a_slab(
            DVec3::new(edge - 3.0, 10.0, -1.0),
            DVec3::new(edge - 1.0, 22.0, 1.0),
        );
        let white = down(3.0, 0.0, &rock);

        let [before, after] =
            [0, 1].map(|reach| white[reach].as_ref().expect("foam in both").at(0.0, edge));

        assert!(before > 0.3, "{before}");
        assert!((before - after).abs() < 0.1, "{before} and {after}");
    }
}
