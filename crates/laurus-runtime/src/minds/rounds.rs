use bevy_ecs::{entity::Entity, hierarchy::Children, world::World};
use glam::{DVec3, Vec3};
use laurus_scene::{Id, Point};

use super::{
    parts::{GOES_BACK, GOES_ONCE, Intent, Mind, ROUNDS},
    thinking::{flat, found, looks_toward, sends, standing},
};
use crate::navigation::{Navigates, feet_of};

const HIGHEST_A_POINT_STOOD_ON_IS_ABOVE_OR_BELOW_THE_FEET: f64 = 1.0;
const SECONDS_BETWEEN_TRIES_WHERE_NONE_CAN_BE_REACHED: f64 = 10.0;

pub(super) struct Round {
    points: Vec<(Id, Entity)>,
    at: Option<usize>,
}

impl Mind {
    pub(super) fn leaves_its_rounds(&mut self) {
        self.point.clear();
        self.waited = None;
        self.passed_over = 0;
    }
}

impl Round {
    fn of(world: &World, entity: Entity, mind: &Mind, intent: &Intent) -> Self {
        let whole = found(world, entity, &intent.at);
        let mut points: Vec<(i32, Id, Entity)> = whole
            .and_then(|whole| world.get::<Children>(whole))
            .into_iter()
            .flatten()
            .filter_map(|child| {
                let point = world.get::<Point>(*child)?;
                let id = world.get::<Id>(*child)?;

                Some((point.rank, id.clone(), *child))
            })
            .collect();

        points.sort();

        let at = points
            .iter()
            .position(|(_, id, _)| id.as_str() == mind.point);

        Self {
            points: points
                .into_iter()
                .map(|(_, id, point)| (id, point))
                .collect(),
            at,
        }
    }

    fn place(&self, world: &World) -> Option<DVec3> {
        let (_, point) = self.points[self.at?];

        Some(standing(world, point).at)
    }

    fn is_at_the_last(&self) -> bool {
        self.at.is_some_and(|at| at + 1 == self.points.len())
    }

    fn goes_to(&self, mind: &mut Mind, at: usize) {
        mind.point = self.points[at].0.as_str().to_owned();
        mind.waited = None;
    }

    fn goes_on_from_the_nearest(
        &mut self,
        world: &World,
        entity: Entity,
        mind: &mut Mind,
        intent: &Intent,
    ) {
        let feet = feet_of(world, entity);
        let apart = |point: Entity| standing(world, point).at.distance(feet);
        let nearest = self
            .points
            .iter()
            .enumerate()
            .min_by(|one, other| apart(one.1.1).total_cmp(&apart(other.1.1)));

        mind.leaves_its_rounds();

        let Some((nearest, &(_, point))) = nearest else {
            return;
        };

        self.at = Some(nearest);
        self.goes_to(mind, nearest);

        let at = standing(world, point).at;
        let stands_on_it = flat(at).distance(flat(feet)) <= f64::from(intent.within)
            && (at.y - feet.y).abs() <= HIGHEST_A_POINT_STOOD_ON_IS_ABOVE_OR_BELOW_THE_FEET;
        let is_over = intent.goes_round == GOES_ONCE && self.is_at_the_last();

        if stands_on_it && !is_over {
            self.goes_to_the_next(mind, &intent.goes_round);
        }
    }

    fn goes_to_the_next(&self, mind: &mut Mind, goes_round: &str) {
        let (Some(at), many) = (self.at, self.points.len()) else {
            return;
        };

        if many < 2 {
            return;
        }

        if goes_round != GOES_BACK {
            self.goes_to(mind, (at + 1) % many);

            return;
        }

        if at == 0 {
            mind.heads_back = false;
        } else if at + 1 == many {
            mind.heads_back = true;
        }

        self.goes_to(mind, if mind.heads_back { at - 1 } else { at + 1 });
    }

    fn is_sent_to_it(&self, world: &World, navigates: &Navigates, within: f32) -> bool {
        self.place(world)
            .zip(navigates.to)
            .is_some_and(|(place, to)| place.distance(DVec3::from(to)) <= f64::from(within))
    }

    fn has_arrived(&self, world: &World, entity: Entity, within: f32) -> bool {
        world.get::<Navigates>(entity).is_some_and(|navigates| {
            navigates.arrived && self.is_sent_to_it(world, navigates, within)
        })
    }

    fn falls_short(&self, world: &World, entity: Entity, within: f32) -> bool {
        world.get::<Navigates>(entity).is_some_and(|navigates| {
            navigates.falls_short && self.is_sent_to_it(world, navigates, within)
        })
    }

    pub(super) fn waits(
        world: &World,
        entity: Entity,
        mind: &mut Mind,
        intent: &Intent,
        seconds: f64,
    ) -> bool {
        if intent.does != ROUNDS {
            return false;
        }

        if let Some(waited) = &mut mind.waited {
            *waited += seconds;

            return false;
        }

        let reaches =
            Self::of(world, entity, mind, intent).has_arrived(world, entity, intent.within);

        if reaches {
            mind.waited = Some(0.0);
            mind.passed_over = 0;
        }

        reaches
    }

    fn passes_over(&self, mind: &mut Mind, intent: &Intent, seconds: f64) {
        let many = u32::try_from(self.points.len()).unwrap_or(u32::MAX);
        let is_any_left_to_try = mind.passed_over.saturating_add(1) < many;

        if is_any_left_to_try {
            mind.passed_over += 1;

            if intent.goes_round == GOES_ONCE && self.is_at_the_last() {
                mind.waited = Some(f64::from(intent.waits));
            } else {
                self.goes_to_the_next(mind, &intent.goes_round);
            }

            return;
        }

        mind.passed_over = many;

        let tries =
            |seconds: f64| (seconds / SECONDS_BETWEEN_TRIES_WHERE_NONE_CAN_BE_REACHED) as u64;

        if tries(mind.seconds) > tries(mind.seconds - seconds) {
            self.goes_to_the_next(mind, &intent.goes_round);
        }
    }
}

pub(super) fn goes_on(
    world: &World,
    entity: Entity,
    mind: &mut Mind,
    intent: &Intent,
    seconds: f64,
) {
    if intent.does != ROUNDS {
        return;
    }

    let mut round = Round::of(world, entity, mind, intent);

    if round.at.is_none() {
        round.goes_on_from_the_nearest(world, entity, mind, intent);

        return;
    }

    let has_waited = mind
        .waited
        .is_some_and(|waited| waited >= f64::from(intent.waits));
    let is_over = intent.goes_round == GOES_ONCE && round.is_at_the_last();

    if has_waited && !is_over {
        round.goes_to_the_next(mind, &intent.goes_round);
    } else if mind.waited.is_none() && round.falls_short(world, entity, intent.within) {
        round.passes_over(mind, intent, seconds);
    }
}

pub(super) fn place_of_the_point(
    world: &World,
    entity: Entity,
    mind: &Mind,
    intent: &Intent,
) -> Option<DVec3> {
    Round::of(world, entity, mind, intent).place(world)
}

pub(super) fn is_done(world: &World, entity: Entity, mind: &Mind, intent: &Intent) -> bool {
    let round = Round::of(world, entity, mind, intent);
    let has_waited = mind
        .waited
        .is_some_and(|waited| waited >= f64::from(intent.waits));

    round.points.is_empty()
        || (intent.goes_round == GOES_ONCE && round.is_at_the_last() && has_waited)
}

fn faces(world: &mut World, entity: Entity, point: Entity, seconds: f64) {
    let looks = (standing(world, point).turned * Vec3::NEG_Z).as_dvec3();
    let feet = feet_of(world, entity);

    if flat(looks).length_squared() > f64::EPSILON {
        looks_toward(world, entity, feet + looks, seconds);
    }
}

pub(super) fn acts(world: &mut World, entity: Entity, mind: &Mind, intent: &Intent, seconds: f64) {
    let round = Round::of(world, entity, mind, intent);

    if mind.waited.is_none() {
        sends(world, entity, round.place(world), intent, 0.0);
    } else if round.has_arrived(world, entity, intent.within) {
        if let Some(at) = round.at {
            faces(world, entity, round.points[at].1, seconds);
        }
    } else {
        sends(world, entity, None, intent, 0.0);
    }
}
