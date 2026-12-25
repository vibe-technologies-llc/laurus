use std::{
    cmp::{Ordering, Reverse},
    collections::{BTreeMap, BinaryHeap},
    f64::consts::TAU,
};

use glam::{DVec2, DVec3};

use crate::{
    link::Able,
    mesh::{Mesh, Spot},
};

const TOUCHES_A_SIDE_WITHIN: f64 = 0.05;
const NEARLY_NOTHING: f64 = 1e-9;
const MOST_POLYGONS_CROSSED_BY_A_LOOK: usize = 64;
const MOST_POLYGONS_SEARCHED_FOR_ROOM: usize = 192;
const DIRECTIONS_TRIED: u32 = 12;
const ROOMS_AWAY_TRIED: [f64; 4] = [0.5, 1.0, 1.5, 2.5];
const TIMES_ROOM_LACKING_COUNTS: f64 = 2.0;
const LEAST_THAT_IS_NEARER: f64 = 0.02;

#[derive(Clone, Debug, PartialEq)]
pub struct Passing {
    pub at: DVec3,
    pub along: Vec<DVec3>,
    pub narrow: Vec<DVec3>,
    pub radius: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stood {
    pub at: DVec3,
    pub radius: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LetsBy<'a> {
    pub radius: f64,
    pub height: f64,
    pub spare: f64,
    pub passing: &'a [Passing],
    pub stood: &'a [Stood],
}

#[derive(Clone, Copy, Debug)]
struct Open {
    gone: f64,
    spot: Spot,
}

#[derive(Clone, Copy, Debug)]
struct Entered {
    gone: f64,
    at: DVec3,
    from: Option<Spot>,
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
        self.gone
            .total_cmp(&other.gone)
            .then(self.spot.cmp(&other.spot))
    }
}

fn flat(at: DVec3) -> DVec2 {
    DVec2::new(at.x, at.z)
}

fn nearest_on([one, other]: [DVec3; 2], at: DVec3) -> DVec3 {
    let along = flat(other) - flat(one);
    let share = ((flat(at) - flat(one)).dot(along) / along.length_squared().max(NEARLY_NOTHING))
        .clamp(0.0, 1.0);

    one.lerp(other, share)
}

fn apart(one: DVec3, other: DVec3) -> f64 {
    flat(one).distance(flat(other))
}

fn leaves_by([one, other]: [DVec3; 2], from: DVec2, toward: DVec2) -> Option<f64> {
    let side = flat(other) - flat(one);
    let across = toward.perp_dot(side);

    if across.abs() < NEARLY_NOTHING {
        return None;
    }

    let to_it = flat(one) - from;
    let far = to_it.perp_dot(side) / across;
    let share = to_it.perp_dot(toward) / across;

    let is_on_it = (-NEARLY_NOTHING..=1.0 + NEARLY_NOTHING).contains(&share);

    (is_on_it && far >= -NEARLY_NOTHING).then_some(far.max(0.0))
}

impl LetsBy<'_> {
    fn is_past(&self, from: DVec3, to: DVec3) -> bool {
        self.passing.iter().all(|other| {
            let is_level = (other.at.y - from.y).abs() < self.height;
            let least = (self.radius + other.radius).min(apart(from, other.at));

            !is_level || apart(nearest_on([from, to], other.at), other.at) >= least - NEARLY_NOTHING
        })
    }
}

impl Mesh {
    fn room_toward(&self, able: &Able, at: DVec3, toward: DVec2, most: f64) -> f64 {
        self.nearest_allowed(able, at).map_or(0.0, |(spot, on)| {
            self.room_from(able, (spot, on), toward, most)
        })
    }

    pub fn room_across(&self, able: &Able, at: DVec3, along: DVec2, most_a_side: f64) -> f64 {
        let across = along.perp().normalize_or_zero();

        self.nearest_allowed(able, at).map_or(0.0, |on| {
            self.room_from(able, on, across, most_a_side)
                + self.room_from(able, on, -across, most_a_side)
        })
    }

    fn room_from(&self, able: &Able, (spot, at): (Spot, DVec3), toward: DVec2, most: f64) -> f64 {
        let from = flat(at);
        let times = self.times(able, spot);

        let mut crossed = vec![spot];
        let mut looked = 0;
        let mut farthest: f64 = 0.0;

        while let Some(here) = crossed.get(looked).copied()
            && looked < MOST_POLYGONS_CROSSED_BY_A_LOOK
        {
            looked += 1;

            let Some(leaves) = self
                .sides_of(here)
                .filter_map(|side| leaves_by(side, from, toward))
                .reduce(f64::max)
            else {
                continue;
            };

            farthest = farthest.max(leaves);

            if farthest >= most {
                return most;
            }

            let leaves_at = at + DVec3::new(toward.x, 0.0, toward.y) * leaves;

            for (next, between) in self.next_to(here) {
                let is_left_by =
                    apart(nearest_on(between, leaves_at), leaves_at) <= TOUCHES_A_SIDE_WITHIN;

                if is_left_by
                    && !crossed.contains(&next)
                    && self.is_allowed(able, next)
                    && self.times(able, next) <= times
                {
                    crossed.push(next);
                }
            }
        }

        farthest
    }

    fn lacks_room(&self, able: &Able, at: DVec3, aside: &LetsBy<'_>) -> Option<f64> {
        let is_taken = aside.stood.iter().any(|stood| {
            (stood.at.y - at.y).abs() < aside.height
                && apart(stood.at, at) < aside.radius + stood.radius
        });

        if is_taken {
            return None;
        }

        aside.passing.iter().try_fold(0.0_f64, |most, other| {
            let room = aside.radius + other.radius + aside.spare;

            let nearest = other
                .along
                .windows(2)
                .map(|side| nearest_on([side[0], side[1]], at))
                .chain(other.along.first().copied())
                .filter(|on| (on.y - at.y).abs() < aside.height)
                .min_by(|one, two| apart(*one, at).total_cmp(&apart(*two, at)));

            let Some(on) = nearest else {
                return Some(most);
            };
            let off = apart(on, at);

            if off >= room {
                return Some(most);
            }

            let is_by_the_narrow = other
                .narrow
                .iter()
                .any(|narrow| (narrow.y - at.y).abs() < aside.height && apart(*narrow, at) < room);

            if is_by_the_narrow {
                return None;
            }

            let lacks = room - off;
            let away = (flat(on) - flat(at)).normalize_or(DVec2::X);
            let sides = if off < aside.spare {
                vec![away, -away, away.perp(), -away.perp()]
            } else {
                vec![away]
            };

            let is_gone_round = sides
                .into_iter()
                .any(|side| self.room_toward(able, on, side, lacks) >= lacks - NEARLY_NOTHING);

            is_gone_round.then_some(most.max(lacks))
        })
    }

    pub fn has_room_aside(&self, able: &Able, at: DVec3, aside: &LetsBy<'_>) -> bool {
        self.lacks_room(able, at, aside).is_some()
    }

    pub fn way_aside(&self, able: &Able, from: DVec3, aside: &LetsBy<'_>) -> Option<Vec<DVec3>> {
        let (start, on) = self.nearest_allowed(able, from)?;
        let dearest = self.times(able, start);

        let mut entered: BTreeMap<Spot, Entered> = BTreeMap::new();
        let mut open = BinaryHeap::from([Reverse(Open {
            gone: 0.0,
            spot: start,
        })]);
        let mut searched = 0;
        let mut best: Option<(f64, Spot, DVec3)> = None;

        entered.insert(
            start,
            Entered {
                gone: 0.0,
                at: on,
                from: None,
            },
        );

        while let Some(Reverse(Open { gone, spot })) = open.pop() {
            let here = entered[&spot];
            let is_farther = best.is_some_and(|(costs, ..)| gone >= costs);

            if is_farther || searched >= MOST_POLYGONS_SEARCHED_FOR_ROOM {
                break;
            }

            if gone > here.gone {
                continue;
            }

            searched += 1;

            for at in self.places_in(spot, here.at, aside) {
                let far = gone + apart(here.at, at);
                let is_nearer = |costs: f64| {
                    best.is_none_or(|(least, ..)| costs < least - LEAST_THAT_IS_NEARER)
                };

                if !is_nearer(far) || !aside.is_past(here.at, at) {
                    continue;
                }

                if let Some(lacks) = self.lacks_room(able, at, aside) {
                    let costs = far + lacks * TIMES_ROOM_LACKING_COUNTS;

                    if is_nearer(costs) {
                        best = Some((costs, spot, at));
                    }
                }
            }

            for (next, between) in self.next_to(spot) {
                let at = nearest_on(between, here.at);
                let gone = gone + apart(here.at, at);

                let is_nearer = entered.get(&next).is_none_or(|before| gone < before.gone);

                if is_nearer
                    && self.is_allowed(able, next)
                    && self.times(able, next) <= dearest
                    && aside.is_past(here.at, at)
                {
                    entered.insert(
                        next,
                        Entered {
                            gone,
                            at,
                            from: Some(spot),
                        },
                    );
                    open.push(Reverse(Open { gone, spot: next }));
                }
            }
        }

        let (_, mut spot, at) = best?;
        let mut way = vec![at];

        loop {
            let here = entered[&spot];

            way.push(here.at);

            let Some(before) = here.from else {
                break;
            };

            spot = before;
        }

        way.reverse();
        way.dedup_by(|one, other| one.distance_squared(*other) < NEARLY_NOTHING);

        Some(way)
    }

    fn places_in(
        &self,
        spot: Spot,
        from: DVec3,
        aside: &LetsBy<'_>,
    ) -> impl Iterator<Item = DVec3> + '_ {
        let widest = aside
            .passing
            .iter()
            .map(|other| other.radius)
            .fold(0.0, f64::max);
        let room = aside.radius + widest + aside.spare;

        let around = ROOMS_AWAY_TRIED.into_iter().flat_map(move |rooms| {
            (0..DIRECTIONS_TRIED).map(move |part| {
                let toward = DVec2::from_angle(f64::from(part) / f64::from(DIRECTIONS_TRIED) * TAU);

                flat(from) + toward * room * rooms
            })
        });

        std::iter::once(from).chain(
            around
                .filter_map(move |at| Some(self.tile(spot.tile)?.nearest_within(spot.polygon, at))),
        )
    }
}
