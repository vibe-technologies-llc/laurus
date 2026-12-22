use std::collections::VecDeque;

use bevy_ecs::{
    change_detection::DetectChangesMut,
    entity::{Entity, EntityHashMap},
    hierarchy::Children,
    resource::Resource,
    world::World,
};
use glam::{DVec3, Mat3, Quat};
use laurus_physics::{
    Beside, Doing, Hands, Moving, Underway, Walker, Walking, drives_again, goes_on_as, is_driven,
    underway, walks_over_again,
};
use laurus_scene::{Between, Clock, Place, Standing};

use crate::{
    driving::{sits_down, standing, stands_up},
    net::{
        input::{Does, Stepped},
        moves::Gone,
        stood::Stood,
    },
};

const MOST_REMEMBERED: usize = 180;
const MOST_STEPS_DRIVEN_AGAIN: usize = 40;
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

#[derive(Debug, Default, Resource)]
pub struct Taken {
    remembered: VecDeque<Remembered>,
    off: EntityHashMap<Off>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub entity: Entity,
    pub sits_in: Option<Entity>,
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

fn is_off_its_way(kept: &Underway, told: &Underway) -> bool {
    let far = DVec3::from(kept.place.at).distance(DVec3::from(told.place.at));
    let turned = degrees_of(turn_of(&kept.place) * turn_of(&told.place).inverse());

    if rests(&kept.moving) && rests(&told.moving) {
        return far > METRES_THAT_ARE_THE_SAME || turned > DEGREES_OFF_AT_REST;
    }

    far > METRES_OFF_WHILE_IT_GOES
        || turned > DEGREES_OFF_WHILE_IT_GOES
        || kept.moving.velocity.distance(told.moving.velocity) > METRES_A_SECOND_OFF
        || kept.moving.spin.distance(told.moving.spin) > TURNS_A_SECOND_OFF
        || kept.driving.gear != told.driving.gear
}

impl Taken {
    pub fn forgets(world: &mut World) {
        world.insert_resource(Self::default());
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

    pub fn is_answered(world: &mut World, number: u32, answers: &[Answer]) {
        let mut taken = world.resource_mut::<Self>();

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

        let mut remembered = std::mem::take(&mut taken.remembered);

        for answer in answers {
            if world.get::<Place>(answer.entity).is_some() {
                is_put_right(world, answer, answers, &mut remembered);
            }
        }

        world.resource_mut::<Self>().remembered = remembered;
    }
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
            if !is_off_its_way(goes, &told) {
                return;
            }

            let beside: Vec<Beside> = answers
                .iter()
                .filter(|other| other.entity != entity)
                .filter_map(|other| {
                    let Underway { place, moving, .. } = other.stood.underway()?;

                    Some(Beside {
                        entity: other.entity,
                        place,
                        moving,
                    })
                })
                .collect();
            let is_driven = is_driven(world, entity)
                && !rests(&told.moving)
                && is_driven_again(world, entity, &told, &beside, remembered);

            if !is_driven {
                is_shifted_on_its_way(world, entity, &told, remembered);
            }

            is_seen_from(world, entity, &was, METRES_WHAT_GOES_IS_PUT_RIGHT_AT_ONCE);
        }

        (Some(_), None) | (None, Some(_)) => {}

        (None, None) => {
            if !kept.is_off(stood) {
                return;
            }

            if stood.walks.is_some() && kept.walks.is_some() {
                walks_again(world, entity, stood, remembered);
            } else {
                is_shifted(world, entity, stood, remembered);
            }

            is_seen_from(world, entity, &was, METRES_A_WALK_IS_PUT_RIGHT_AT_ONCE);
        }
    }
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

fn is_driven_again(
    world: &mut World,
    entity: Entity,
    told: &Underway,
    beside: &[Beside],
    remembered: &mut VecDeque<Remembered>,
) -> bool {
    let hands: Vec<Hands> = remembered
        .iter()
        .skip(1)
        .filter_map(|step| {
            let driving = step.things.get(&entity)?.goes.as_ref()?.driving;
            let shifts = match step.does {
                Does::Drives(levers) => levers.hands().shifts,
                Does::Nothing | Does::Walks(_) | Does::Flies(_) => 0,
            };

            Some(Hands {
                throttle: driving.throttle,
                steer: driving.steer,
                handbrake: driving.handbrake,
                shifts,
            })
        })
        .collect();

    if hands.len() > MOST_STEPS_DRIVEN_AGAIN {
        return false;
    }

    let gone = drives_again(world, entity, told, &hands, beside);

    if gone.len() != hands.len() {
        return false;
    }

    let [before, now] = match gone.as_slice() {
        [] => [told, told],
        [now] => [told, now],
        [.., before, now] => [before, now],
    };

    goes_on_as(world, entity, now);

    if let Some(mut between) = world.get_mut::<Between>(entity) {
        between.before = before.place.clone();
    }

    let again = std::iter::once(told.clone()).chain(gone);
    let kept = remembered
        .iter_mut()
        .filter_map(|step| step.things.get_mut(&entity))
        .filter(|kept| kept.goes.is_some());

    for (kept, underway) in kept.zip(again) {
        kept.goes_on_from(underway);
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
    let faster = told.moving.velocity - first.moving.velocity;
    let spins_faster = told.moving.spin - first.moving.spin;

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
            velocity: underway.moving.velocity + faster,
            spin: underway.moving.spin + spins_faster,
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

    if let Some(place) = world.get::<Place>(entity).map(&shifted) {
        let before = world
            .get::<Between>(entity)
            .map(|between| shifted(&between.before));

        stands(world, entity, place, before);
    }
}

fn walks_again(
    world: &mut World,
    entity: Entity,
    stood: &Stood,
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
            });

            first = Some(kept.place.clone());
            walk.after = walk.after.put_right(walks.does, walks.goes);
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

        walks_over_again(world, entity);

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
