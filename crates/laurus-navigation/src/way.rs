use std::{
    cmp::{Ordering, Reverse},
    collections::{BTreeMap, BinaryHeap},
};

use glam::{DVec2, DVec3};

use crate::{
    error::{Error, Result},
    mesh::{Mesh, Spot},
    tile::TileAt,
};

pub const MOST_SEARCHED: usize = 4096;

#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    pub points: Vec<DVec3>,
    pub spots: Vec<Spot>,
    pub reaches: bool,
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
    from: Option<(Spot, [DVec3; 2])>,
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

fn crossed_toward(from: DVec3, to: DVec3, [one, other]: [DVec3; 2]) -> DVec3 {
    let (along, toward) = (flat(other) - flat(one), flat(to) - flat(from));

    let across = toward.perp_dot(along);

    let share = if across.abs() < f64::EPSILON {
        0.5
    } else {
        toward.perp_dot(flat(one) - flat(from)) / -across
    };

    one.lerp(other, share.clamp(0.0, 1.0))
}

fn pulled_taut(from: DVec3, to: DVec3, portals: &[[DVec3; 2]]) -> Vec<DVec3> {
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

impl Mesh {
    pub fn way(&self, from: DVec3, to: DVec3) -> Result<Way> {
        if self.nearest(to).is_none() {
            return Err(Error::OffTheMesh { at: to.to_array() });
        }

        let way = self.way_toward(from, to, MOST_SEARCHED)?;

        if way.reaches {
            Ok(way)
        } else {
            Err(Error::NoWay {
                from: from.to_array(),
                to: to.to_array(),
            })
        }
    }

    pub fn way_toward(&self, from: DVec3, to: DVec3, most_searched: usize) -> Result<Way> {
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

            if guess > here.gone + here.at.distance(to) + 1e-9 {
                continue;
            }

            searched += 1;

            for (next, portal) in self.next_to(spot) {
                let at = crossed_toward(here.at, to, portal);
                let is_the_end = Some(next) == end;

                let gone = here.gone
                    + here.at.distance(at)
                    + if is_the_end { at.distance(to) } else { 0.0 };

                if reached.get(&next).is_some_and(|before| before.gone <= gone) {
                    continue;
                }

                reached.insert(
                    next,
                    Reached {
                        gone,
                        at,
                        from: Some((spot, portal)),
                    },
                );

                let left = flat(at).distance(flat(to));

                if left < nearest.0 || (left == nearest.0 && next < nearest.1) {
                    nearest = (left, next);
                }

                if is_the_end {
                    found = true;

                    break;
                }

                open.push(Reverse(Open {
                    guess: gone + at.distance(to),
                    spot: next,
                }));
            }
        }

        let last = if found {
            end.unwrap_or(start)
        } else {
            nearest.1
        };
        let mut spots = vec![last];
        let mut portals = Vec::new();

        while let Some((before, portal)) = reached
            .get(spots.last().unwrap_or(&start))
            .and_then(|reached| reached.from)
        {
            let middle = self.middle_of(before).unwrap_or(portal[0]);

            portals.push(is_left_of(middle, portal));
            spots.push(before);
        }

        spots.reverse();
        portals.reverse();

        let ends = if found {
            to
        } else {
            let tile = self.tile(last.tile);

            tile.map_or(from, |tile| tile.nearest_within(last.polygon, flat(to)))
        };

        Ok(Way {
            points: pulled_taut(from, ends, &portals),
            spots,
            reaches: found,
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
}
