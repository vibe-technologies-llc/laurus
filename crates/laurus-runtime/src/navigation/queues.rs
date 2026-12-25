use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;
use glam::{DVec2, DVec3};
use laurus_navigation::{By, Link, LinkId};

const METRES_THE_FIRST_WAITS_OFF: f64 = 1.3;
const METRES_THE_NEXT_WAITS_BEHIND: f64 = 0.6;
const MOST_THAT_STAND_BEHIND: usize = 6;
const HEIGHTS_BETWEEN_CLIMBERS: f64 = 1.3;
const SECONDS_TO_BACK_OFF_IN: f64 = 0.4;
const STANDS_WITHIN: f64 = 0.15;
const STEPS_THE_FIRST_HAS_TO_COME: u64 = 6 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Line {
    OneAtATime(LinkId),
    UpByLift(LinkId),
    DownByLift(LinkId),
}

#[derive(Clone, Copy, Debug)]
pub struct Upon {
    pub from: DVec3,
    pub feet: DVec3,
}

#[derive(Clone, Copy, Debug)]
struct Called {
    first: Entity,
    at: u64,
}

#[derive(Debug, Default)]
pub struct Queues {
    waiting: BTreeMap<Line, Vec<Entity>>,
    called: BTreeMap<Line, Called>,
    upon: BTreeMap<Line, Vec<Upon>>,
}

fn flat(at: DVec3) -> DVec2 {
    DVec2::new(at.x, at.z)
}

impl Line {
    pub fn of(link: &Link) -> Self {
        let is_up = link.from.y < link.to.y;

        match link.by {
            By::Lift if is_up => Self::UpByLift(link.id),
            By::Lift => Self::DownByLift(link.id),
            _ => Self::OneAtATime(match link.id {
                LinkId::Hung { rope, .. } => LinkId::Hung { rope, number: 0 },
                id => id,
            }),
        }
    }

    const fn is_called_one_by_one(self) -> bool {
        matches!(self, Self::OneAtATime(_))
    }
}

impl Queues {
    pub fn are_now(
        &mut self,
        seek: &BTreeMap<Entity, Line>,
        upon: impl Iterator<Item = (Line, Upon)>,
        step: u64,
    ) {
        self.waiting.retain(|id, waiting| {
            waiting.retain(|entity| seek.get(entity) == Some(id));

            !waiting.is_empty()
        });

        for (entity, id) in seek {
            let waiting = self.waiting.entry(*id).or_default();

            if !waiting.contains(entity) {
                waiting.push(*entity);
            }
        }

        self.upon.clear();

        for (id, one) in upon {
            self.upon.entry(id).or_default().push(one);
        }

        self.sends_who_does_not_come_to_the_back(step);
    }

    fn sends_who_does_not_come_to_the_back(&mut self, step: u64) {
        let Self {
            waiting,
            called,
            upon,
        } = self;

        called.retain(|id, _| waiting.contains_key(id) && !upon.contains_key(id));

        for (id, waiting) in waiting
            .iter_mut()
            .filter(|(id, _)| id.is_called_one_by_one() && !upon.contains_key(id))
        {
            let Some(first) = waiting.first().copied() else {
                continue;
            };
            let was = called.entry(*id).or_insert(Called { first, at: step });

            if was.first != first {
                *was = Called { first, at: step };
            } else if step >= was.at + STEPS_THE_FIRST_HAS_TO_COME {
                waiting.rotate_left(1);
                *was = Called {
                    first: waiting[0],
                    at: step,
                };
            }
        }
    }

    pub fn is_begun_by_one_from(&mut self, link: &Link, feet: DVec3) {
        self.upon.entry(Line::of(link)).or_default().push(Upon {
            from: link.from,
            feet,
        });
    }

    fn is_free(&self, link: &Link, height: f64) -> bool {
        self.upon
            .get(&Line::of(link))
            .into_iter()
            .flatten()
            .all(|one| {
                link.by == By::Climb
                    && one.from == link.from
                    && (one.feet.y - link.from.y).abs() >= height * HEIGHTS_BETWEEN_CLIMBERS
            })
    }

    pub fn before(&self, entity: Entity, link: &Link) -> usize {
        self.waiting
            .get(&Line::of(link))
            .and_then(|waiting| waiting.iter().position(|waits| *waits == entity))
            .unwrap_or_default()
    }

    pub fn place_of(&self, entity: Entity, link: &Link, height: f64) -> Option<usize> {
        let before = self.before(entity, link);

        (before > 0 || !self.is_free(link, height)).then_some(before)
    }
}

fn waits_off(place: usize) -> f64 {
    METRES_THE_FIRST_WAITS_OFF
        + METRES_THE_NEXT_WAITS_BEHIND * place.min(MOST_THAT_STAND_BEHIND) as f64
}

pub fn waits_clear_of(shaft: DVec2, link: &Link, place: usize, feet: DVec3, speed: f64) -> DVec2 {
    let toward = (shaft - flat(link.from)).normalize_or_zero();
    let away = flat(feet) - flat(link.from);

    let clear = away - toward * away.dot(toward).max(0.0);
    let left = clear.normalize_or(-toward) * waits_off(place) - away;

    if left.length() <= STANDS_WITHIN {
        return DVec2::ZERO;
    }

    (left / SECONDS_TO_BACK_OFF_IN).clamp_length_max(speed)
}

pub fn waits(link: &Link, place: usize, feet: DVec3, speed: f64) -> DVec2 {
    let off = waits_off(place);
    let away = flat(feet) - flat(link.from);

    let further = off - away.length();

    if further.abs() <= STANDS_WITHIN {
        return DVec2::ZERO;
    }

    let outward = away.normalize_or(-link.along().normalize_or_zero());

    outward * (further / SECONDS_TO_BACK_OFF_IN).clamp(-speed, speed)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A_LADDER: Line = Line::OneAtATime(LinkId::Placed(1));

    #[test]
    fn the_first_of_a_queue_that_never_comes_lets_the_next_go_before_it() {
        let [stuck, next] = [1, 2].map(Entity::from_bits);

        let seek = BTreeMap::from([(stuck, A_LADDER), (next, A_LADDER)]);
        let mut queues = Queues::default();

        let first_at = |queues: &mut Queues, step| {
            queues.are_now(&seek, std::iter::empty(), step);

            queues.waiting[&A_LADDER][0]
        };

        assert_eq!(first_at(&mut queues, 0), stuck);
        assert_eq!(
            first_at(&mut queues, STEPS_THE_FIRST_HAS_TO_COME - 1),
            stuck
        );
        assert_eq!(first_at(&mut queues, STEPS_THE_FIRST_HAS_TO_COME), next);
        assert_eq!(
            first_at(&mut queues, 2 * STEPS_THE_FIRST_HAS_TO_COME),
            stuck
        );
    }
}
