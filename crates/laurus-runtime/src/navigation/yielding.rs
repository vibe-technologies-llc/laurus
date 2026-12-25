use std::{cmp::Ordering, ops::Range};

use bevy_ecs::entity::Entity;
use glam::{DVec2, DVec3};
use laurus_navigation::{Able, LetsBy, Mesh, Passing, Stood, Way};
use laurus_scene::Id;

const METRES_BETWEEN_LOOKS: f64 = 0.5;
const LOOKS_AHEAD_OF_A_MOUTH: usize = 6;
const MOST_LOOKS_ALONG_ONE_STRAIT: usize = 64;
const LOOKS_BEYOND_A_STRAIT: usize = 8;
const METRES_TO_SPARE: f64 = 0.1;
const LEAST_THAT_COMES_AGAINST: f64 = -0.3;
const METRES_THAT_ARE_AS_FAR_BACK: f64 = 0.5;
const STEPS_BETWEEN_LOOKING_WHETHER_IT_IS_FREE: u64 = 6;
const STEPS_BEFORE_NOBODY_ELSE_GOES_FIRST: u64 = 8 * 60;
const STEPS_WAITED_WHILE_NOBODY_MOVES: u64 = 6 * 60;
const STEPS_WAITED_AT_MOST: u64 = 60 * 60;
const STEPS_A_PLACE_IS_KEPT_OFF: u64 = 20 * 60;
const STEPS_ONE_GOES_ON_REGARDLESS: u64 = 8 * 60;
const LEAST_PACE_THAT_MOVES: f64 = 0.15;
const METRES_THAT_COUNT_AS_GETTING_ON: f64 = 0.3;
const BARRED_WITHIN: f64 = 1.5;
const CORNER_REACHED_WITHIN: f64 = 0.3;
const STANDS_WITHIN: f64 = 0.05;
const SLOWS_WITHIN_SECONDS: f64 = 0.4;

#[derive(Clone, Copy, Debug)]
struct Look {
    at: DVec3,
    toward: DVec2,
    breadth: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct LaidFor {
    planned_at: u64,
    links_left: usize,
    most_a_side: f64,
}

#[derive(Clone, Debug)]
struct Lane {
    laid_for: LaidFor,
    looks: Vec<Look>,
    felt: usize,
    here: usize,
    is_wide_until: usize,
    ends_at_a_link: bool,
}

#[derive(Clone, Debug)]
struct Yields {
    way: Vec<DVec3>,
    next: usize,
    back: Vec<Look>,
    denied: Vec<Look>,
    since: u64,
    nobody_moved_for: u64,
}

#[derive(Clone, Debug, Default)]
enum Turn {
    #[default]
    Free,
    Holds {
        until: Option<usize>,
    },
    Yields(Box<Yields>),
    Returns {
        over: Vec<Look>,
    },
}

#[derive(Clone, Copy, Debug)]
struct Rested {
    from: DVec3,
    since: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Turns {
    turn: Turn,
    lane: Option<Lane>,
    waits_since: Option<u64>,
    keeps_off: Vec<(DVec3, u64)>,
    goes_on_until: u64,
    rested: Option<Rested>,
    pub seeks_a_way: bool,
}

pub struct Comes<'a> {
    pub entity: Entity,
    pub id: Option<&'a Id>,
    pub feet: DVec3,
    pub goes: f64,
    pub radius: f64,
    pub height: f64,
    pub able: &'a Able,
    pub mesh: &'a Mesh,
    pub way: Option<&'a Way>,
    pub next: usize,
    pub planned_at: u64,
    pub waits_for_a_link: bool,
}

#[derive(Clone, Debug)]
struct Claim {
    range: Range<usize>,
    is_inside: bool,
    ends_inside: bool,
}

struct Straits<'a, 'b> {
    all: &'b [Option<Comes<'a>>],
    turns: &'b mut [&'a mut Turns],
    claims: Vec<Option<Claim>>,
    holds: Vec<usize>,
    stood: &'b [Stood],
    step: u64,
}

fn flat(at: DVec3) -> DVec2 {
    DVec2::new(at.x, at.z)
}

fn apart(one: DVec3, other: DVec3) -> f64 {
    flat(one).distance(flat(other))
}

fn length_of(way: &[DVec3]) -> f64 {
    way.windows(2).map(|side| side[0].distance(side[1])).sum()
}

fn needed(one: &Comes<'_>, other: &Comes<'_>) -> f64 {
    (one.radius + other.radius).max(2.0 * other.radius) + METRES_TO_SPARE
}

fn looked_along(points: &[DVec3]) -> Vec<Look> {
    let mut looks = Vec::new();
    let mut left = 0.0;

    for side in points.windows(2) {
        let length = side[0].distance(side[1]);
        let toward = (flat(side[1]) - flat(side[0])).normalize_or_zero();

        if toward == DVec2::ZERO {
            continue;
        }

        while left <= length {
            looks.push(Look {
                at: side[0].lerp(side[1], left / length),
                toward,
                breadth: f64::INFINITY,
            });
            left += METRES_BETWEEN_LOOKS;
        }

        left -= length;
    }

    looks
}

impl Lane {
    fn laid(laid_for: LaidFor, way: &Way, next: usize) -> Self {
        let ends = way
            .crossed
            .first()
            .map_or(way.points.len(), |crossed| crossed.begins + 1);
        let points = way
            .points
            .get(next.saturating_sub(1)..ends)
            .unwrap_or_default();

        Self {
            laid_for,
            looks: looked_along(points),
            felt: 0,
            here: 0,
            is_wide_until: 0,
            ends_at_a_link: !way.crossed.is_empty(),
        }
    }

    fn goes_on_to(&mut self, feet: DVec3) {
        let off = |look: &Look| apart(look.at, feet);

        while let Some([here, next]) = self
            .looks
            .get(self.here..self.here + 2)
            .and_then(|pair| pair.first_chunk::<2>())
            && off(next) <= off(here)
        {
            self.here += 1;
        }
    }

    fn is_narrow(&mut self, look: usize, comes: &Comes<'_>, need: f64) -> Option<bool> {
        while self.felt <= look {
            let one = self.looks.get_mut(self.felt)?;

            one.breadth =
                comes
                    .mesh
                    .room_across(comes.able, one.at, one.toward, self.laid_for.most_a_side);
            self.felt += 1;
        }

        Some(self.looks.get(look)?.breadth < need)
    }

    fn strait_ahead(&mut self, comes: &Comes<'_>, need: f64) -> Option<Claim> {
        let bridged = (need / METRES_BETWEEN_LOOKS).ceil() as usize;
        let farthest = self.here + LOOKS_AHEAD_OF_A_MOUTH;

        let mut look = self.here.saturating_sub(bridged).max(self.is_wide_until);

        loop {
            while look <= farthest && !self.is_narrow(look, comes, need)? {
                look += 1;
            }

            if look > farthest {
                self.is_wide_until = look;

                return None;
            }

            let begins = look;
            let mut ends = look;
            let mut ends_inside = false;

            while ends < begins + MOST_LOOKS_ALONG_ONE_STRAIT {
                let next = (ends + 1..=ends + 1 + bridged)
                    .map_while(|look| Some((look, self.is_narrow(look, comes, need)?)))
                    .find(|(_, is_narrow)| *is_narrow);

                let Some((next, _)) = next else {
                    ends_inside = ends + 1 >= self.looks.len() && !self.ends_at_a_link;

                    break;
                };

                ends = next;
            }

            if ends >= self.here {
                return Some(Claim {
                    range: begins.max(self.here.saturating_sub(1))..ends + 1,
                    is_inside: begins <= self.here,
                    ends_inside,
                });
            }

            look = ends + 1;
        }
    }
}

impl Turns {
    pub const fn is_yielding(&self) -> bool {
        matches!(self.turn, Turn::Yields(_))
    }

    pub const fn is_by_a_strait(&self) -> bool {
        !matches!(self.turn, Turn::Free)
    }

    pub fn goes_back_over(&self) -> Option<&[DVec3]> {
        match &self.turn {
            Turn::Yields(yields) => yields.way.get(yields.next..),
            _ => None,
        }
    }

    pub fn keeps_off(&self) -> impl Iterator<Item = DVec3> + '_ {
        self.keeps_off.iter().map(|(at, _)| *at)
    }

    pub fn goes_back(&mut self, feet: DVec3, speed: f64) -> Option<DVec2> {
        let Turn::Yields(yields) = &mut self.turn else {
            return None;
        };

        let last = yields.way.len() - 1;

        while yields.next < last && apart(yields.way[yields.next], feet) < CORNER_REACHED_WITHIN {
            yields.next += 1;
        }

        let left = flat(yields.way[yields.next]) - flat(feet);

        if yields.next < last {
            return Some(left.normalize_or_zero() * speed);
        }

        Some(if left.length() <= STANDS_WITHIN {
            DVec2::ZERO
        } else {
            (left / SLOWS_WITHIN_SECONDS).clamp_length_max(speed)
        })
    }

    fn goes_free(&mut self) {
        self.turn = Turn::Free;
        self.waits_since = None;
        self.rested = None;
    }

    fn looks_for_another_way(&mut self, past: Option<DVec3>, step: u64) {
        self.goes_free();
        self.lane = None;
        self.seeks_a_way = true;

        if self.keeps_off.is_empty()
            && let Some(at) = past
        {
            self.keeps_off.push((at, step + STEPS_A_PLACE_IS_KEPT_OFF));
        } else {
            self.goes_on_until = step + STEPS_ONE_GOES_ON_REGARDLESS;
        }
    }

    fn has_stood_too_long(&mut self, feet: DVec3, step: u64) -> bool {
        let rested = self.rested.get_or_insert(Rested {
            from: feet,
            since: step,
        });

        if apart(rested.from, feet) > METRES_THAT_COUNT_AS_GETTING_ON {
            *rested = Rested {
                from: feet,
                since: step,
            };
        }

        step >= rested.since + STEPS_WAITED_WHILE_NOBODY_MOVES
    }
}

impl<'a, 'b> Straits<'a, 'b> {
    fn comes(&self, one: usize) -> Option<&'b Comes<'a>> {
        self.all[one].as_ref()
    }

    fn wants(&self, one: usize) -> Vec<&'_ Look> {
        self.wants_in_parts(one).into_iter().flatten().collect()
    }

    fn wants_in_parts(&self, one: usize) -> [&[Look]; 2] {
        match &self.turns[one].turn {
            Turn::Yields(yields) => [&yields.back, &yields.denied],
            Turn::Returns { over } if self.claims[one].is_none() => [over, &[]],
            _ => [self.claimed(one), &[]],
        }
    }

    fn claimed(&self, one: usize) -> &[Look] {
        self.claims[one]
            .as_ref()
            .zip(self.turns[one].lane.as_ref())
            .and_then(|(claim, lane)| lane.looks.get(claim.range.clone()))
            .unwrap_or_default()
    }

    fn is_inside(&self, one: usize) -> bool {
        self.claims[one]
            .as_ref()
            .is_some_and(|claim| claim.is_inside)
    }

    fn is_against(&self, one: usize, other: usize) -> bool {
        let (Some(us), Some(them)) = (self.comes(one), self.comes(other)) else {
            return false;
        };
        let (ours, theirs) = (self.wants(one), self.wants(other));

        let (our_need, their_need) = (needed(us, them), needed(them, us));
        let near = us.radius + them.radius + METRES_TO_SPARE;
        let height = us.height.max(them.height);

        let bounds = |looks: &[&Look]| {
            looks.iter().fold(
                (DVec3::INFINITY, DVec3::NEG_INFINITY),
                |(least, most), look| (least.min(look.at), most.max(look.at)),
            )
        };
        let ((our_least, our_most), (their_least, their_most)) = (bounds(&ours), bounds(&theirs));
        let reach = DVec3::new(near, height, near);

        if !(our_least - reach).cmple(their_most).all()
            || !(our_most + reach).cmpge(their_least).all()
        {
            return false;
        }

        ours.iter().any(|a| {
            theirs.iter().any(|b| {
                a.toward.dot(b.toward) < LEAST_THAT_COMES_AGAINST
                    && flat(a.at).distance_squared(flat(b.at)) < near * near
                    && (a.at.y - b.at.y).abs() < height
                    && (a.breadth < our_need || b.breadth < their_need)
            })
        })
    }

    fn held_against(&self, one: usize) -> Vec<usize> {
        self.holds
            .iter()
            .copied()
            .filter(|other| *other != one && self.is_against(one, *other))
            .collect()
    }

    fn passing(&self, others: &[usize]) -> Vec<Passing> {
        others
            .iter()
            .filter_map(|other| {
                let comes = self.comes(*other)?;
                let lane = self.turns[*other].lane.as_ref();

                let ahead = self.claims[*other].as_ref().zip(lane).map(|(claim, lane)| {
                    let ends = (claim.range.end + LOOKS_BEYOND_A_STRAIT).min(lane.looks.len());

                    &lane.looks[lane.here.min(claim.range.start)..ends]
                });
                let narrow: Vec<DVec3> = self.wants(*other).iter().map(|look| look.at).collect();

                Some(Passing {
                    at: comes.feet,
                    along: std::iter::once(comes.feet)
                        .chain(match ahead {
                            Some(looks) => looks.iter().map(|look| look.at).collect(),
                            None => narrow.clone(),
                        })
                        .collect(),
                    narrow,
                    radius: comes.radius,
                })
            })
            .collect()
    }

    fn stood_but(&self, those: &[usize]) -> Vec<Stood> {
        let waits = self.turns.iter().enumerate().filter_map(|(one, turns)| {
            let Turn::Yields(yields) = &turns.turn else {
                return None;
            };

            Some(Stood {
                at: *yields.way.last()?,
                radius: self.comes(one).filter(|_| !those.contains(&one))?.radius,
            })
        });

        self.stood.iter().copied().chain(waits).collect()
    }

    fn ways_back(&self, those: &[usize], others: &[usize]) -> Option<Vec<(usize, Vec<DVec3>)>> {
        let passing = self.passing(others);
        let mut stood = self.stood_but(those);

        let mut by_farthest: Vec<(f64, usize)> = those
            .iter()
            .filter_map(|one| {
                let feet = self.comes(*one)?.feet;
                let nearest = passing
                    .iter()
                    .map(|other| apart(other.at, feet))
                    .fold(f64::INFINITY, f64::min);

                Some((nearest, *one))
            })
            .collect();

        by_farthest.sort_by(|(far, one), (farther, other)| {
            farther
                .total_cmp(far)
                .then_with(|| self.by_name(*one, *other))
        });

        by_farthest
            .into_iter()
            .map(|(_, one)| {
                let comes = self.comes(one)?;
                let aside = LetsBy {
                    radius: comes.radius,
                    height: comes.height,
                    spare: METRES_TO_SPARE,
                    passing: &passing,
                    stood: &stood,
                };

                let way = comes.mesh.way_aside(comes.able, comes.feet, &aside)?;

                stood.push(Stood {
                    at: *way.last()?,
                    radius: comes.radius,
                });

                Some((one, way))
            })
            .collect()
    }

    fn by_name(&self, one: usize, other: usize) -> Ordering {
        let name = |one: usize| self.comes(one).map(|comes| (comes.id, comes.entity));

        name(one).cmp(&name(other))
    }

    fn yields(&mut self, one: usize, way: Option<Vec<DVec3>>) {
        let Some(feet) = self.comes(one).map(|comes| comes.feet) else {
            return;
        };

        let way = way.unwrap_or_else(|| vec![feet]);
        let from_there: Vec<DVec3> = way.iter().rev().copied().collect();
        let (denied, nobody_moved_for) = match &self.turns[one].turn {
            Turn::Yields(yields) => (yields.denied.clone(), yields.nobody_moved_for),
            _ => (self.claimed(one).to_vec(), 0),
        };
        let since = self.turns[one].waits_since.unwrap_or(self.step);

        self.turns[one].waits_since = Some(since);
        self.turns[one].rested = None;
        self.turns[one].turn = Turn::Yields(Box::new(Yields {
            way,
            next: 0,
            back: looked_along(&from_there),
            denied,
            since,
            nobody_moved_for,
        }));
        self.claims[one] = None;
        self.holds.retain(|other| *other != one);
    }

    fn yields_to(&mut self, one: usize, others: &[usize]) {
        let way = self
            .ways_back(&[one], others)
            .and_then(|mut ways| ways.pop())
            .map(|(_, way)| way);

        self.yields(one, way);
    }

    fn holds(&mut self, one: usize) {
        let until = self.claims[one].as_ref().map(|claim| claim.range.end);

        self.turns[one].turn = Turn::Holds { until };
        self.turns[one].waits_since = None;

        if !self.holds.contains(&one) {
            self.holds.push(one);
        }
    }

    fn waits_longer(&self, one: usize) -> Option<usize> {
        let since = self.turns[one].waits_since.unwrap_or(self.step);

        (0..self.turns.len()).find(|other| {
            let Turn::Yields(yields) = &self.turns[*other].turn else {
                return false;
            };

            *other != one
                && self.step >= yields.since + STEPS_BEFORE_NOBODY_ELSE_GOES_FIRST
                && (yields.since < since
                    || yields.since == since && self.by_name(*other, one).is_lt())
                && self.is_against(one, *other)
        })
    }

    fn both_lots(&self, one: usize, against: &[usize]) -> [Vec<usize>; 2] {
        let mut ours = vec![one];
        let mut theirs = against.to_vec();

        loop {
            let more = |side: &[usize], facing: &[usize]| -> Vec<usize> {
                (0..self.claims.len())
                    .filter(|other| {
                        self.is_inside(*other)
                            && !side.contains(other)
                            && !facing.contains(other)
                            && facing.iter().any(|faced| self.is_against(*other, *faced))
                    })
                    .collect()
            };

            let with_us = more(&ours, &theirs);

            ours.extend(&with_us);

            let with_them = more(&theirs, &ours);

            theirs.extend(&with_them);

            if with_us.is_empty() && with_them.is_empty() {
                return [ours, theirs];
            }
        }
    }

    fn one_lot_goes_back(&mut self, one: usize, against: &[usize]) -> bool {
        let [ours, theirs] = self.both_lots(one, against);

        let [we_go, they_go] = [(&ours, &theirs), (&theirs, &ours)]
            .map(|(those, others)| self.ways_back(those, others));

        let farthest = |ways: &Option<Vec<(usize, Vec<DVec3>)>>| {
            ways.as_ref().map_or(f64::INFINITY, |ways| {
                ways.iter()
                    .map(|(_, way)| length_of(way))
                    .fold(0.0, f64::max)
            })
        };
        let (we_go_back, they_go_back) = (farthest(&we_go), farthest(&they_go));

        let is_as_far = we_go_back == they_go_back
            || (we_go_back - they_go_back).abs() < METRES_THAT_ARE_AS_FAR_BACK;
        let yielded_and_first = |side: &[usize]| {
            let has_yielded = side
                .iter()
                .any(|one| self.turns[*one].waits_since.is_some());
            let named = side
                .iter()
                .copied()
                .min_by(|one, other| self.by_name(*one, *other));

            (has_yielded, named)
        };
        let ((we_have_yielded, our_first), (they_have_yielded, their_first)) =
            (yielded_and_first(&ours), yielded_and_first(&theirs));

        let we_go_first = if !is_as_far {
            we_go_back > they_go_back
        } else if we_have_yielded != they_have_yielded {
            they_have_yielded
        } else {
            our_first
                .zip(their_first)
                .is_some_and(|(ours, theirs)| self.by_name(theirs, ours).is_lt())
        };

        let (those, mut ways) = if we_go_first {
            (theirs, they_go)
        } else {
            (ours, we_go)
        };

        for one in those {
            let way = ways.as_mut().and_then(|ways| {
                let at = ways.iter().position(|(whose, _)| *whose == one)?;

                Some(ways.swap_remove(at).1)
            });

            self.yields(one, way);
        }

        we_go_first
    }

    fn asks(&mut self, one: usize) {
        let mut against = self.held_against(one);

        if against.is_empty() {
            match self.waits_longer(one).filter(|_| !self.is_inside(one)) {
                Some(other) => self.yields_to(one, &[other]),
                None => self.holds(one),
            }

            return;
        }

        if !self.is_inside(one) {
            self.yields_to(one, &against);

            return;
        }

        let is_met_inside = against.iter().any(|other| self.is_inside(*other));

        if is_met_inside {
            against.retain(|other| self.is_inside(*other));

            if !self.one_lot_goes_back(one, &against) {
                return;
            }
        }

        self.holds(one);

        for other in self.held_against(one) {
            self.yields_to(other, &[one]);
        }
    }

    fn goes_on_waiting(&mut self, one: usize) {
        let Turn::Yields(yields) = &self.turns[one].turn else {
            return;
        };
        let since = yields.since;

        if !(self.step - since).is_multiple_of(STEPS_BETWEEN_LOOKING_WHETHER_IT_IS_FREE)
            || self.step == since
        {
            return;
        }

        let mut against = self.held_against(one);

        if against.is_empty() {
            against.extend(self.waits_longer(one));
        }

        if against.is_empty() {
            let over = self.wants(one).into_iter().copied().collect();

            self.turns[one].turn = Turn::Returns { over };
            self.turns[one].lane = None;
            self.turns[one].seeks_a_way = true;
            self.holds.push(one);

            return;
        }

        let is_anyone_moving = against.iter().any(|other| {
            self.comes(*other)
                .is_some_and(|other| other.goes > LEAST_PACE_THAT_MOVES)
        });
        let passing = self.passing(&against);
        let stood = self.stood_but(&[one]);

        let Some(comes) = self.comes(one) else {
            return;
        };
        let Turn::Yields(yields) = &mut self.turns[one].turn else {
            return;
        };

        if is_anyone_moving {
            yields.nobody_moved_for = 0;
        } else {
            yields.nobody_moved_for += STEPS_BETWEEN_LOOKING_WHETHER_IT_IS_FREE;
        }

        let is_too_long = yields.nobody_moved_for >= STEPS_WAITED_WHILE_NOBODY_MOVES
            || self.step >= since + STEPS_WAITED_AT_MOST;

        if is_too_long {
            let nearest = passing
                .iter()
                .map(|other| other.at)
                .min_by(|one, two| apart(*one, comes.feet).total_cmp(&apart(*two, comes.feet)));

            self.turns[one].looks_for_another_way(nearest, self.step);

            return;
        }

        let aside = LetsBy {
            radius: comes.radius,
            height: comes.height,
            spare: METRES_TO_SPARE,
            passing: &passing,
            stood: &stood,
        };
        let has_room = yields
            .way
            .last()
            .is_some_and(|at| comes.mesh.has_room_aside(comes.able, *at, &aside));

        if !has_room && let Some(way) = comes.mesh.way_aside(comes.able, comes.feet, &aside) {
            self.yields(one, Some(way));
        }
    }

    fn is_barred(&mut self, one: usize) {
        let Some(comes) = self.comes(one).filter(|comes| !comes.waits_for_a_link) else {
            self.turns[one].rested = None;

            return;
        };

        if !self.turns[one].has_stood_too_long(comes.feet, self.step) {
            return;
        }

        self.turns[one].rested = None;

        let Some(lane) = &self.turns[one].lane else {
            return;
        };
        let toward = lane.looks.get(lane.here).map(|look| look.toward);

        let others = self
            .all
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != one)
            .filter_map(|(_, other)| Some(other.as_ref()?.feet));
        let bars = self
            .stood
            .iter()
            .map(|stood| stood.at)
            .chain(others)
            .filter(|at| {
                let to_it = flat(*at) - flat(comes.feet);

                to_it.length() < BARRED_WITHIN
                    && toward.is_some_and(|toward| to_it.dot(toward) > 0.0)
            })
            .min_by(|one, two| apart(*one, comes.feet).total_cmp(&apart(*two, comes.feet)));

        if let Some(at) = bars
            && self.turns[one].keeps_off.is_empty()
        {
            self.turns[one].looks_for_another_way(Some(at), self.step);
        }
    }
}

pub fn everyone_takes_turns<'a>(
    all: &[Option<Comes<'a>>],
    turns: &mut [&'a mut Turns],
    stood: impl Fn() -> Vec<Stood>,
    step: u64,
) {
    let widest = all
        .iter()
        .flatten()
        .map(|comes| comes.radius)
        .fold(0.0, f64::max);

    let mut claims: Vec<Option<Claim>> = vec![None; all.len()];
    let mut holds = Vec::new();
    let mut asks = Vec::new();
    let mut waits = Vec::new();

    for (one, (comes, turns)) in all.iter().zip(turns.iter_mut()).enumerate() {
        turns.keeps_off.retain(|(_, until)| step < *until);

        let Some(comes) = comes else {
            turns.goes_free();

            continue;
        };

        if turns.is_yielding() {
            waits.push(one);

            continue;
        }

        let Some(way) = comes.way.filter(|_| step >= turns.goes_on_until) else {
            if matches!(turns.turn, Turn::Returns { .. }) {
                holds.push(one);
            }

            continue;
        };

        let need = (comes.radius + widest).max(2.0 * widest) + METRES_TO_SPARE;
        let laid_for = LaidFor {
            planned_at: comes.planned_at,
            links_left: way.crossed.len(),
            most_a_side: need,
        };

        if turns
            .lane
            .as_ref()
            .is_none_or(|lane| lane.laid_for != laid_for)
        {
            turns.lane = Some(Lane::laid(laid_for, way, comes.next));

            if let Turn::Holds { until } = &mut turns.turn {
                *until = None;
            }
        }

        let claim = turns.lane.as_mut().and_then(|lane| {
            lane.goes_on_to(comes.feet);
            lane.strait_ahead(comes, need)
        });

        let Some(claim) = claim else {
            turns.goes_free();

            continue;
        };

        let is_settled = matches!(
            turns.turn,
            Turn::Holds { until: Some(until) } if claim.range.end <= until
        );

        claims[one] = Some(claim);

        if is_settled {
            holds.push(one);
        } else {
            asks.push(one);
        }
    }

    if holds.is_empty() && asks.is_empty() && waits.is_empty() {
        return;
    }

    let stood = stood();
    let mut straits = Straits {
        all,
        turns,
        claims,
        holds,
        stood: &stood,
        step,
    };

    let (mut inside, mut outside): (Vec<usize>, Vec<usize>) =
        asks.into_iter().partition(|one| straits.is_inside(*one));

    let begins = |straits: &Straits<'_, '_>, one: usize| {
        let has_held = matches!(
            straits.turns[one].turn,
            Turn::Holds { .. } | Turn::Returns { .. }
        );
        let ahead = straits.claims[one]
            .as_ref()
            .zip(straits.turns[one].lane.as_ref())
            .map_or((false, 0), |(claim, lane)| {
                (
                    claim.ends_inside,
                    claim.range.start.saturating_sub(lane.here),
                )
            });

        (!has_held, ahead)
    };

    for those in [&mut inside, &mut outside] {
        those.sort_by(|one, other| {
            begins(&straits, *one)
                .cmp(&begins(&straits, *other))
                .then_with(|| straits.by_name(*one, *other))
        });
    }

    waits.sort_by(|one, other| {
        let since = |one: usize| straits.turns[one].waits_since;

        since(*one)
            .cmp(&since(*other))
            .then_with(|| straits.by_name(*one, *other))
    });

    for one in inside {
        if straits.claims[one].is_some() {
            straits.asks(one);
        }
    }

    for one in waits {
        straits.goes_on_waiting(one);
    }

    for one in outside {
        if straits.claims[one].is_some() {
            straits.asks(one);
        }
    }

    for one in straits.holds.clone() {
        straits.is_barred(one);
    }
}
