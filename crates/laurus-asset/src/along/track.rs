use std::{iter, ops::Range};

use glam::{DQuat, DVec3};
use laurus_core::{MOST_POINTS, Stretch};

const FARTHEST_POINT: f64 = 1e7;
const LEAST_BETWEEN_POINTS: f64 = 1e-3;
const SAMPLES_A_STRETCH: usize = 64;
const RADIANS_A_STATION: f64 = 5.0 * std::f64::consts::PI / 180.0;
const MOST_STATIONS: f64 = 65_536.0;
const TOO_STEEP_TO_TELL_UP: f64 = 0.9;
const FARTHEST_FROM_UPRIGHT: f64 = std::f64::consts::FRAC_PI_3;
const SHARE_OF_THE_ROOM_IN_A_BEND: f64 = 0.95;
const LEAST_BEND: f64 = 1e-9;
const ROOM_GAINED_A_METRE: f64 = 0.5;
const TIMES_ROUND_A_CLOSED_CURVE: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knot {
    pub at: DVec3,
    pub rolled: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Way<'a> {
    pub knots: &'a [Knot],
    pub closes: bool,
    pub upright: bool,
    pub longest: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    pub at: DVec3,
    pub leads: DVec3,
    pub up: DVec3,
    pub side: DVec3,
    pub bends: Option<Bend>,
    pub rolled: f64,
    pub gone: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    pub inward: DVec3,
    pub room: f64,
    pub room_behind: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub stations: Vec<Station>,
    pub knots: Vec<usize>,
    pub closes: bool,
    pub upright: bool,
}

struct Sampled {
    shares: Vec<f64>,
    costs: Vec<f64>,
}

fn sound(knots: &[Knot], closes: bool) -> Vec<Knot> {
    let mut kept: Vec<Knot> = Vec::with_capacity(knots.len().min(MOST_POINTS));

    let can_be_told = |knot: &&Knot| {
        knot.at.is_finite() && knot.at.abs().max_element() <= FARTHEST_POINT && {
            knot.rolled.is_finite()
        }
    };

    for knot in knots.iter().filter(can_be_told) {
        if kept
            .last()
            .is_none_or(|last| last.at.distance(knot.at) > LEAST_BETWEEN_POINTS)
        {
            kept.push(*knot);
        }

        if kept.len() == MOST_POINTS {
            break;
        }
    }

    while closes
        && kept.len() > 1
        && kept[0].at.distance(kept[kept.len() - 1].at) <= LEAST_BETWEEN_POINTS
    {
        kept.pop();
    }

    kept
}

fn sampled(stretch: Stretch, longest: f64) -> Sampled {
    let shares: Vec<f64> = (0..=SAMPLES_A_STRETCH)
        .map(|sample| sample as f64 / SAMPLES_A_STRETCH as f64)
        .collect();
    let places: Vec<DVec3> = shares.iter().map(|share| stretch.at(*share)).collect();
    let chords: Vec<DVec3> = places.windows(2).map(|pair| pair[1] - pair[0]).collect();

    let mut costs = vec![0.0];
    let mut cost = 0.0;

    for (sample, chord) in chords.iter().enumerate() {
        let turned = |other: Option<&DVec3>| {
            other
                .filter(|other| other.length() > 0.0 && chord.length() > 0.0)
                .map_or(0.0, |other| other.angle_between(*chord))
        };
        let before = turned(sample.checked_sub(1).and_then(|before| chords.get(before)));
        let after = turned(chords.get(sample + 1));

        cost += chord.length() / longest + before.midpoint(after) / RADIANS_A_STATION;
        costs.push(cost);
    }

    Sampled { shares, costs }
}

impl Sampled {
    fn cost(&self) -> f64 {
        self.costs[SAMPLES_A_STRETCH]
    }

    fn share_at(&self, cost: f64) -> f64 {
        let after = self
            .costs
            .partition_point(|before| *before < cost)
            .clamp(1, SAMPLES_A_STRETCH);
        let [from, to] = [self.costs[after - 1], self.costs[after]];

        let within = if to > from {
            ((cost - from) / (to - from)).clamp(0.0, 1.0)
        } else {
            0.0
        };

        self.shares[after - 1] + (self.shares[after] - self.shares[after - 1]) * within
    }
}

fn eased(share: f64) -> f64 {
    share * share * (3.0 - 2.0 * share)
}

fn stations_through(way: &Way<'_>, knots: &[Knot]) -> (Vec<Station>, Vec<usize>) {
    let points: Vec<DVec3> = knots.iter().map(|knot| knot.at).collect();
    let stretches = Stretch::all_through(&points, way.closes);
    let samples: Vec<Sampled> = stretches
        .iter()
        .map(|stretch| sampled(*stretch, way.longest))
        .collect();

    let cost: f64 = samples.iter().map(Sampled::cost).sum();
    let widened = (cost / MOST_STATIONS).max(1.0);

    let station = |at: DVec3, rolled: f64, gone: f64| Station {
        at,
        leads: DVec3::NEG_Z,
        up: DVec3::Y,
        side: DVec3::X,
        bends: None,
        rolled,
        gone,
    };

    let mut stations = vec![station(knots[0].at, knots[0].rolled, 0.0)];
    let mut starts = vec![0];
    let mut gone = 0.0;

    for (number, (stretch, sampled)) in stretches.iter().zip(&samples).enumerate() {
        let [from, to] = [knots[number], knots[(number + 1) % knots.len()]];
        let count = (sampled.cost() / widened).ceil().max(1.0) as usize;

        let places: Vec<DVec3> = (0..=count)
            .map(|station| match station {
                0 => from.at,
                last if last == count => to.at,
                _ => stretch.at(sampled.share_at(sampled.cost() * station as f64 / count as f64)),
            })
            .collect();
        let metres: f64 = places
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum();

        let mut within = 0.0;

        for pair in places.windows(2) {
            within += pair[0].distance(pair[1]);

            let share = eased((within / metres.max(f64::MIN_POSITIVE)).min(1.0));

            stations.push(station(
                pair[1],
                from.rolled + (to.rolled - from.rolled) * share,
                gone + within,
            ));
        }

        gone += metres;
        starts.push(stations.len() - 1);
    }

    (stations, starts)
}

fn ways_between(stations: &[Station], upright: bool) -> Vec<DVec3> {
    let mut ways: Vec<DVec3> = stations
        .windows(2)
        .map(|pair| {
            let goes = pair[1].at - pair[0].at;

            if upright { goes.with_y(0.0) } else { goes }
        })
        .collect();

    let first = ways
        .iter()
        .find(|way| way.length() > LEAST_BETWEEN_POINTS)
        .copied()
        .unwrap_or(DVec3::X);
    let mut before = first.normalize();

    for way in &mut ways {
        if way.length() > LEAST_BEND {
            before = way.normalize();
        } else {
            *way = before * LEAST_BEND;
        }
    }

    ways
}

fn bend_between(before: DVec3, after: DVec3) -> Option<Bend> {
    let [one, other] = [before.normalize(), after.normalize()];

    let inward = (other - one).try_normalize()?;
    let half = one.angle_between(other) / 2.0;

    (half > LEAST_BEND).then(|| Bend {
        inward,
        room: before.length().min(after.length()) / (2.0 * half.tan().abs())
            * SHARE_OF_THE_ROOM_IN_A_BEND,
        room_behind: f64::INFINITY,
    })
}

impl Bend {
    pub fn keeps(&self, away: DVec3) -> DVec3 {
        let inward = away.dot(self.inward);

        away + self.inward * (inward.clamp(-self.room_behind, self.room) - inward)
    }

    fn beside(&self, metres: f64) -> Self {
        let gained = metres * ROOM_GAINED_A_METRE;

        Self {
            inward: self.inward,
            room: self.room + gained,
            room_behind: self.room_behind + gained,
        }
    }

    fn within(&self, other: &Self) -> Self {
        let [ahead, behind] = if self.inward.dot(other.inward) < 0.0 {
            [other.room_behind, other.room]
        } else {
            [other.room, other.room_behind]
        };

        Self {
            inward: self.inward,
            room: self.room.min(ahead),
            room_behind: self.room_behind.min(behind),
        }
    }
}

fn narrows(station: &mut Station, next_to: &Station) {
    let Some(beside) = next_to
        .bends
        .map(|bend| bend.beside(station.at.distance(next_to.at)))
    else {
        return;
    };

    station.bends = Some(station.bends.map_or(beside, |own| own.within(&beside)));
}

fn any_across(leads: DVec3) -> DVec3 {
    let least = if leads.x.abs() < TOO_STEEP_TO_TELL_UP {
        DVec3::X
    } else {
        DVec3::Z
    };

    least.reject_from(leads).normalize()
}

fn signed_turn(from: DVec3, to: DVec3, about: DVec3) -> f64 {
    from.cross(to).dot(about).atan2(from.dot(to))
}

impl Track {
    pub fn through(way: &Way<'_>) -> Option<Self> {
        let knots = sound(way.knots, way.closes);

        if knots.len() < 2 || way.longest.is_nan() || way.longest <= 0.0 {
            return None;
        }

        let closes = way.closes && knots.len() > 2;
        let (stations, starts) = stations_through(&Way { closes, ..*way }, &knots);

        let mut track = Self {
            stations,
            knots: starts,
            closes,
            upright: way.upright,
        };

        track.is_framed();

        Some(track)
    }

    #[must_use]
    pub fn on_the_ground(
        mut self,
        aside: f64,
        above: f64,
        ground: impl Fn(DVec3) -> Option<DVec3>,
    ) -> Self {
        for station in &mut self.stations {
            let asked = station.at + station.side * aside;
            let stands = ground(asked).unwrap_or(asked);

            station.at += stands - asked + DVec3::Y * above;
        }

        if self.closes
            && let Some(first) = self.stations.first().map(|first| first.at)
            && let Some(last) = self.stations.last_mut()
        {
            last.at = first;
        }

        self.is_framed();

        self
    }

    pub fn metres(&self) -> f64 {
        self.stations.last().map_or(0.0, |last| last.gone)
    }

    pub fn stretches(&self) -> impl Iterator<Item = Range<usize>> {
        self.knots.windows(2).map(|pair| pair[0]..pair[1])
    }

    pub fn metres_of_each_stretch(&self) -> Vec<f64> {
        self.stretches()
            .map(|stretch| self.metres_between(stretch))
            .collect()
    }

    fn metres_between(&self, stations: Range<usize>) -> f64 {
        self.stations[stations.start..=stations.end]
            .windows(2)
            .map(|pair| pair[0].at.distance(pair[1].at))
            .sum()
    }

    fn is_framed(&mut self) {
        self.leads_and_bends();

        if self.upright {
            self.stands_plumb();
        } else {
            self.turns_as_little_as_it_can();
        }

        for station in &mut self.stations {
            let about = station.side.cross(station.up).normalize_or(DVec3::NEG_Z);
            let rolled = DQuat::from_axis_angle(-about, station.rolled);

            station.up = rolled * station.up;
            station.side = rolled * station.side;
        }

        if self.closes
            && let Some(first) = self.stations.first().copied()
            && let Some(last) = self.stations.last_mut()
        {
            *last = Station {
                gone: last.gone,
                ..first
            };
        }
    }

    fn leads_and_bends(&mut self) {
        let ways = ways_between(&self.stations, false);
        let across = ways_between(&self.stations, self.upright);
        let last = ways.len() - 1;
        let closes = self.closes;

        let about = |ways: &[DVec3], station: usize| {
            let before = match station {
                0 if closes => ways[last],
                0 => ways[0],
                _ => ways[station - 1],
            };
            let after = match station {
                past if past > last && closes => ways[0],
                past if past > last => ways[last],
                _ => ways[station],
            };

            [before, after]
        };

        for (number, station) in self.stations.iter_mut().enumerate() {
            let [before, after] = about(&ways, number);
            let [before_across, after_across] = about(&across, number);

            station.leads =
                (before.normalize() + after.normalize()).normalize_or(after.normalize());
            station.side = (before_across.normalize() + after_across.normalize())
                .normalize_or(after_across.normalize());
            station.bends = bend_between(before_across, after_across);
        }

        self.narrows_little_by_little();
    }

    fn narrows_little_by_little(&mut self) {
        let last = self.stations.len() - 1;
        let times = if self.closes {
            TIMES_ROUND_A_CLOSED_CURVE
        } else {
            1
        };

        for _ in 0..times {
            for station in 1..=last {
                let before = self.stations[station - 1];

                narrows(&mut self.stations[station], &before);
            }

            for station in (0..last).rev() {
                let after = self.stations[station + 1];

                narrows(&mut self.stations[station], &after);
            }

            if self.closes {
                let first = self.stations[0];

                narrows(&mut self.stations[last], &first);
            }
        }
    }

    fn stands_plumb(&mut self) {
        for station in &mut self.stations {
            let heads = station.side;

            station.up = DVec3::Y;
            station.side = heads.cross(DVec3::Y).normalize_or(DVec3::X);
        }
    }

    fn turns_as_little_as_it_can(&mut self) {
        let tells_up = |leads: DVec3| {
            (leads.y.abs() < TOO_STEEP_TO_TELL_UP).then(|| DVec3::Y.reject_from(leads).normalize())
        };
        let first = tells_up(self.stations[0].leads);

        let mut is_anchored = first.is_some();
        let mut anchor = 0;
        let mut up = first.unwrap_or_else(|| any_across(self.stations[0].leads));

        self.stations[0].up = up;

        for next in 1..self.knots.len() {
            let [from, to] = [self.knots[next - 1], self.knots[next]];

            for station in from + 1..=to {
                let [before, leads] = [station - 1, station].map(|at| self.stations[at].leads);

                up = (DQuat::from_rotation_arc(before, leads) * up)
                    .reject_from(leads)
                    .try_normalize()
                    .unwrap_or_else(|| any_across(leads));
                self.stations[station].up = up;
            }

            let leads = self.stations[to].leads;
            let comes_round = self.closes && next == self.knots.len() - 1;

            let wanted = if comes_round {
                Some(self.stations[0].up)
            } else {
                tells_up(leads).map(|upright| {
                    if is_anchored && upright.dot(up) < 0.0 {
                        -upright
                    } else {
                        upright
                    }
                })
            };
            let Some(turn) = wanted
                .map(|wanted| signed_turn(up, wanted, leads))
                .filter(|turn| comes_round || !is_anchored || turn.abs() <= FARTHEST_FROM_UPRIGHT)
            else {
                continue;
            };

            if is_anchored || comes_round {
                self.turns_little_by_little(anchor..to, turn);
            } else {
                self.turns_wholly(0..to, turn);
            }

            is_anchored = true;
            anchor = to;
            up = self.stations[to].up;
        }

        for station in &mut self.stations {
            station.side = station.leads.cross(station.up);
        }
    }

    fn turns_wholly(&mut self, between: Range<usize>, turn: f64) {
        for station in &mut self.stations[between.start..=between.end] {
            station.up = DQuat::from_axis_angle(station.leads, turn) * station.up;
        }
    }

    fn turns_little_by_little(&mut self, between: Range<usize>, turn: f64) {
        let metres = self.metres_between(between.clone()).max(f64::MIN_POSITIVE);
        let stations = &mut self.stations[between.start..=between.end];

        let gone: Vec<f64> = iter::once(0.0)
            .chain(stations.windows(2).scan(0.0, |gone, pair| {
                *gone += pair[0].at.distance(pair[1].at);

                Some(*gone)
            }))
            .collect();

        for (station, gone) in stations.iter_mut().zip(gone).skip(1) {
            station.up = DQuat::from_axis_angle(station.leads, turn * gone / metres) * station.up;
        }
    }

    pub fn at(&self, gone: f64) -> Station {
        let after = self
            .stations
            .partition_point(|station| station.gone < gone)
            .clamp(1, self.stations.len() - 1);
        let [from, to] = [self.stations[after - 1], self.stations[after]];

        let share = if to.gone > from.gone {
            ((gone - from.gone) / (to.gone - from.gone)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let toward = |one: DVec3, other: DVec3| one.lerp(other, share).normalize_or(other);

        let leads = toward(from.leads, to.leads);
        let up = toward(from.up, to.up);

        Station {
            at: from.at.lerp(to.at, share),
            leads,
            up,
            side: toward(from.side, to.side),
            bends: None,
            rolled: from.rolled + (to.rolled - from.rolled) * share,
            gone,
        }
    }
}
