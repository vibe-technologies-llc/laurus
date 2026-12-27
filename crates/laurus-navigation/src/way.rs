use std::{
    cmp::{Ordering, Reverse},
    collections::{BTreeMap, BTreeSet, BinaryHeap},
};

use glam::{DVec2, DVec3};

use crate::{
    error::{Error, Result},
    link::{Able, Link, METRES_A_PASSAGE_COSTS},
    mesh::{Leads, Mesh, Spot},
    seen::Seen,
    tile::TileAt,
};

pub const MOST_SEARCHED: usize = 4096;

const TOO_LITTLE_TO_MATTER: f64 = 1e-9;
const STOOD_ON_WITHIN: f64 = 1e-6;
const TIMES_A_PLACE_ON_A_SIDE_IS_HALVED: usize = 14;
const TIMES_A_WAY_OVER_KINDS_IS_PULLED: usize = 8;
const PULLED_ENOUGH_WITHIN: f64 = 1e-3;

#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    pub points: Vec<DVec3>,
    pub spots: Vec<Spot>,
    pub reaches: bool,
    pub crossed: Vec<Crossed>,
    pub(crate) costs_more: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossed {
    pub begins: usize,
    pub link: Link,
}

#[derive(Clone, Copy, Debug)]
struct Gate {
    between: [DVec3; 2],
    kept: [DVec3; 2],
    at: DVec3,
    times: [f64; 2],
}

#[derive(Clone, Copy, Debug)]
enum Through {
    Side(Gate),
    Link(Link),
}

#[derive(Clone, Copy, Debug)]
struct Open {
    guess: f64,
    spot: Spot,
}

#[derive(Clone, Copy, Debug)]
struct Reached {
    gone: f64,
    at: DVec3,
    from: Option<(Spot, Through)>,
}

#[derive(Debug)]
struct Ahead {
    to: DVec3,
    least_times: f64,
    passages_begin_at: Vec<DVec3>,
    least_beyond_a_passage: f64,
}

impl Ahead {
    fn of<'a>(to: DVec3, least_times: f64, passages: impl Iterator<Item = &'a Link>) -> Self {
        let mut passages_begin_at = Vec::new();
        let mut least_beyond_a_passage = f64::INFINITY;

        for link in passages {
            passages_begin_at.push(link.from);
            least_beyond_a_passage = least_beyond_a_passage
                .min(link.to.distance(to) * least_times + METRES_A_PASSAGE_COSTS);
        }

        Self {
            to,
            least_times,
            passages_begin_at,
            least_beyond_a_passage,
        }
    }

    fn least_from(&self, at: DVec3) -> f64 {
        let straight = at.distance(self.to) * self.least_times;

        let by_a_passage = self
            .passages_begin_at
            .iter()
            .map(|begins| at.distance(*begins) * self.least_times)
            .fold(f64::INFINITY, f64::min)
            + self.least_beyond_a_passage;

        straight.min(by_a_passage)
    }
}

impl Reached {
    fn guess(&self, ahead: &Ahead) -> f64 {
        self.gone + ahead.least_from(self.at)
    }
}

impl Gate {
    fn is_between_kinds(&self) -> bool {
        self.times[0] != self.times[1]
    }

    fn touched_between(&self, from: DVec3, to: DVec3) -> DVec3 {
        if !self.is_between_kinds() {
            return touched_between(from, to, self.kept);
        }

        let [one, other] = self.kept;

        let along = flat(other) - flat(one);

        let gains = |share: f64| {
            let at = flat(one) + along * share;
            let away = |end: DVec3| (at - flat(end)).normalize_or_zero().dot(along);

            self.times[0] * away(from) + self.times[1] * away(to)
        };

        let (mut least, mut most) = (0.0_f64, 1.0);

        for _ in 0..TIMES_A_PLACE_ON_A_SIDE_IS_HALVED {
            let share = least.midpoint(most);

            if gains(share) > 0.0 {
                most = share;
            } else {
                least = share;
            }
        }

        one.lerp(other, least.midpoint(most))
    }
}

#[derive(Clone, Debug, Default)]
struct Pulled {
    points: Vec<DVec3>,
    costs_more: f64,
}

impl PartialEq for Open {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Open {}

impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        self.guess
            .total_cmp(&other.guess)
            .then(self.spot.cmp(&other.spot))
    }
}

fn flat(point: DVec3) -> DVec2 {
    DVec2::new(point.x, point.z)
}

fn turn(apex: DVec3, one: DVec3, other: DVec3) -> f64 {
    let (one, other) = (flat(one) - flat(apex), flat(other) - flat(apex));

    other.x * one.y - one.x * other.y
}

fn is_left_of(middle: DVec3, [one, other]: [DVec3; 2]) -> [DVec3; 2] {
    let toward = flat(one.midpoint(other)) - flat(middle);

    if toward.perp_dot(flat(one) - flat(one.midpoint(other))) > 0.0 {
        [one, other]
    } else {
        [other, one]
    }
}

fn touched_between(from: DVec3, to: DVec3, [one, other]: [DVec3; 2]) -> DVec3 {
    let along = flat(other) - flat(one);
    let [from, to] = [from, to].map(|end| flat(end) - flat(one));

    let [away, beyond] = [from, to].map(|end| end.perp_dot(along).abs());

    let apart = (away + beyond) * along.length_squared();

    let share = if apart < f64::EPSILON {
        0.5
    } else {
        (from.dot(along) * beyond + to.dot(along) * away) / apart
    };

    one.lerp(other, share.clamp(0.0, 1.0))
}

fn holds(portal: &[DVec3; 2], point: DVec3) -> bool {
    let (one, along) = (flat(portal[0]), flat(portal[1]) - flat(portal[0]));

    let share = (flat(point) - one).dot(along) / along.length_squared().max(f64::MIN_POSITIVE);

    (one + along * share.clamp(0.0, 1.0)).distance(flat(point)) < STOOD_ON_WITHIN
}

fn still_ahead(from: DVec3, to: DVec3, portals: &[Gate]) -> &[Gate] {
    let first = portals
        .iter()
        .take_while(|gate| holds(&gate.between, from))
        .count();
    let ahead = &portals[first..];
    let last = ahead
        .iter()
        .rev()
        .take_while(|gate| holds(&gate.between, to))
        .count();

    &ahead[..ahead.len() - last]
}

fn pulled_taut(from: DVec3, to: DVec3, portals: &[Gate]) -> Vec<DVec3> {
    let portals = still_ahead(from, to, portals);
    let mut gates = Vec::with_capacity(portals.len() + 2);

    gates.push([from, from]);
    gates.extend(portals.iter().map(|gate| gate.kept));
    gates.push([to, to]);

    let mut points = vec![from];
    let (mut apex, mut left, mut right) = (from, from, from);
    let (mut left_at, mut right_at) = (0, 0);
    let mut index = 1;

    while index < gates.len() {
        let [new_left, new_right] = gates[index];

        if turn(apex, right, new_right) <= 0.0 {
            if apex == right || turn(apex, left, new_right) > 0.0 {
                right = new_right;
                right_at = index;
            } else {
                points.push(left);
                apex = left;
                right = apex;
                right_at = left_at;
                index = left_at + 1;

                continue;
            }
        }

        if turn(apex, left, new_left) >= 0.0 {
            if apex == left || turn(apex, right, new_left) < 0.0 {
                left = new_left;
                left_at = index;
            } else {
                points.push(right);
                apex = right;
                left = apex;
                left_at = right_at;
                index = right_at + 1;

                continue;
            }
        }

        index += 1;
    }

    if points.last() != Some(&to) {
        points.push(to);
    }

    points.dedup_by(|one, other| one.distance_squared(*other) < 1e-12);
    points
}

fn along_the_line(from: DVec3, to: DVec3, portals: &[[DVec3; 2]]) -> Vec<DVec3> {
    let mut points = vec![from];
    let mut goes = 0.0;

    for next in portals
        .iter()
        .map(|[one, other]| one.midpoint(*other))
        .chain([to])
    {
        let turns_at = points[points.len() - 1];
        let by = next.x - turns_at.x;

        if by * goes > 0.0 {
            points.pop();
        }

        if by != 0.0 {
            goes = by;
            points.push(next);
        }
    }

    if let Some(last) = points.last_mut() {
        *last = to;
    }

    points
}

fn length_of(points: &[DVec3]) -> f64 {
    points
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum()
}

fn pulled_over_kinds(from: DVec3, to: DVec3, gates: &[Gate], begins_at: f64) -> Pulled {
    let borders: Vec<usize> = (0..gates.len())
        .filter(|gate| gates[*gate].is_between_kinds())
        .collect();

    let stretch = |nth: usize| {
        let begins = nth.checked_sub(1).map_or(0, |before| borders[before] + 1);
        let ends = borders.get(nth).copied().unwrap_or(gates.len());

        &gates[begins..ends]
    };

    let mut ends = vec![from];

    ends.extend(borders.iter().map(|gate| gates[*gate].at));
    ends.push(to);

    let mut stretches: Vec<Vec<DVec3>> = (0..=borders.len())
        .map(|nth| pulled_taut(ends[nth], ends[nth + 1], stretch(nth)))
        .collect();

    for _ in 0..TIMES_A_WAY_OVER_KINDS_IS_PULLED {
        let mut moved: f64 = 0.0;

        for (nth, gate) in borders.iter().enumerate() {
            let comes_from = stretches[nth].iter().rev().nth(1).unwrap_or(&ends[nth]);
            let goes_to = stretches[nth + 1].get(1).unwrap_or(&ends[nth + 2]);

            let at = gates[*gate].touched_between(*comes_from, *goes_to);

            moved = moved.max(at.distance(ends[nth + 1]));
            ends[nth + 1] = at;
            stretches[nth] = pulled_taut(ends[nth], at, stretch(nth));
            stretches[nth + 1] = pulled_taut(at, ends[nth + 2], stretch(nth + 1));
        }

        if moved < PULLED_ENOUGH_WITHIN {
            break;
        }
    }

    let costs_more = stretches
        .iter()
        .enumerate()
        .map(|(nth, points)| {
            let times = nth
                .checked_sub(1)
                .map_or(begins_at, |before| gates[borders[before]].times[1]);

            (times - 1.0) * length_of(points)
        })
        .sum();

    let mut points = stretches.concat();

    points.dedup_by(|one, other| one.distance_squared(*other) < 1e-12);

    Pulled { points, costs_more }
}

fn pulled(from: DVec3, to: DVec3, gates: &[Gate], begins_at: f64, seen: Seen) -> Pulled {
    if seen != Seen::FromTheSide {
        return pulled_over_kinds(from, to, gates, begins_at);
    }

    let portals: Vec<[DVec3; 2]> = gates.iter().map(|gate| gate.between).collect();

    let turns_at: Vec<DVec3> = std::iter::once(from)
        .chain(portals.iter().map(|[one, other]| one.midpoint(*other)))
        .chain([to])
        .collect();
    let times = std::iter::once(begins_at).chain(gates.iter().map(|gate| gate.times[1]));

    Pulled {
        points: along_the_line(from, to, &portals),
        costs_more: turns_at
            .windows(2)
            .zip(times)
            .map(|(ends, times)| (times - 1.0) * ends[0].distance(ends[1]))
            .sum(),
    }
}

fn pulled_between_links(
    from: DVec3,
    to: DVec3,
    through: &[Through],
    times: &[f64],
    seen: Seen,
) -> (Pulled, Vec<Crossed>) {
    let mut whole = Pulled::default();
    let mut crossed = Vec::new();
    let mut gates = Vec::new();
    let mut begins = from;
    let mut begins_at = times[0];

    let mut goes_on = |begins: DVec3, ends: DVec3, gates: &mut Vec<Gate>, begins_at: f64| {
        let more = pulled(begins, ends, gates, begins_at, seen);

        gates.clear();
        whole.points.extend(more.points);
        whole.costs_more += more.costs_more;
        whole.points.len()
    };

    for (nth, passed) in through.iter().enumerate() {
        match passed {
            Through::Side(gate) => gates.push(*gate),

            Through::Link(link) => {
                let points = goes_on(begins, link.from, &mut gates, begins_at);

                crossed.push(Crossed {
                    begins: points - 1,
                    link: *link,
                });
                begins = link.to;
                begins_at = times[nth + 1];
            }
        }
    }

    goes_on(begins, to, &mut gates, begins_at);

    (whole, crossed)
}

impl Mesh {
    pub fn way(&self, from: DVec3, to: DVec3) -> Result<Way> {
        self.way_of(&Able::default(), from, to)
    }

    pub fn way_of(&self, able: &Able, from: DVec3, to: DVec3) -> Result<Way> {
        if self.nearest(to).is_none() {
            return Err(Error::OffTheMesh { at: to.to_array() });
        }

        let way = self.way_toward(able, from, to, MOST_SEARCHED)?;

        if way.reaches {
            Ok(way)
        } else {
            Err(Error::NoWay {
                from: from.to_array(),
                to: to.to_array(),
            })
        }
    }

    pub fn way_toward(
        &self,
        able: &Able,
        from: DVec3,
        to: DVec3,
        most_searched: usize,
    ) -> Result<Way> {
        let (start, from) = self
            .nearest_allowed(able, from)
            .or_else(|| self.nearest(from))
            .ok_or(Error::OffTheMesh {
                at: from.to_array(),
            })?;
        let goal = self.nearest_allowed(able, to);
        let (end, to) = goal.map_or((None, to), |(spot, on)| (Some(spot), on));

        let least_times = able.tolls.least_of(|footing| self.has_laid(footing));
        let begins_allowed = self.is_allowed(able, start);
        let ahead = Ahead::of(
            to,
            least_times,
            self.passages().filter(|link| able.crosses(link)),
        );

        let mut reached: BTreeMap<Spot, Reached> = BTreeMap::new();
        let mut open = BinaryHeap::new();
        let mut nearest = if begins_allowed {
            (flat(from).distance(flat(to)), start)
        } else {
            (f64::INFINITY, start)
        };
        let mut searched = 0;
        let mut found = Some(start) == end;

        reached.insert(
            start,
            Reached {
                gone: 0.0,
                at: from,
                from: None,
            },
        );
        open.push(Reverse(Open {
            guess: ahead.least_from(from),
            spot: start,
        }));

        while !found
            && searched < most_searched
            && let Some(Reverse(Open { guess, spot })) = open.pop()
        {
            let Some(here) = reached.get(&spot).copied() else {
                continue;
            };

            if guess > here.guess(&ahead) + TOO_LITTLE_TO_MATTER {
                continue;
            }

            if Some(spot) == end {
                found = true;

                break;
            }

            searched += 1;

            let times = self.times(able, spot);
            let is_allowed = self.is_allowed(able, spot);

            let sides = self
                .next_to(spot)
                .into_iter()
                .filter(|(next, _)| !is_allowed || self.is_allowed(able, *next))
                .map(|(next, between)| {
                    let gate = Gate {
                        between,
                        kept: between,
                        at: here.at,
                        times: [times, self.times(able, next)],
                    };
                    let at = gate.touched_between(here.at, to);

                    (
                        next,
                        Through::Side(Gate { at, ..gate }),
                        at,
                        here.at.distance(at) * times + able.shuns(here.at, at),
                    )
                });
            let links = self
                .led_from(spot)
                .iter()
                .filter(|leads| able.crosses(&leads.link) && self.is_allowed(able, leads.to))
                .map(|Leads { to: next, link }| {
                    (
                        *next,
                        Through::Link(*link),
                        link.to,
                        here.at.distance(link.from) * times
                            + able.shuns(here.at, link.from)
                            + able.costs_of(link),
                    )
                });

            for (next, through, at, far) in sides.chain(links) {
                let is_the_end = Some(next) == end;

                let to_the_end = if is_the_end {
                    at.distance(to) * self.times(able, next) + able.shuns(at, to)
                } else {
                    0.0
                };
                let gone = here.gone + far + to_the_end;
                let at = if is_the_end { to } else { at };

                let guess = gone + ahead.least_from(at);

                if reached
                    .get(&next)
                    .is_some_and(|before| before.guess(&ahead) <= guess + TOO_LITTLE_TO_MATTER)
                {
                    continue;
                }

                reached.insert(
                    next,
                    Reached {
                        gone,
                        at,
                        from: Some((spot, through)),
                    },
                );

                let left = flat(at).distance(flat(to));

                let is_nearer = left < nearest.0 || (left == nearest.0 && next < nearest.1);

                if is_nearer && (is_allowed || self.is_allowed(able, next)) {
                    nearest = (left, next);
                }

                open.push(Reverse(Open { guess, spot: next }));
            }
        }

        let last = if found {
            end.unwrap_or(start)
        } else {
            nearest.1
        };
        let mut spots = vec![last];
        let mut through = Vec::new();

        while let Some((before, passed)) = reached
            .get(spots.last().unwrap_or(&start))
            .and_then(|reached| reached.from)
        {
            through.push(match passed {
                Through::Side(gate) => {
                    let middle = self.middle_of(before).unwrap_or(gate.between[0]);

                    let between = is_left_of(middle, gate.between);

                    Through::Side(Gate {
                        between,
                        kept: between,
                        ..gate
                    })
                }

                Through::Link(_) => passed,
            });
            spots.push(before);
        }

        spots.reverse();
        through.reverse();

        let is_minding_borders = !able.tolls.is_empty()
            && self.has_laid_kinds()
            && self.stride().seen != Seen::FromTheSide;

        if is_minding_borders {
            let walked: BTreeSet<Spot> = spots.iter().copied().collect();

            for (before, passed) in spots.iter().zip(&mut through) {
                if let Through::Side(gate) = passed {
                    gate.kept = self.drawn_in(able, &walked, *before, gate.between);
                }
            }
        }

        let ends = if found {
            to
        } else {
            let tile = self.tile(last.tile);

            tile.map_or(from, |tile| tile.nearest_within(last.polygon, flat(to)))
        };

        let times: Vec<f64> = spots.iter().map(|spot| self.times(able, *spot)).collect();

        let (Pulled { points, costs_more }, crossed) =
            pulled_between_links(from, ends, &through, &times, self.stride().seen);

        let costs_more = costs_more
            + crossed
                .iter()
                .map(|Crossed { link, .. }| able.costs_of(link) - link.costs)
                .sum::<f64>();

        Ok(Way {
            points,
            spots,
            reaches: found,
            crossed,
            costs_more,
        })
    }
}

impl Way {
    pub fn tiles(&self) -> Vec<TileAt> {
        let mut tiles: Vec<TileAt> = self.spots.iter().map(|spot| spot.tile).collect();

        tiles.sort_unstable();
        tiles.dedup();
        tiles
    }

    pub fn length(&self) -> f64 {
        length_of(&self.points)
    }

    pub fn costs(&self) -> f64 {
        let more: f64 = self
            .crossed
            .iter()
            .map(|Crossed { link, .. }| link.costs - link.from.distance(link.to))
            .sum();

        self.length() + self.costs_more + more
    }
}
