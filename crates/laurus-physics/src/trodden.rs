use std::collections::{BTreeMap, VecDeque};

use bevy_ecs::{
    query::With,
    resource::Resource,
    system::{Query, Res, ResMut},
};
use glam::DVec3;
use laurus_scene::{Clock, Strewn};
use rapier3d_f64::prelude::{Aabb, PhysicsWorld, RigidBody};

use crate::{
    parts::Walker,
    physics::{Embodied, Physics, wide},
};

pub const SECONDS_UNTIL_IT_STANDS_AGAIN: f64 = 6.0;
const METRES_BETWEEN_MARKS: f64 = 0.5;
const FARTHEST_GONE_IN_A_STEP: f64 = 3.0;
const NARROWEST_THAT_TREADS: f64 = 0.1;
const WIDEST_THAT_TREADS: f64 = 20.0;

pub(crate) type Whose = (u32, u32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trod {
    pub from: DVec3,
    pub to: DVec3,
    pub radius: f64,
    pub risen: [f64; 2],
}

#[derive(Clone, Copy, Debug)]
struct Mark {
    at: DVec3,
    left: f64,
    is_apart: bool,
}

#[derive(Debug, Default)]
struct Trail {
    radius: f64,
    marks: VecDeque<Mark>,
}

#[derive(Debug, Default, Resource)]
pub struct Trodden {
    trails: BTreeMap<Whose, Trail>,
}

pub(crate) struct Treads {
    pub whose: Whose,
    pub at: DVec3,
    pub radius: f64,
}

impl Mark {
    fn risen(&self, now: f64) -> f64 {
        ((now - self.left) / SECONDS_UNTIL_IT_STANDS_AGAIN).clamp(0.0, 1.0)
    }
}

impl Trail {
    fn goes_on(&mut self, at: DVec3, radius: f64, now: f64) {
        let here = |is_apart| Mark {
            at,
            left: now,
            is_apart,
        };

        self.radius = radius;

        let is_apart = self
            .marks
            .back()
            .is_none_or(|last| last.at.distance(at) > FARTHEST_GONE_IN_A_STEP);

        if is_apart {
            self.marks.extend([here(true), here(false)]);

            return;
        }

        let kept = self.marks.len().saturating_sub(2);

        if self.marks[kept].at.distance(at) < METRES_BETWEEN_MARKS {
            self.marks.pop_back();
        }

        self.marks.push_back(here(false));
    }

    fn forgets_what_stands_again(&mut self, now: f64) {
        while self
            .marks
            .get(1)
            .is_some_and(|next| next.risen(now) >= 1.0 || next.left > now)
        {
            self.marks.pop_front();
        }

        if self.marks.len() < 2 {
            self.marks.clear();
        }
    }

    fn trod(&self, now: f64) -> impl Iterator<Item = Trod> {
        let between = move |one: &Mark, other: &Mark| Trod {
            from: one.at,
            to: other.at,
            radius: self.radius,
            risen: [one.risen(now), other.risen(now)],
        };

        self.marks
            .iter()
            .zip(self.marks.iter().skip(1))
            .filter(|(_, to)| !to.is_apart)
            .map(move |(from, to)| between(from, to))
            .chain(self.marks.back().map(move |last| between(last, last)))
    }
}

impl Trodden {
    pub fn seen_at(&self, now: f64) -> impl Iterator<Item = Trod> {
        self.trails
            .values()
            .flat_map(move |trail| trail.trod(now))
            .filter(|trod| trod.risen[1] < 1.0)
    }

    fn hears(&mut self, all: impl IntoIterator<Item = Treads>, now: f64) {
        for Treads { whose, at, radius } in all {
            self.trails
                .entry(whose)
                .or_default()
                .goes_on(at, radius, now);
        }

        self.trails.retain(|_, trail| {
            trail.forgets_what_stands_again(now);

            !trail.marks.is_empty()
        });
    }
}

impl Treads {
    pub(crate) fn of(world: &PhysicsWorld, body: &RigidBody, whose: Whose) -> Option<Self> {
        let around: Aabb = body
            .colliders()
            .iter()
            .filter_map(|solid| world.colliders.get(*solid))
            .filter(|solid| !solid.is_sensor())
            .map(|solid| solid.compute_aabb())
            .reduce(|one, other| Aabb::new(one.mins.min(other.mins), one.maxs.max(other.maxs)))?;
        let [least, most] = [around.mins, around.maxs].map(wide);

        let radius = (most.x - least.x).min(most.z - least.z) * 0.5;
        let at = ((least + most) * 0.5).with_y(least.y);

        ((NARROWEST_THAT_TREADS..WIDEST_THAT_TREADS).contains(&radius) && at.is_finite())
            .then_some(Self { whose, at, radius })
    }
}

pub fn growth_is_trodden(
    mut trodden: ResMut<'_, Trodden>,
    physics: Res<'_, Physics>,
    clock: Res<'_, Clock>,
    strewn: Query<'_, '_, &Strewn>,
    walkers: Query<'_, '_, &Embodied, With<Walker>>,
) {
    if !strewn.iter().any(|strewn| strewn.yields > 0.0) {
        trodden.trails.clear();

        return;
    }

    let world = &physics.world;
    let now = clock.steps as f64 * clock.passed.as_secs_f64();

    let walkers = walkers
        .iter()
        .filter_map(|embodied| Some((embodied.body, world.bodies.get(embodied.body)?)));
    let all = world
        .bodies
        .iter()
        .filter(|(_, body)| body.is_dynamic())
        .chain(walkers)
        .filter_map(|(whose, body)| Treads::of(world, body, whose.into_raw_parts()));

    trodden.hears(all, now);
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::{SECONDS_UNTIL_IT_STANDS_AGAIN, Treads, Trodden};

    const WHOSE: (u32, u32) = (1, 0);

    fn at(x: f64) -> Treads {
        Treads {
            whose: WHOSE,
            at: DVec3::X * x,
            radius: 0.3,
        }
    }

    fn risen_at(trodden: &Trodden, x: f64, now: f64) -> f64 {
        trodden
            .seen_at(now)
            .filter_map(|trod| {
                let goes = trod.to - trod.from;
                let along = DVec3::X * x - trod.from;

                let share = (along.dot(goes) / goes.length_squared().max(f64::MIN_POSITIVE))
                    .clamp(0.0, 1.0);

                ((along - goes * share).length() <= trod.radius)
                    .then(|| trod.risen[0] + (trod.risen[1] - trod.risen[0]) * share)
            })
            .fold(1.0, f64::min)
    }

    #[test]
    fn what_is_trodden_lies_while_it_is_stood_on_and_stands_again_after_its_time() {
        let mut trodden = Trodden::default();

        for step in 0..=300 {
            let now = f64::from(step) / 60.0;

            trodden.hears([at(now.min(2.0) * 1.5)], now);
        }

        let passed = |x: f64| x / 1.5;

        for x in [0.4, 1.1, 1.9, 2.4] {
            for later in [5.0, 5.7, 6.4] {
                let wanted = ((later - passed(x)) / SECONDS_UNTIL_IT_STANDS_AGAIN).min(1.0);
                let risen = risen_at(&trodden, x, later);

                assert!(risen <= wanted + 1e-9, "{x} {later}: {risen} {wanted}");
                assert!(
                    (risen - wanted).abs() < 0.05,
                    "{x} {later}: {risen} {wanted}"
                );
            }
        }

        assert_eq!(risen_at(&trodden, 3.1, 5.0), 0.0);
        assert_eq!(risen_at(&trodden, -1.0, 5.0), 1.0);

        trodden.hears([], 5.0 + SECONDS_UNTIL_IT_STANDS_AGAIN);

        assert_eq!(
            trodden.seen_at(5.0 + SECONDS_UNTIL_IT_STANDS_AGAIN).count(),
            0
        );
        assert!(trodden.trails.is_empty());
    }

    #[test]
    fn who_is_put_elsewhere_treads_on_nothing_between() {
        let mut trodden = Trodden::default();

        trodden.hears([at(0.0)], 0.0);
        trodden.hears([at(40.0)], 0.1);

        assert_eq!(risen_at(&trodden, 20.0, 0.1), 1.0);
        assert_eq!(risen_at(&trodden, 40.0, 0.1), 0.0);
        assert!(risen_at(&trodden, 0.0, 0.1) < 0.05);
    }

    #[test]
    fn who_stands_for_long_is_kept_as_little() {
        let mut trodden = Trodden::default();

        for step in 0..10_000 {
            trodden.hears([at(f64::from(step % 7) * 0.01)], f64::from(step) / 60.0);
        }

        assert!(trodden.seen_at(10_000.0 / 60.0).count() <= 3);
    }
}
