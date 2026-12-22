use bevy_ecs::entity::Entity;
use glam::DVec3;

const METRES_ONE_STANDS_BACK_WITHIN: f64 = 0.6;
const METRES_KEPT_BEHIND: f64 = 0.25;
const SECONDS_TO_CLOSE_UP_IN: f64 = 0.4;
const METRES_THAT_COUNT_AS_TOUCHING: f64 = 0.15;
const SECONDS_BEFORE_THEY_WOULD_TOUCH: f64 = 0.1;
const SHARE_OF_THE_PACE_THAT_IS_HELD_UP: f64 = 0.5;
const STEPS_HELD_UP_BY_ONE_NOBODY_LEADS: u64 = 60;
const STEPS_HELD_UP_BEFORE_THE_OTHERS_WAIT: u64 = 3 * 60;
const HEIGHTS_ON_ONE_LEVEL: f64 = 0.5;
const RISES_AT_MOST_FOR_A_METRE: f64 = 0.6;
const LEAST_PACE_THAT_GOES: f64 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    Walks { wants: f64, until: f64 },
    IsOnALink,
    Waits { wants: f64 },
    Stands,
    IsLedByNobodyHere,
}

#[derive(Clone, Copy, Debug)]
pub struct Passer {
    pub entity: Entity,
    pub at: DVec3,
    pub goes: f64,
    pub radius: f64,
    pub height: f64,
    pub does: Does,
    pub held_up_since: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Passes {
    pub goes: f64,
    pub lets_by: bool,
    pub held_up_since: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
struct Before(bool, u64, bool, Entity);

impl Passer {
    fn is_level_with(&self, other: &Self) -> bool {
        let across = (other.at.x - self.at.x).abs();
        let level = self.height.min(other.height) * HEIGHTS_ON_ONE_LEVEL;

        (other.at.y - self.at.y).abs() < level + across * RISES_AT_MOST_FOR_A_METRE
    }

    fn is_beside(&self, other: &Self) -> bool {
        self.at.y < other.at.y + other.height && other.at.y < self.at.y + self.height
    }

    fn gap_to(&self, other: &Self) -> f64 {
        (other.at.x - self.at.x).abs() - self.radius - other.radius
    }

    fn may_touch(&self, other: &Self) -> bool {
        let toward = (other.at.x - self.at.x).signum();
        let closes = ((self.goes - other.goes) * toward).max(0.0);

        self.is_beside(other)
            && self.gap_to(other)
                < METRES_THAT_COUNT_AS_TOUCHING + closes * SECONDS_BEFORE_THEY_WOULD_TOUCH
    }

    fn wants(&self) -> f64 {
        match self.does {
            Does::Walks { wants, .. } | Does::Waits { wants } => wants,
            _ => 0.0,
        }
    }

    fn is_held_up_for(&self, steps: u64, now: u64) -> bool {
        self.held_up_since.is_some_and(|since| now >= since + steps)
    }

    fn has_lost_patience(&self, now: u64) -> bool {
        self.is_held_up_for(STEPS_HELD_UP_BEFORE_THE_OTHERS_WAIT, now)
    }

    fn goes_before(&self, now: u64) -> Before {
        let is_first = self.has_lost_patience(now);
        let since = self.held_up_since.filter(|_| is_first).unwrap_or_default();

        Before(!is_first, since, self.wants() < 0.0, self.entity)
    }

    fn goes_past(&self, other: &Self) -> bool {
        let Does::Walks { wants, until } = self.does else {
            return false;
        };

        (until - other.at.x) * wants.signum() > self.radius + other.radius
    }

    fn rank(&self, is_held: bool) -> u8 {
        match self.does {
            Does::IsLedByNobodyHere => 4,
            Does::IsOnALink => 3,
            Does::Walks { .. } if !is_held => 2,
            Does::Walks { .. } | Does::Waits { .. } => 1,
            Does::Stands => 0,
        }
    }
}

struct Abreast<'a> {
    all: &'a [Passer],
    by_place: Vec<usize>,
    farthest: f64,
}

impl<'a> Abreast<'a> {
    fn of(all: &'a [Passer]) -> Self {
        let mut by_place: Vec<usize> = (0..all.len()).collect();

        by_place.sort_by(|one, other| {
            all[*one]
                .at
                .x
                .total_cmp(&all[*other].at.x)
                .then(all[*one].entity.cmp(&all[*other].entity))
        });

        let widest = all.iter().map(|one| one.radius).fold(0.0, f64::max);
        let fastest = all.iter().map(|one| one.goes.abs()).fold(0.0, f64::max);
        let closing = 2.0 * fastest * SECONDS_BEFORE_THEY_WOULD_TOUCH;

        Self {
            all,
            by_place,
            farthest: 2.0 * widest + METRES_ONE_STANDS_BACK_WITHIN.max(closing + 1.0),
        }
    }

    fn near(&self, index: usize) -> impl Iterator<Item = usize> + '_ {
        let from = self.all[index].at.x - self.farthest;
        let to = self.all[index].at.x + self.farthest;
        let first = self
            .by_place
            .partition_point(|other| self.all[*other].at.x < from);

        self.by_place[first..]
            .iter()
            .copied()
            .take_while(move |other| self.all[*other].at.x <= to)
            .filter(move |other| *other != index)
    }

    fn goes(&self, index: usize, is_held: &[bool], decided: &[bool], now: u64) -> f64 {
        let one = &self.all[index];
        let Does::Walks { wants, .. } = one.does else {
            return one.wants();
        };
        let toward = wants.signum();

        let is_first = one.has_lost_patience(now);
        let mut most = wants.abs();

        for other_index in self.near(index) {
            let other = &self.all[other_index];

            let ahead = (other.at.x - one.at.x) * toward;
            let reach = one.radius + other.radius;

            if !one.is_level_with(other)
                || ahead <= -reach
                || ahead >= reach + METRES_ONE_STANDS_BACK_WITHIN
            {
                continue;
            }

            let is_ahead = ahead > 0.0 || ahead == 0.0 && other.entity < one.entity;
            let keeps_behind = |goes: f64| {
                let left = ahead - reach - METRES_KEPT_BEHIND;

                (goes * toward).max(0.0) + (left / SECONDS_TO_CLOSE_UP_IN)
            };

            match other.does {
                Does::Walks { wants, .. } if wants * toward < 0.0 => {
                    if decided[other_index] && !is_held[other_index] {
                        return 0.0;
                    }
                }

                Does::Walks { .. } if is_ahead && !is_first => {
                    most = most.min(keeps_behind(other.goes));
                }

                Does::IsLedByNobodyHere
                    if one.goes_past(other)
                        && !one.is_held_up_for(STEPS_HELD_UP_BY_ONE_NOBODY_LEADS, now) =>
                {
                    if other.goes * toward < -LEAST_PACE_THAT_GOES {
                        return 0.0;
                    }

                    if is_ahead {
                        most = most.min(keeps_behind(other.goes));
                    }
                }

                _ => {}
            }
        }

        most.max(0.0) * toward
    }

    fn lets_by(&self, index: usize, is_held: &[bool]) -> bool {
        let one = &self.all[index];

        if one.does == Does::IsLedByNobodyHere {
            return false;
        }

        let rank = |index: usize| (self.all[index].rank(is_held[index]), self.all[index].entity);

        self.near(index).any(|other_index| {
            let other = &self.all[other_index];

            if !one.may_touch(other) {
                return false;
            }

            if other.does != Does::IsLedByNobodyHere {
                return rank(index) < rank(other_index);
            }

            one.gap_to(other) < 0.0
                || one.goes_past(other)
                || matches!(one.does, Does::Waits { .. })
        })
    }

    fn is_clear(&self, index: usize) -> bool {
        let one = &self.all[index];

        self.near(index).all(|other| {
            let other = &self.all[other];

            !one.is_level_with(other) || one.gap_to(other) >= METRES_ONE_STANDS_BACK_WITHIN
        })
    }
}

pub fn made_room(all: &[Passer], now: u64) -> Vec<Passes> {
    let abreast = Abreast::of(all);
    let mut first: Vec<usize> = (0..all.len()).collect();

    first.sort_by(|one, other| {
        let [one, other] = [one, other].map(|index| all[*index].goes_before(now));

        one.partial_cmp(&other).unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut decided = vec![false; all.len()];
    let mut is_held = vec![false; all.len()];
    let mut goes = vec![0.0; all.len()];

    for index in first {
        let one = &all[index];

        goes[index] = abreast.goes(index, &is_held, &decided, now);
        is_held[index] = matches!(one.does, Does::Walks { .. })
            && goes[index].abs() < one.wants().abs() * SHARE_OF_THE_PACE_THAT_IS_HELD_UP;
        decided[index] = true;
    }

    all.iter()
        .enumerate()
        .map(|(index, one)| {
            let held_up_since = if is_held[index] {
                Some(one.held_up_since.unwrap_or(now))
            } else {
                one.held_up_since.filter(|_| {
                    one.is_held_up_for(STEPS_HELD_UP_BY_ONE_NOBODY_LEADS, now)
                        && !abreast.is_clear(index)
                })
            };

            Passes {
                goes: goes[index],
                lets_by: abreast.lets_by(index, &is_held),
                held_up_since,
            }
        })
        .collect()
}
