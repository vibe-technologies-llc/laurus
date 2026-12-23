use std::{
    cmp::{Ordering, Reverse},
    collections::{BTreeMap, BinaryHeap},
};

use glam::{DVec2, DVec3};

use crate::{
    error::{Error, Result},
    link::{Able, Link},
    mesh::{Leads, Mesh, Spot},
    seen::Seen,
    tile::TileAt,
};

pub const MOST_SEARCHED: usize = 4096;

const TOO_LITTLE_TO_MATTER: f64 = 1e-9;
const STOOD_ON_WITHIN: f64 = 1e-6;

#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    pub points: Vec<DVec3>,
    pub spots: Vec<Spot>,
    pub reaches: bool,
    pub crossed: Vec<Crossed>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossed {
    pub begins: usize,
    pub link: Link,
}

#[derive(Clone, Copy, Debug)]
enum Through {
    Side([DVec3; 2]),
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

impl Reached {
    fn guess(&self, to: DVec3) -> f64 {
        self.gone + self.at.distance(to)
    }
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

fn still_ahead(from: DVec3, to: DVec3, portals: &[[DVec3; 2]]) -> &[[DVec3; 2]] {
    let first = portals.iter().take_while(|gate| holds(gate, from)).count();
    let ahead = &portals[first..];
    let last = ahead
        .iter()
        .rev()
        .take_while(|gate| holds(gate, to))
        .count();

    &ahead[..ahead.len() - last]
}

fn pulled_taut(from: DVec3, to: DVec3, portals: &[[DVec3; 2]]) -> Vec<DVec3> {
    let portals = still_ahead(from, to, portals);
    let mut gates = Vec::with_capacity(portals.len() + 2);

    gates.push([from, from]);
    gates.extend_from_slice(portals);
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

fn pulled_taut_between_links(
    from: DVec3,
    to: DVec3,
    through: &[Through],
    seen: Seen,
) -> (Vec<DVec3>, Vec<Crossed>) {
    let pulled = if seen == Seen::FromTheSide {
        along_the_line
    } else {
        pulled_taut
    };

    let mut points = Vec::new();
    let mut crossed = Vec::new();
    let mut portals = Vec::new();
    let mut begins = from;

    for passed in through {
        match passed {
            Through::Side(portal) => portals.push(*portal),

            Through::Link(link) => {
                points.extend(pulled(begins, link.from, &portals));
                portals.clear();
                crossed.push(Crossed {
                    begins: points.len() - 1,
                    link: *link,
                });
                begins = link.to;
            }
        }
    }

    points.extend(pulled(begins, to, &portals));

    (points, crossed)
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
        let (start, from) = self.nearest(from).ok_or(Error::OffTheMesh {
            at: from.to_array(),
        })?;
        let goal = self.nearest(to);
        let (end, to) = goal.map_or((None, to), |(spot, on)| (Some(spot), on));

        let mut reached: BTreeMap<Spot, Reached> = BTreeMap::new();
        let mut open = BinaryHeap::new();
        let mut nearest = (flat(from).distance(flat(to)), start);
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
            guess: from.distance(to),
            spot: start,
        }));

        while !found
            && searched < most_searched
            && let Some(Reverse(Open { guess, spot })) = open.pop()
        {
            let Some(here) = reached.get(&spot).copied() else {
                continue;
            };

            if guess > here.guess(to) + TOO_LITTLE_TO_MATTER {
                continue;
            }

            if Some(spot) == end {
                found = true;

                break;
            }

            searched += 1;

            let sides = self.next_to(spot).into_iter().map(|(next, portal)| {
                let at = touched_between(here.at, to, portal);

                (next, Through::Side(portal), at, here.at.distance(at))
            });
            let links = self
                .led_from(spot)
                .iter()
                .filter(|leads| able.crosses(&leads.link))
                .map(|Leads { to: next, link }| {
                    (
                        *next,
                        Through::Link(*link),
                        link.to,
                        here.at.distance(link.from) + link.costs,
                    )
                });

            for (next, through, at, far) in sides.chain(links) {
                let is_the_end = Some(next) == end;

                let gone = here.gone + far + if is_the_end { at.distance(to) } else { 0.0 };
                let at = if is_the_end { to } else { at };

                let guess = gone + at.distance(to);

                if reached
                    .get(&next)
                    .is_some_and(|before| before.guess(to) <= guess + TOO_LITTLE_TO_MATTER)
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

                if left < nearest.0 || (left == nearest.0 && next < nearest.1) {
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
                Through::Side(portal) => {
                    let middle = self.middle_of(before).unwrap_or(portal[0]);

                    Through::Side(is_left_of(middle, portal))
                }

                Through::Link(_) => passed,
            });
            spots.push(before);
        }

        spots.reverse();
        through.reverse();

        let ends = if found {
            to
        } else {
            let tile = self.tile(last.tile);

            tile.map_or(from, |tile| tile.nearest_within(last.polygon, flat(to)))
        };

        let (points, crossed) = pulled_taut_between_links(from, ends, &through, self.stride().seen);

        Ok(Way {
            points,
            spots,
            reaches: found,
            crossed,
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
        self.points
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum()
    }

    pub fn costs(&self) -> f64 {
        let more: f64 = self
            .crossed
            .iter()
            .map(|Crossed { link, .. }| link.costs - link.from.distance(link.to))
            .sum();

        self.length() + more
    }
}
