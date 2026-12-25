use std::{collections::BTreeMap, f64::consts::TAU};

use bevy_ecs::entity::Entity;
use glam::{DVec2, DVec3};
use laurus_navigation::{Able, Mesh, Seen};

use super::comers::{Comer, Meets};

const SECONDS_IT_LOOKS_AHEAD: f64 = 2.5;
const FARTHEST_ONE_LOOKED_AHEAD: f64 = 6.0;
const FARTHEST_A_THING_LOOKED_AHEAD: f64 = 40.0;
const ROOM_LEFT_BETWEEN: f64 = 0.15;
const RINGS: [f64; 6] = [0.4, 0.8, 1.2, 1.6, 2.2, 3.0];
const DIRECTIONS: u32 = 16;
const BOTH_WAYS_ALONG: [DVec2; 2] = [DVec2::X, DVec2::NEG_X];
const METRES_BETWEEN_GROUNDS_FELT: f64 = 0.4;
const BACK_WITHIN: f64 = 0.1;
const METRES_OF_A_CELL: f64 = 8.0;

type Cell = (i64, i64);

#[derive(Clone, Debug)]
struct Taken {
    by: Entity,
    along: Vec<DVec3>,
    radius: f64,
    height: f64,
    passes: bool,
    comer: Option<Comer>,
}

#[derive(Clone, Copy)]
pub struct Standing<'a> {
    pub entity: Entity,
    pub feet: DVec3,
    pub radius: f64,
    pub height: f64,
    pub mesh: &'a Mesh,
    pub able: &'a Able,
    pub seen: Seen,
    pub meets: Meets<'a>,
}

#[derive(Debug, Default)]
pub struct Ground {
    taken: Vec<Taken>,
    cells: BTreeMap<Cell, Vec<usize>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aside {
    Stays,
    StepsTo(DVec3),
    IsBack,
}

fn flat(at: DVec3) -> DVec2 {
    DVec2::new(at.x, at.z)
}

fn cell_of(at: DVec3) -> Cell {
    (
        (at.x / METRES_OF_A_CELL).floor() as i64,
        (at.z / METRES_OF_A_CELL).floor() as i64,
    )
}

fn off_a_side([from, to]: [DVec3; 2], at: DVec3, height: f64) -> Option<f64> {
    let along = flat(to) - flat(from);
    let share = ((flat(at) - flat(from)).dot(along) / along.length_squared().max(f64::EPSILON))
        .clamp(0.0, 1.0);
    let nearest = from.lerp(to, share);

    ((nearest.y - at.y).abs() < height).then(|| flat(nearest).distance(flat(at)))
}

pub fn stands_at_its_end(
    feet: DVec3,
    points: &[DVec3],
    speed: f64,
    stops_short_by: f64,
) -> Option<DVec3> {
    let looks = (speed * SECONDS_IT_LOOKS_AHEAD).min(FARTHEST_ONE_LOOKED_AHEAD);
    let ends_near = length_of(feet, points) - stops_short_by <= looks;

    ends_near
        .then(|| ahead_of(feet, points, speed, stops_short_by).pop())
        .flatten()
}

fn length_of(feet: DVec3, points: &[DVec3]) -> f64 {
    std::iter::once(&feet)
        .chain(points)
        .zip(points)
        .map(|(from, to)| from.distance(*to))
        .sum()
}

pub fn ahead_of(feet: DVec3, points: &[DVec3], speed: f64, stops_short_by: f64) -> Vec<DVec3> {
    let mut left = (length_of(feet, points) - stops_short_by)
        .min(speed * SECONDS_IT_LOOKS_AHEAD)
        .min(FARTHEST_ONE_LOOKED_AHEAD);

    let mut along = vec![feet];
    let mut from = feet;

    for to in points {
        if left <= 0.0 {
            break;
        }

        let length = from.distance(*to);
        let share = (left / length.max(f64::EPSILON)).min(1.0);

        along.push(from.lerp(*to, share));
        left -= length;
        from = *to;
    }

    along
}

impl Ground {
    pub fn is_gone_over(&mut self, by: Entity, along: Vec<DVec3>, [radius, height]: [f64; 2]) {
        self.takes(Taken {
            by,
            along,
            radius,
            height,
            passes: true,
            comer: None,
        });
    }

    pub fn is_come_over_by(&mut self, comer: Comer) {
        let goes = comer.mover.velocity * SECONDS_IT_LOOKS_AHEAD;
        let far = goes.clamp_length_max(FARTHEST_A_THING_LOOKED_AHEAD);
        let from = comer.mover.at;

        self.takes(Taken {
            by: comer.comes.body,
            along: vec![from, from + DVec3::new(far.x, 0.0, far.y)],
            radius: comer.mover.radius,
            height: comer.mover.height,
            passes: true,
            comer: Some(comer),
        });
    }

    pub fn is_stood_on(&mut self, by: Entity, at: DVec3, [radius, height]: [f64; 2]) {
        self.takes(Taken {
            by,
            along: vec![at],
            radius,
            height,
            passes: false,
            comer: None,
        });
    }

    fn takes(&mut self, taken: Taken) {
        let index = self.taken.len();

        let (Some(least), Some(most)) = (
            taken.along.iter().copied().reduce(DVec3::min),
            taken.along.iter().copied().reduce(DVec3::max),
        ) else {
            return;
        };

        let (least, most) = (cell_of(least), cell_of(most));

        for x in least.0..=most.0 {
            for z in least.1..=most.1 {
                self.cells.entry((x, z)).or_default().push(index);
            }
        }

        self.taken.push(taken);
    }

    fn near(&self, one: &Standing<'_>) -> Vec<&Taken> {
        let (x, z) = cell_of(one.feet);
        let mut near: Vec<usize> = (x - 1..=x + 1)
            .flat_map(|x| (z - 1..=z + 1).map(move |z| (x, z)))
            .filter_map(|cell| self.cells.get(&cell))
            .flatten()
            .copied()
            .collect();

        near.sort_unstable();
        near.dedup();

        near.into_iter()
            .map(|index| &self.taken[index])
            .filter(|taken| taken.by != one.entity)
            .filter(|taken| {
                taken
                    .comer
                    .is_none_or(|comer| one.meets.is_in_the_way(&comer))
            })
            .collect()
    }

    pub fn asks_to_step_aside(&self, one: &Standing<'_>) -> bool {
        let passing: Vec<&Taken> = self
            .near(one)
            .into_iter()
            .filter(|taken| taken.passes)
            .collect();

        room_at(&passing, one, one.feet) < 0.0
    }

    pub fn steps_aside(
        &self,
        one: &Standing<'_>,
        stood_at: DVec3,
        steps_to: Option<DVec3>,
    ) -> Aside {
        let near = self.near(one);
        let has_room = |at: DVec3| {
            room_at(&near, one, at) >= ROOM_LEFT_BETWEEN && is_walked_straight_to(one, at)
        };

        if has_room(stood_at) {
            return if flat(one.feet).distance(flat(stood_at)) <= BACK_WITHIN {
                Aside::IsBack
            } else {
                Aside::StepsTo(stood_at)
            };
        }

        if let Some(kept) = steps_to.filter(|kept| *kept != stood_at && has_room(*kept)) {
            return Aside::StepsTo(kept);
        }

        if room_at(&near, one, one.feet) >= ROOM_LEFT_BETWEEN {
            return Aside::Stays;
        }

        RINGS
            .into_iter()
            .find_map(|far| {
                ways_from(one.seen)
                    .into_iter()
                    .map(|toward| one.feet + DVec3::new(toward.x, 0.0, toward.y) * far)
                    .filter(|at| has_room(*at))
                    .min_by(|one, other| {
                        flat(*one)
                            .distance(flat(stood_at))
                            .total_cmp(&flat(*other).distance(flat(stood_at)))
                    })
            })
            .map_or(Aside::Stays, Aside::StepsTo)
    }
}

fn ways_from(seen: Seen) -> Vec<DVec2> {
    if seen == Seen::FromTheSide {
        return BOTH_WAYS_ALONG.to_vec();
    }

    (0..DIRECTIONS)
        .map(|part| DVec2::from_angle(f64::from(part) / f64::from(DIRECTIONS) * TAU))
        .collect()
}

fn room_at(near: &[&Taken], one: &Standing<'_>, at: DVec3) -> f64 {
    near.iter()
        .filter_map(|taken| {
            let height = one.height.max(taken.height);

            let off = match taken.along.as_slice() {
                [only] => off_a_side([*only, *only], at, height),

                sides => sides
                    .windows(2)
                    .filter_map(|side| off_a_side([side[0], side[1]], at, height))
                    .min_by(f64::total_cmp),
            };

            Some(off? - taken.radius - one.radius)
        })
        .fold(f64::INFINITY, f64::min)
}

fn is_walked_straight_to(one: &Standing<'_>, at: DVec3) -> bool {
    let parts = (one.feet.distance(at) / METRES_BETWEEN_GROUNDS_FELT)
        .ceil()
        .max(1.0) as u32;

    (1..=parts).all(|part| {
        one.mesh.stands_of(
            one.able,
            one.feet.lerp(at, f64::from(part) / f64::from(parts)),
        )
    })
}
