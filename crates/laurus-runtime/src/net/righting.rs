use std::{collections::VecDeque, mem, time::Duration};

use bevy_ecs::{
    change_detection::DetectChangesMut,
    entity::{Entity, EntityHashMap, EntityHashSet},
    hierarchy::{ChildOf, Children},
    resource::Resource,
    world::World,
};
use glam::{DVec3, Mat3, Quat};
use laurus_physics::{
    Again, Beside, Doing, Hands, Moving, OnARope, Underway, Walker, Walking, all_go_on_as,
    drives_again, goes_on_as, is_driven, tied_to, underway, walks_over_again,
};
use laurus_scene::{Between, Clock, Place, Standing};

use crate::{
    driving::{driver_of, sits_down, standing, stands_up},
    game::STEP,
    net::{
        input::{Does, Stepped},
        moves::Gone,
        stood::Stood,
    },
};

const MOST_REMEMBERED: usize = 180;
const MOST_STEPS_DRIVEN_AGAIN: usize = 40;
const EVEN_ANSWERS_UNTIL_WHAT_IS_SHOVED_LIES_AS_IT_WILL: u8 = 2;
const MOST_ANSWERS_A_SHOVED_THING_WAITS_FOR: u8 = 10;
const METRES_THAT_ARE_THE_SAME: f64 = 1e-3;
const METRES_A_SECOND_THAT_ARE_THE_SAME: f64 = 1e-2;
const DEGREES_THAT_ARE_THE_SAME: f32 = 0.02;
const METRES_OFF_WHILE_IT_GOES: f64 = 0.03;
const DEGREES_OFF_WHILE_IT_GOES: f32 = 0.5;
const METRES_A_SECOND_OFF: f32 = 0.15;
const TURNS_A_SECOND_OFF: f32 = 0.3;
const DEGREES_OFF_AT_REST: f32 = 0.05;
const METRES_A_SECOND_AT_REST: f32 = 0.02;
const METRES_A_WALK_IS_PUT_RIGHT_AT_ONCE: f64 = 2.0;
pub const METRES_WHAT_GOES_IS_PUT_RIGHT_AT_ONCE: f64 = 5.0;
const SECONDS_TO_BE_PUT_RIGHT_OVER: f64 = 0.1;
const METRES_NOT_SEEN: f64 = 5e-4;
const DEGREES_NOT_SEEN: f32 = 0.02;

#[derive(Clone, Debug)]
pub struct Kept {
    pub place: Place,
    pub walks: Option<KeptWalk>,
    pub sits_in: Option<Entity>,
    pub goes: Option<Underway>,
}

#[derive(Clone, Copy, Debug)]
pub struct KeptWalk {
    pub before: Walking,
    pub after: Walking,
    pub crouches: bool,
    pub is_low: bool,
}

#[derive(Debug)]
struct Remembered {
    number: u32,
    things: EntityHashMap<Kept>,
    does: Does,
    gets_in_or_out: bool,
    lands: Option<DVec3>,
}

#[derive(Clone, Copy, Debug)]
struct Off {
    by: DVec3,
    turned: Quat,
}

#[derive(Clone, Copy, Debug)]
struct Answered {
    after: After,
    evenly: u8,
    waited: u8,
}

#[derive(Debug, Default, Resource)]
pub struct Taken {
    remembered: VecDeque<Remembered>,
    off: EntityHashMap<Off>,
    answered_last: Option<Answered>,
}

#[derive(Clone, Copy, Debug)]
pub struct After {
    pub at: u32,
    pub number: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub entity: Entity,
    pub sits_in: Option<Entity>,
    pub rope: Option<OnARope>,
    pub stood: Stood,
}

impl Default for Off {
    fn default() -> Self {
        Self {
            by: DVec3::ZERO,
            turned: Quat::IDENTITY,
        }
    }
}

impl Answered {
    const fn first(after: After) -> Self {
        Self {
            after,
            evenly: EVEN_ANSWERS_UNTIL_WHAT_IS_SHOVED_LIES_AS_IT_WILL,
            waited: 0,
        }
    }

    fn followed_by(self, after: After) -> Self {
        let passed = Duration::from_millis(after.at.saturating_sub(self.after.at).into());
        let steps_passed = (passed.as_secs_f64() / STEP.as_secs_f64()).round();
        let steps_taken = after.number.saturating_sub(self.after.number);
        let waited = if self.tells_of_what_is_shoved() {
            0
        } else {
            self.waited
        };

        let next = Self {
            after,
            evenly: if steps_passed == f64::from(steps_taken) {
                self.evenly.saturating_add(1)
            } else {
                0
            },
            waited,
        };

        Self {
            waited: waited + u8::from(!next.tells_of_what_is_shoved()),
            ..next
        }
    }

    const fn tells_of_what_is_shoved(&self) -> bool {
        self.evenly >= EVEN_ANSWERS_UNTIL_WHAT_IS_SHOVED_LIES_AS_IT_WILL
            || self.waited >= MOST_ANSWERS_A_SHOVED_THING_WAITS_FOR
    }
}

fn angle_between(one: f32, other: f32) -> f32 {
    (one - other + 180.0).rem_euclid(360.0) - 180.0
}

fn turned_by(place: &Place, from: &Place, to: &Place) -> Place {
    Place {
        bearing: place.bearing + angle_between(to.bearing, from.bearing),
        pitch: place.pitch + angle_between(to.pitch, from.pitch),
        roll: place.roll + angle_between(to.roll, from.roll),
        scale: to.scale,
        ..place.clone()
    }
}

fn turn_of(place: &Place) -> Quat {
    Quat::from_mat3(&place.turned())
}

fn turn_of_what_stands(standing: &Standing) -> Quat {
    Quat::from_mat3(&(standing.turned * (1.0 / standing.scale()))).normalize()
}

fn degrees_of(turned: Quat) -> f32 {
    2.0 * turned.xyz().length().min(1.0).asin().to_degrees()
}

impl Kept {
    fn is_off(&self, stood: &Stood) -> bool {
        let far = DVec3::from(self.place.at).distance(DVec3::from(stood.place.at));
        let turned = [
            angle_between(self.place.bearing, stood.place.bearing),
            angle_between(self.place.pitch, stood.place.pitch),
            angle_between(self.place.roll, stood.place.roll),
        ];
        let walks_otherwise = self.walks.zip(stood.walks).is_some_and(|(kept, walks)| {
            kept.after.does() != walks.does
                || kept.after.goes().distance(walks.goes) > METRES_A_SECOND_THAT_ARE_THE_SAME
                || kept.is_low != stood.is_low
        });

        far > METRES_THAT_ARE_THE_SAME
            || turned
                .iter()
                .any(|angle| angle.abs() > DEGREES_THAT_ARE_THE_SAME)
            || walks_otherwise
    }

    fn goes_on_from(&mut self, underway: Underway) {
        self.place = underway.place.clone();
        self.goes = Some(underway);
    }
}

fn rests(moving: &Moving) -> bool {
    moving.velocity.length() < METRES_A_SECOND_AT_REST
        && moving.spin.length() < METRES_A_SECOND_AT_REST
}

fn goes_no_faster_or_slower(one: &Moving, other: &Moving) -> bool {
    one.velocity.distance(other.velocity) <= METRES_A_SECOND_OFF
        && one.spin.distance(other.spin) <= TURNS_A_SECOND_OFF
}

fn is_off_its_way(kept: &Underway, told: &Underway) -> bool {
    let far = DVec3::from(kept.place.at).distance(DVec3::from(told.place.at));
    let turned = degrees_of(turn_of(&kept.place) * turn_of(&told.place).inverse());

    if rests(&kept.moving) && rests(&told.moving) {
        return far > METRES_THAT_ARE_THE_SAME || turned > DEGREES_OFF_AT_REST;
    }

    far > METRES_OFF_WHILE_IT_GOES
        || turned > DEGREES_OFF_WHILE_IT_GOES
        || !goes_no_faster_or_slower(&kept.moving, &told.moving)
        || kept.driving.gear != told.driving.gear
}

impl Remembered {
    fn walks_on_as_told(&self, answer: &Answer) -> bool {
        let walked = self
            .things
            .get(&answer.entity)
            .is_some_and(|kept| kept.walks.is_some());

        walked && answer.stood.walks.is_some() && answer.sits_in.is_none()
    }

    fn who_shoves_and_what(&self, world: &World, answers: &[Answer]) -> EntityHashSet {
        let is_shoved = |entity: Entity| {
            let goes_loose = self
                .things
                .get(&entity)
                .is_some_and(|kept| kept.goes.is_some());

            goes_loose
                && !tied_to_as_it_went(world, entity, &self.things)
                    .iter()
                    .any(|one| is_driven(world, *one))
        };
        let shoved: EntityHashSet = answers
            .iter()
            .map(|answer| answer.entity)
            .filter(|entity| is_shoved(*entity))
            .collect();

        if shoved.is_empty() {
            return shoved;
        }

        let who_shoves = answers
            .iter()
            .filter(|answer| self.walks_on_as_told(answer))
            .map(|answer| answer.entity);

        shoved.into_iter().chain(who_shoves).collect()
    }

    fn where_loose_things_stood(&self) -> EntityHashMap<Place> {
        self.things
            .iter()
            .filter(|(_, kept)| kept.goes.is_some())
            .map(|(entity, kept)| (*entity, kept.place.clone()))
            .collect()
    }
}

impl Taken {
    pub fn forgets(world: &mut World) {
        world.insert_resource(Self::default());
    }

    pub fn is_eased_by(&self, entity: Entity) -> DVec3 {
        self.off.get(&entity).map_or(DVec3::ZERO, |off| off.by)
    }

    pub fn remembers(&mut self, step: &Stepped, things: EntityHashMap<Kept>) {
        self.remembered.push_back(Remembered {
            number: step.number,
            things,
            does: step.does,
            gets_in_or_out: step.gets.is_some(),
            lands: step.lands,
        });

        while self.remembered.len() > MOST_REMEMBERED {
            self.remembered.pop_front();
        }
    }

    pub fn is_answered(world: &mut World, after: After, answers: &[Answer]) {
        let mut taken = world.resource_mut::<Self>();
        let After { number, .. } = after;
        let answered = taken
            .answered_last
            .map_or_else(|| Answered::first(after), |last| last.followed_by(after));

        taken.answered_last = Some(answered);

        while taken
            .remembered
            .front()
            .is_some_and(|step| step.number < number)
        {
            taken.remembered.pop_front();
        }

        if taken
            .remembered
            .front()
            .is_none_or(|step| step.number != number)
        {
            return;
        }

        let mut remembered = mem::take(&mut taken.remembered);

        let waits = !answered.tells_of_what_is_shoved();
        let is_put_off = waits.then(|| remembered[0].who_shoves_and_what(world, answers));

        let (walks_on, others): (Vec<&Answer>, Vec<&Answer>) = answers
            .iter()
            .filter(|answer| {
                is_put_off
                    .as_ref()
                    .is_none_or(|put_off| !put_off.contains(&answer.entity))
            })
            .partition(|answer| remembered[0].walks_on_as_told(answer));

        as_long_as_a_step(world, |world| {
            for answer in others.into_iter().chain(walks_on) {
                if world.get::<Place>(answer.entity).is_some() {
                    is_put_right(world, answer, answers, &mut remembered);
                }
            }
        });

        world.resource_mut::<Self>().remembered = remembered;
    }
}

fn as_long_as_a_step(world: &mut World, does: impl FnOnce(&mut World)) {
    let passed = mem::replace(&mut world.resource_mut::<Clock>().passed, STEP);

    does(world);
    world.resource_mut::<Clock>().passed = passed;
}

fn is_put_right(
    world: &mut World,
    answer: &Answer,
    answers: &[Answer],
    remembered: &mut VecDeque<Remembered>,
) {
    let Answer {
        entity,
        sits_in,
        rope,
        stood,
    } = answer;
    let entity = *entity;
    let Some(kept) = remembered[0].things.get(&entity) else {
        return;
    };
    let was = standing(world, entity);

    if stood.walks.is_some() {
        let sat_elsewhere_since = remembered.iter().skip(1).any(|step| step.gets_in_or_out);
        let seat_is_known_here = stood.sits_in.is_some() == sits_in.is_some();

        if sat_elsewhere_since || !seat_is_known_here {
            return;
        }

        if kept.sits_in != *sits_in {
            is_seated_as_told(world, entity, (*sits_in, &stood.place), remembered);
            is_seen_from(world, entity, &was, METRES_A_WALK_IS_PUT_RIGHT_AT_ONCE);

            return;
        }
    }

    match (stood.underway(), &kept.goes) {
        (Some(told), Some(goes)) => {
            let train = tied_to_as_it_went(world, entity, &remembered[0].things);
            let is_any_off = is_off_its_way(goes, &told)
                || train.iter().any(|one| {
                    let goes = remembered[0]
                        .things
                        .get(one)
                        .and_then(|kept| kept.goes.as_ref());

                    goes.zip(told_of(answers, *one))
                        .is_some_and(|(goes, told)| is_off_its_way(goes, &told))
                });

            if is_any_off {
                all_are_put_right_on_their_way(world, &train, answers, remembered);
            }
        }

        (Some(_), None) | (None, Some(_)) => {}

        (None, None) => {
            if !kept.is_off(stood) {
                return;
            }

            if stood.walks.is_some() && kept.walks.is_some() {
                walks_again(world, entity, (stood, *rope), remembered);
            } else {
                is_shifted(world, entity, stood, remembered);
            }

            is_seen_from(world, entity, &was, METRES_A_WALK_IS_PUT_RIGHT_AT_ONCE);
        }
    }
}

fn told_of(answers: &[Answer], entity: Entity) -> Option<Underway> {
    answers
        .iter()
        .find(|answer| answer.entity == entity)?
        .stood
        .underway()
}

fn tied_to_as_it_went(world: &World, entity: Entity, things: &EntityHashMap<Kept>) -> Vec<Entity> {
    let mut train = tied_to(world, entity, |other| {
        things.get(&other).is_some_and(|kept| kept.goes.is_some())
    });

    train.sort_by_key(|one| driver_of(world, *one).is_none());
    train
}

fn all_are_put_right_on_their_way(
    world: &mut World,
    train: &[Entity],
    answers: &[Answer],
    remembered: &mut VecDeque<Remembered>,
) {
    let were: Vec<Option<Place>> = train
        .iter()
        .map(|one| world.get::<Place>(*one).cloned())
        .collect();
    let told: Vec<Underway> = train
        .iter()
        .filter_map(|one| {
            told_of(answers, *one).or_else(|| remembered[0].things.get(one)?.goes.clone())
        })
        .collect();

    let beside: Vec<Beside> = answers
        .iter()
        .filter(|other| !train.contains(&other.entity))
        .filter_map(|other| {
            let Underway { place, moving, .. } = other.stood.underway()?;

            Some(Beside {
                entity: other.entity,
                place,
                moving,
            })
        })
        .collect();

    let went_here = train
        .iter()
        .filter_map(|one| remembered[0].things.get(one)?.goes.as_ref());
    let goes = told
        .iter()
        .chain(went_here)
        .any(|underway| !rests(&underway.moving));
    let are_driven = goes
        && train.iter().any(|one| is_driven(world, *one))
        && are_driven_again(world, (train, &told), &beside, remembered);

    if !are_driven {
        for (one, told) in train.iter().zip(&told) {
            is_shifted_on_its_way(world, *one, told, remembered);
        }

        let now: Vec<(Entity, Underway)> = train
            .iter()
            .filter_map(|one| Some((*one, underway(world, *one)?)))
            .collect();

        all_go_on_as(world, &now);
    }

    for (one, was) in train.iter().zip(were) {
        if let Some(was) = was {
            let was = under(world, *one).with(&was);

            is_seen_from(world, *one, &was, METRES_WHAT_GOES_IS_PUT_RIGHT_AT_ONCE);
        }
    }
}

fn under(world: &World, entity: Entity) -> Standing {
    world
        .get::<ChildOf>(entity)
        .map_or_else(Standing::default, |above| standing(world, above.parent()))
}

pub fn is_seen_from(world: &mut World, entity: Entity, was: &Standing, at_once: f64) {
    let is = standing(world, entity);
    let turns = world.get::<Walker>(entity).is_none();
    let off = &mut world.resource_mut::<Taken>().off;

    let left = off.remove(&entity).unwrap_or_default();
    let by = left.by + (was.at - is.at);
    let turned = if turns {
        left.turned * turn_of_what_stands(was) * turn_of_what_stands(&is).inverse()
    } else {
        Quat::IDENTITY
    };

    if by.length() < at_once {
        off.insert(
            entity,
            Off {
                by,
                turned: turned.normalize(),
            },
        );
    }
}

fn is_seated_as_told(
    world: &mut World,
    person: Entity,
    (seat, place): (Option<Entity>, &Place),
    remembered: &mut VecDeque<Remembered>,
) {
    stands_up(world, person);

    if let Some(seat) = seat
        && !sits_down(world, person, seat)
    {
        return;
    }

    stands(world, person, place.clone(), None);

    for kept in remembered
        .iter_mut()
        .filter_map(|step| step.things.get_mut(&person))
    {
        kept.place = place.clone();
        kept.sits_in = seat;
        kept.walks = None;
    }
}

fn hands_since(
    world: &World,
    entity: Entity,
    remembered: &VecDeque<Remembered>,
) -> Option<Vec<Hands>> {
    let has_a_driver = driver_of(world, entity).is_some();

    remembered
        .iter()
        .skip(1)
        .map(|step| {
            let driving = step.things.get(&entity)?.goes.as_ref()?.driving;
            let shifts = match step.does {
                Does::Drives(levers) if has_a_driver => levers.hands().shifts,
                Does::Drives(_) | Does::Nothing | Does::Walks(_) | Does::Flies(_) => 0,
            };

            Some(Hands {
                throttle: driving.throttle,
                steer: driving.steer,
                handbrake: driving.handbrake,
                shifts,
            })
        })
        .collect()
}

fn are_driven_again(
    world: &mut World,
    (train, told): (&[Entity], &[Underway]),
    beside: &[Beside],
    remembered: &mut VecDeque<Remembered>,
) -> bool {
    let steps = remembered.len() - 1;
    let again: Option<Vec<Again>> = train
        .iter()
        .zip(told)
        .map(|(entity, told)| {
            Some(Again {
                entity: *entity,
                from: told.clone(),
                hands: hands_since(world, *entity, remembered)?,
            })
        })
        .collect();

    let Some(again) =
        again.filter(|again| again.len() == train.len() && steps <= MOST_STEPS_DRIVEN_AGAIN)
    else {
        return false;
    };

    let gone = drives_again(world, &again, beside);

    if gone.len() != steps {
        return false;
    }

    let [before, now] = match gone.as_slice() {
        [] => [told, told],
        [now] => [told, now.as_slice()],
        [.., before, now] => [before.as_slice(), now.as_slice()],
    };
    let now: Vec<(Entity, Underway)> = train.iter().copied().zip(now.iter().cloned()).collect();

    all_go_on_as(world, &now);

    for (entity, before) in train.iter().zip(before) {
        if let Some(mut between) = world.get_mut::<Between>(*entity) {
            between.before = before.place.clone();
        }
    }

    let from_the_first = std::iter::once(told).chain(gone.iter().map(Vec::as_slice));

    for (step, all) in remembered.iter_mut().zip(from_the_first) {
        for (entity, underway) in train.iter().zip(all) {
            if let Some(kept) = step.things.get_mut(entity) {
                kept.goes_on_from(underway.clone());
            }
        }
    }

    true
}

fn is_shifted_on_its_way(
    world: &mut World,
    entity: Entity,
    told: &Underway,
    remembered: &mut VecDeque<Remembered>,
) {
    let Some(first) = remembered[0]
        .things
        .get(&entity)
        .and_then(|kept| kept.goes.clone())
    else {
        return;
    };

    let by = DVec3::from(told.place.at) - DVec3::from(first.place.at);
    let turned = turn_of(&told.place) * turn_of(&first.place).inverse();
    let has_met_nothing_since = underway(world, entity)
        .is_some_and(|now| goes_no_faster_or_slower(&now.moving, &first.moving));
    let gains = if has_met_nothing_since {
        Moving {
            velocity: told.moving.velocity - first.moving.velocity,
            spin: told.moving.spin - first.moving.spin,
        }
    } else {
        Moving::default()
    };

    let moved = |place: &Place| {
        Place {
            at: (DVec3::from(place.at) + by).to_array(),
            ..place.clone()
        }
        .turned_to(Mat3::from_quat((turned * turn_of(place)).normalize()))
    };
    let shifted = |underway: &Underway| Underway {
        place: moved(&underway.place),
        moving: Moving {
            velocity: underway.moving.velocity + gains.velocity,
            spin: underway.moving.spin + gains.spin,
        },
        ..underway.clone()
    };

    for kept in remembered
        .iter_mut()
        .filter_map(|step| step.things.get_mut(&entity))
    {
        if let Some(underway) = kept.goes.as_ref().map(shifted) {
            kept.goes_on_from(underway);
        }
    }

    if let Some(now) = underway(world, entity) {
        let now = if rests(&told.moving) && rests(&now.moving) {
            Underway {
                place: moved(&now.place),
                moving: Moving::default(),
                ..now
            }
        } else {
            shifted(&now)
        };

        goes_on_as(world, entity, &now);
    }

    if let Some(mut between) = world.get_mut::<Between>(entity) {
        between.before = moved(&between.before);
    }
}

fn stands(world: &mut World, entity: Entity, place: Place, before: Option<Place>) {
    if let Some(mut between) = world.get_mut::<Between>(entity) {
        between.before = before.unwrap_or_else(|| place.clone());
    }

    if let Some(mut stands) = world.get_mut::<Place>(entity) {
        *stands = place;
    }
}

fn is_shifted(
    world: &mut World,
    entity: Entity,
    stood: &Stood,
    remembered: &mut VecDeque<Remembered>,
) {
    let Some(first) = remembered[0]
        .things
        .get(&entity)
        .map(|kept| kept.place.clone())
    else {
        return;
    };

    let by = DVec3::from(stood.place.at) - DVec3::from(first.at);
    let shifted = |place: &Place| Place {
        at: (DVec3::from(place.at) + by).to_array(),
        ..turned_by(place, &first, &stood.place)
    };

    for kept in remembered
        .iter_mut()
        .filter_map(|step| step.things.get_mut(&entity))
    {
        kept.place = shifted(&kept.place);
    }

    if let Some(place) = world.get::<Place>(entity).map(shifted) {
        let before = world
            .get::<Between>(entity)
            .map(|between| shifted(&between.before));

        stands(world, entity, place, before);
    }
}

fn walks_again(
    world: &mut World,
    entity: Entity,
    (stood, rope): (&Stood, Option<OnARope>),
    remembered: &mut VecDeque<Remembered>,
) {
    let mut first = None;
    let mut before = None;

    let (now, crouches_now) = (
        world.get::<Walking>(entity).copied().unwrap_or_default(),
        world
            .get::<Walker>(entity)
            .is_some_and(|walker| walker.crouches),
    );

    for (index, step) in remembered.iter_mut().enumerate() {
        let loose_things_stood = step.where_loose_things_stood();

        let Some(kept) = step.things.get_mut(&entity) else {
            continue;
        };
        let Some(walk) = &mut kept.walks else {
            continue;
        };

        if index == 0 {
            let walks = stood.walks.unwrap_or(Gone {
                does: Doing::OnFoot,
                goes: DVec3::ZERO,
                wall: None,
                rope: None,
            });

            first = Some(kept.place.clone());
            walk.after = walk
                .after
                .put_right(walks.does, walks.goes)
                .put_right_on(rope);
            walk.is_low = stood.is_low;
            kept.place = stood.place.clone();

            if let Some(mut walking) = world.get_mut::<Walking>(entity) {
                *walking = walk.after;
            }

            if let Some(mut walker) = world.get_mut::<Walker>(entity) {
                walker.is_low = stood.is_low;
            }

            stands(world, entity, stood.place.clone(), None);

            continue;
        }

        let stood_before = world.get::<Place>(entity).cloned();

        if let Some(lands) = step.lands
            && let Some(mut place) = world.get_mut::<Place>(entity)
        {
            place.at = lands.to_array();
        }

        if let Some(mut walking) = world.get_mut::<Walking>(entity) {
            let wanted = walk.before.wanted;
            let leaps = walk.before.leaps;

            *walking = walking.steeped_as(&walk.before);
            walking.wanted = wanted;
            walking.leaps = leaps;
        }

        if let Some(mut walker) = world.get_mut::<Walker>(entity) {
            walker.crouches = walk.crouches;
        }

        walks_over_again(world, entity, &loose_things_stood);

        if let (Some(place), Some(walking)) = (
            world.get::<Place>(entity).cloned(),
            world.get::<Walking>(entity).copied(),
        ) {
            let turned = first.as_ref().map_or_else(
                || place.clone(),
                |first| turned_by(&kept.place, first, &stood.place),
            );

            kept.place = Place {
                at: place.at,
                ..turned
            };
            walk.after = walking;
            walk.is_low = world
                .get::<Walker>(entity)
                .is_some_and(|walker| walker.is_low);
            before = stood_before;
            stands(world, entity, kept.place.clone(), None);
        }
    }

    if let Some(place) = world.get::<Place>(entity).cloned() {
        let before = before.map(|before| Place {
            at: before.at,
            ..place.clone()
        });

        stands(world, entity, place, before);
    }

    if let Some(mut walking) = world.get_mut::<Walking>(entity) {
        walking.wanted = now.wanted;
        walking.leaps = now.leaps;
    }

    if let Some(mut walker) = world.get_mut::<Walker>(entity)
        && walker.crouches != crouches_now
    {
        walker.crouches = crouches_now;
    }
}

pub fn who_is_put_right_stands_again(world: &mut World) {
    let passed = world.resource::<Clock>().passed_outside.as_secs_f64();
    let left = (-passed / SECONDS_TO_BE_PUT_RIGHT_OVER).exp();
    let mut taken = world.resource_mut::<Taken>();

    if taken.off.is_empty() {
        return;
    }

    let mut touched = Vec::new();

    taken.off.retain(|entity, off| {
        off.by *= left;
        off.turned = Quat::IDENTITY.slerp(off.turned, left as f32);
        touched.push(*entity);

        off.by.length() > METRES_NOT_SEEN || degrees_of(off.turned) > DEGREES_NOT_SEEN
    });

    for entity in touched {
        if let Some(mut place) = world.get_mut::<Place>(entity) {
            place.set_changed();
        }
    }
}

pub fn who_is_put_right_is_eased(world: &mut World) {
    let all = world.resource::<Taken>().off.clone();

    for (entity, off) in all {
        let Some(about) = world.get::<Standing>(entity).map(|standing| standing.at) else {
            continue;
        };
        let turned = Mat3::from_quat(off.turned);
        let mut left = vec![entity];

        while let Some(entity) = left.pop() {
            if let Some(mut standing) = world.get_mut::<Standing>(entity) {
                standing.at = about + turned.as_dmat3() * (standing.at - about) + off.by;
                standing.turned = turned * standing.turned;
            }

            left.extend(world.get::<Children>(entity).into_iter().flatten());
        }
    }
}
