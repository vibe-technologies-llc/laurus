use std::collections::{BTreeMap, VecDeque};

use bevy_ecs::{
    change_detection::DetectChangesMut,
    entity::{Entity, EntityHashMap, EntityHashSet},
    hierarchy::{ChildOf, Children},
    query::{Changed, With},
    resource::Resource,
    world::World,
};
use glam::{DVec3, Vec3};
use laurus_input::{Input, Player, asked_between};
use laurus_physics::{Doing, Limp, Seating, WalkedApart, Walker, Walking, walks_alone};
use laurus_scene::{Between, Clock, Packs, Place, Standing, Unpacked, View};
use laurus_script::{Hook, Said, any_script_answers, scripts_answer};

use crate::{
    game::Asked,
    net::{
        Net,
        input::{Holds, Stepped, Wish},
        moves::{Garbled, Gone, doing_read, doing_told, flag},
    },
    person::{Person, speed_of_a_leap},
    ragdolls::a_person_rises,
    regions::where_it_truly_is,
};

const STEPS_A_THING_IS_LED_AFTER_IT_WAS_TOUCHED: u32 = 120;
const MOST_REMEMBERED: usize = 180;
const MOST_LED: usize = 256;
const SLACK_OF_A_PACE: f32 = 1.01;
const METRES_THAT_ARE_THE_SAME: f64 = 1e-3;
const METRES_A_SECOND_THAT_ARE_THE_SAME: f64 = 1e-2;
const DEGREES_THAT_ARE_THE_SAME: f32 = 0.02;
const METRES_PUT_RIGHT_AT_ONCE: f64 = 2.0;
const SECONDS_TO_BE_PUT_RIGHT_OVER: f64 = 0.1;
const METRES_NOT_SEEN: f64 = 5e-4;

const WALKS: u8 = 1;
const IS_LOW: u8 = 1 << 1;
const FARTHEST: f64 = 1.0e7;
const FASTEST: f32 = 1.0e4;

pub type StepsOfEach = Vec<(Player, Vec<Stepped>)>;

#[derive(Debug, Default)]
struct ByOne {
    before: Option<Holds>,
    touched: EntityHashMap<u32>,
}

#[derive(Clone, Debug)]
struct Kept {
    place: Place,
    walks: Option<KeptWalk>,
}

#[derive(Clone, Copy, Debug)]
struct KeptWalk {
    before: Walking,
    after: Walking,
    crouches: bool,
    is_low: bool,
}

#[derive(Debug)]
struct Remembered {
    number: u32,
    things: EntityHashMap<Kept>,
}

#[derive(Debug, Default, Resource)]
pub struct Led {
    pub steps: StepsOfEach,
    pub own: Option<Player>,
    by: BTreeMap<Player, ByOne>,
    remembered: VecDeque<Remembered>,
    put_right_by: EntityHashMap<DVec3>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stood {
    pub number: u32,
    pub place: Place,
    pub walks: Option<Gone>,
    pub is_low: bool,
}

pub fn person_of(world: &mut World, player: Player) -> Option<Entity> {
    let mut people = world.query_filtered::<(Entity, &Person), With<Walker>>();

    people
        .iter(world)
        .filter(|(_, person)| person.player == u32::from(player.number()))
        .map(|(entity, _)| entity)
        .min_by_key(|entity| entity.index_u32())
}

pub fn eyes_of(world: &World, person: Entity) -> Option<Entity> {
    let mut left = vec![person];

    while let Some(entity) = left.pop() {
        if world.get::<View>(entity).is_some() {
            return Some(entity);
        }

        left.extend(world.get::<Children>(entity).into_iter().flatten());
    }

    None
}

pub fn walks_by_themselves(world: &World, person: Entity) -> bool {
    let sits = world
        .get::<ChildOf>(person)
        .is_some_and(|above| world.get::<Seating>(above.parent()).is_some());

    !sits && world.get::<Limp>(person).is_none()
}

fn turns_the_eyes(world: &mut World, person: Entity, wish: &Wish) {
    if let Some([bearing, pitch]) = wish.looks()
        && let Some(eyes) = eyes_of(world, person)
        && let Some(mut place) = world.get_mut::<Place>(eyes)
        && [place.bearing, place.pitch] != [bearing, pitch]
    {
        place.bearing = bearing;
        place.pitch = pitch;
    }
}

fn fastest(person: &Person, walker: &Walker) -> f32 {
    if walker.is_low {
        person.pace * person.creep
    } else {
        person.pace * person.hurry
    }
}

fn wishes(world: &mut World, figure: Entity, wish: Option<&Wish>) {
    let entity = world.entity(figure);
    let (Some(person), Some(walker)) = (entity.get::<Person>(), entity.get::<Walker>()) else {
        return;
    };

    let wish = wish.copied().unwrap_or_default();
    let wanted = wish
        .wanted()
        .clamp_length_max(fastest(person, walker) * SLACK_OF_A_PACE);
    let leaps = wish
        .leaps()
        .min(speed_of_a_leap(person.leap, walker) * SLACK_OF_A_PACE);
    let crouches_anew = walker.crouches != wish.crouches;

    if let Some(mut walking) = world.get_mut::<Walking>(figure) {
        walking.wanted = wanted;
        walking.leaps = leaps;
    }

    if crouches_anew && let Some(mut walker) = world.get_mut::<Walker>(figure) {
        walker.crouches = wish.crouches;
    }
}

fn moved_by(world: &mut World, moves: impl FnOnce(&mut World)) -> EntityHashSet {
    let since = world.change_tick();

    world.increment_change_tick();
    moves(world);

    world.last_change_tick_scope(since, |world| {
        let mut moved = EntityHashSet::new();
        let mut placed = world.query_filtered::<Entity, Changed<Place>>();
        let mut walked = world.query_filtered::<Entity, (Changed<Walking>, With<Walker>)>();

        moved.extend(placed.iter(world));
        moved.extend(walked.iter(world));
        moved
    })
}

pub fn a_script_leads(world: &mut World, player: Player, asks: Input) {
    let seconds = world.resource::<Clock>().passed.as_secs_f64();
    let asked = Input::of_one_alone(player, asks);
    let of_everyone = std::mem::replace(&mut world.resource_mut::<Asked>().0, asked);

    scripts_answer(
        world,
        Hook::Leads,
        &[Said::Count(player.number().into()), Said::Number(seconds)],
    );

    world.resource_mut::<Asked>().0 = of_everyone;
}

pub fn scripts_lead_who_plays_here(world: &mut World) {
    if world.resource::<Led>().own.is_some() || !any_script_answers(world, Hook::Leads) {
        return;
    }

    let led = world.resource::<Led>();
    let asked = &world.resource::<Asked>().0;

    let here: Vec<(Player, Input)> = asked
        .players()
        .into_iter()
        .filter(|player| led.steps.iter().all(|(afar, _)| afar != player))
        .map(|player| (player, asked.of(player).clone()))
        .collect();

    for (player, asks) in here {
        a_script_leads(world, player, asks);
    }
}

impl ByOne {
    fn takes(&mut self, world: &mut World, player: Player, step: &Stepped) -> Vec<Entity> {
        let person = person_of(world, player);
        let figure = person.filter(|person| walks_by_themselves(world, *person));

        if let (Some(person), Some(wish)) = (person, &step.walks) {
            turns_the_eyes(world, person, wish);
        }

        if let Some(figure) = figure {
            wishes(world, figure, step.walks.as_ref());
        }

        let asks_to_rise = step.walks.is_some_and(|wish| wish.leaps() > 0.0);

        if asks_to_rise
            && let Some(person) = person
            && world.get::<Limp>(person).is_some()
            && world.resource::<Led>().own.is_none()
        {
            a_person_rises(world, person);
        }

        if any_script_answers(world, Hook::Leads) {
            let asks = asked_between(self.before.as_ref().unwrap_or(&step.holds), &step.holds);
            let eyes = person.and_then(|person| eyes_of(world, person));
            let moved = moved_by(world, |world| a_script_leads(world, player, asks));

            for entity in moved {
                if Some(entity) != eyes && self.touched.len() < MOST_LED {
                    self.touched.insert(entity, step.number);
                }
            }
        }

        self.before = Some(step.holds.clone());

        if let Some(figure) = figure {
            self.touched.insert(figure, step.number);
        } else if let Some(person) = person {
            self.touched.remove(&person);
            walks_with_the_others(world, person);
        }

        let let_go: Vec<Entity> = self
            .touched
            .iter()
            .filter(|(entity, touched)| {
                step.number.saturating_sub(**touched) > STEPS_A_THING_IS_LED_AFTER_IT_WAS_TOUCHED
                    || world.get::<Place>(**entity).is_none()
            })
            .map(|(entity, _)| *entity)
            .collect();

        for entity in let_go {
            self.touched.remove(&entity);
            walks_with_the_others(world, entity);
        }

        self.touched.keys().copied().collect()
    }
}

fn walks_with_the_others(world: &mut World, entity: Entity) {
    let is_told_here = world.resource::<Led>().own.is_some();

    if !is_told_here && let Ok(mut entity) = world.get_entity_mut(entity) {
        entity.remove::<WalkedApart>();
    }
}

fn is_walked(world: &mut World, entity: Entity) -> Option<KeptWalk> {
    if world.get::<WalkedApart>(entity).is_none() {
        world.get::<Walker>(entity)?;
        world.entity_mut(entity).insert(WalkedApart);
    }

    let before = *world.get::<Walking>(entity)?;
    let crouches = world.get::<Walker>(entity)?.crouches;

    walks_alone(world, entity);

    Some(KeptWalk {
        before,
        after: *world.get::<Walking>(entity)?,
        crouches,
        is_low: world.get::<Walker>(entity)?.is_low,
    })
}

fn in_order(entities: impl IntoIterator<Item = Entity>) -> Vec<Entity> {
    let mut entities: Vec<Entity> = entities.into_iter().collect();

    entities.sort_by_key(|entity| entity.index_u32());
    entities
}

pub fn who_plays_here_wishes(world: &mut World) {
    let Some(own) = world.resource::<Led>().own else {
        return;
    };
    let Some(person) = person_of(world, own) else {
        return;
    };

    let looks = eyes_of(world, person)
        .and_then(|eyes| world.get::<Place>(eyes))
        .map(|place| [place.bearing, place.pitch]);
    let entity = world.entity(person);
    let (Some(walking), Some(walker)) = (entity.get::<Walking>(), entity.get::<Walker>()) else {
        return;
    };

    let wish = Wish::of(walking.wanted, walking.leaps, walker.crouches, looks);
    let mut led = world.resource_mut::<Led>();

    let Some(step) = led
        .steps
        .iter_mut()
        .find(|(player, _)| *player == own)
        .and_then(|(_, steps)| steps.last_mut())
    else {
        return;
    };

    step.walks = Some(wish);

    let number = step.number;

    if let Some(mut net) = world.get_resource_mut::<Net>() {
        net.wished(number, wish);
    }
}

pub fn who_is_led_goes(world: &mut World) {
    let mut led = world.resource_mut::<Led>();

    if led.steps.is_empty() && led.by.is_empty() {
        return;
    }

    let steps = std::mem::take(&mut led.steps);
    let is_own = led.own;

    let gone: Vec<Player> = led
        .by
        .keys()
        .filter(|player| steps.iter().all(|(plays, _)| plays != *player))
        .copied()
        .collect();

    for player in gone {
        lets_go(world, player);
    }

    for (player, steps) in &steps {
        for step in steps {
            let mut by = world
                .resource_mut::<Led>()
                .by
                .remove(player)
                .unwrap_or_default();

            let touched = by.takes(world, *player, step);
            let things: EntityHashMap<Kept> = in_order(touched)
                .into_iter()
                .filter_map(|entity| {
                    let walks = is_walked(world, entity);

                    Some((
                        entity,
                        Kept {
                            place: world.get::<Place>(entity)?.clone(),
                            walks,
                        },
                    ))
                })
                .collect();
            let mut led = world.resource_mut::<Led>();

            led.by.insert(*player, by);

            if is_own == Some(*player) {
                led.remembered.push_back(Remembered {
                    number: step.number,
                    things,
                });

                if led.remembered.len() > MOST_REMEMBERED {
                    led.remembered.pop_front();
                }
            }
        }

        world.resource_mut::<Led>().by.entry(*player).or_default();
    }

    world.resource_mut::<Led>().steps = steps;
}

fn lets_go(world: &mut World, player: Player) {
    let Some(by) = world.resource_mut::<Led>().by.remove(&player) else {
        return;
    };

    for entity in in_order(by.touched.into_keys()) {
        if let Some(mut walking) = world.get_mut::<Walking>(entity) {
            walking.wanted = Vec3::ZERO;
        }

        walks_with_the_others(world, entity);
    }
}

impl Led {
    pub fn is_let_go(world: &mut World) {
        let players: Vec<Player> = world.resource::<Self>().by.keys().copied().collect();

        for player in players {
            lets_go(world, player);
        }

        *world.resource_mut::<Self>() = Self::default();
    }

    pub fn things_of(&self, player: Player) -> Vec<Entity> {
        self.by
            .get(&player)
            .map(|by| in_order(by.touched.keys().copied()))
            .unwrap_or_default()
    }

    pub fn is_put_right(world: &mut World, number: u32, stood: &[(Entity, Stood)]) {
        let mut led = world.resource_mut::<Self>();

        while led
            .remembered
            .front()
            .is_some_and(|step| step.number < number)
        {
            led.remembered.pop_front();
        }

        if led
            .remembered
            .front()
            .is_none_or(|step| step.number != number)
        {
            return;
        }

        let mut remembered = std::mem::take(&mut led.remembered);

        for (entity, stood) in stood {
            let is_off = remembered[0]
                .things
                .get(entity)
                .is_some_and(|kept| kept.is_off(stood));

            if !is_off || world.get::<Place>(*entity).is_none() {
                continue;
            }

            let was_at = where_it_truly_is(world, *entity);

            if stood.walks.is_some() && world.get::<Walking>(*entity).is_some() {
                walks_again(world, *entity, stood, &mut remembered);
            } else {
                is_shifted(world, *entity, stood, &mut remembered);
            }

            let is_at = where_it_truly_is(world, *entity);
            let put_right_by = &mut world.resource_mut::<Self>().put_right_by;

            let by = put_right_by.remove(entity).unwrap_or_default() + (was_at - is_at);

            if by.length() < METRES_PUT_RIGHT_AT_ONCE {
                put_right_by.insert(*entity, by);
            }
        }

        world.resource_mut::<Self>().remembered = remembered;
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

        walks_alone(world, entity);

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
    let mut led = world.resource_mut::<Led>();

    if led.put_right_by.is_empty() {
        return;
    }

    let mut touched = Vec::new();

    led.put_right_by.retain(|entity, by| {
        *by *= left;
        touched.push(*entity);

        by.length() > METRES_NOT_SEEN
    });

    for entity in touched {
        if let Some(mut place) = world.get_mut::<Place>(entity) {
            place.set_changed();
        }
    }
}

pub fn who_is_put_right_is_eased(world: &mut World) {
    let put_right_by = world.resource::<Led>().put_right_by.clone();

    for (entity, by) in put_right_by {
        let mut left = vec![entity];

        while let Some(entity) = left.pop() {
            if let Some(mut standing) = world.get_mut::<Standing>(entity) {
                standing.at += by;
            }

            left.extend(world.get::<Children>(entity).into_iter().flatten());
        }
    }
}

impl Stood {
    pub fn of(world: &World, number: u32, entity: Entity) -> Option<Self> {
        Some(Self {
            number,
            place: world.get::<Place>(entity)?.clone(),
            walks: world.get::<Walking>(entity).map(|walking| Gone {
                does: walking.does(),
                goes: walking.goes(),
            }),
            is_low: world
                .get::<Walker>(entity)
                .is_some_and(|walker| walker.is_low),
        })
    }

    fn packed(&self, into: &mut Vec<u8>) {
        into.pack_count(self.number.into());
        into.push(flag(WALKS, self.walks.is_some()) | flag(IS_LOW, self.is_low));

        for along in self.place.at {
            into.extend_from_slice(&along.to_le_bytes());
        }

        let Place {
            bearing,
            pitch,
            roll,
            scale,
            ..
        } = self.place;

        for part in [bearing, pitch, roll, scale] {
            into.extend_from_slice(&part.to_le_bytes());
        }

        if let Some(Gone { does, goes }) = self.walks {
            into.push(doing_told(does));

            for along in goes.as_vec3().to_array() {
                into.extend_from_slice(&along.to_le_bytes());
            }
        }
    }

    fn unpacked(bytes: &mut Unpacked<'_>) -> Result<Self, Garbled> {
        let number = bytes.small_count()?;
        let flags = bytes.byte()?;

        if flags & !(WALKS | IS_LOW) != 0 {
            return Err(Garbled::Flags(flags));
        }

        let mut place = Place::default();

        for along in &mut place.at {
            *along = bytes.double()?;

            if along.abs() > FARTHEST {
                return Err(Garbled::TooFar);
            }
        }

        for part in [
            &mut place.bearing,
            &mut place.pitch,
            &mut place.roll,
            &mut place.scale,
        ] {
            *part = bytes.single()?;
        }

        if !(f32::MIN_POSITIVE..=FARTHEST as f32).contains(&place.scale) {
            return Err(Garbled::TooFar);
        }

        let walks = if flags & WALKS == 0 {
            None
        } else {
            let does = doing_read(bytes.byte()?)?;
            let mut goes = [0.0; 3];

            for along in &mut goes {
                let single = bytes.single()?;

                if single.abs() > FASTEST {
                    return Err(Garbled::TooFar);
                }

                *along = f64::from(single);
            }

            Some(Gone {
                does,
                goes: DVec3::from(goes),
            })
        };

        Ok(Self {
            number,
            place,
            walks,
            is_low: flags & IS_LOW != 0,
        })
    }
}

pub fn stood_written(after: u32, all: &[Stood], room: usize) -> Vec<u8> {
    let mut bytes = Vec::new();

    bytes.pack_count(after.into());

    for one in all {
        let before = bytes.len();

        one.packed(&mut bytes);

        if bytes.len() > room {
            bytes.truncate(before);

            break;
        }
    }

    bytes
}

pub fn stood_read(bytes: &[u8]) -> Result<(u32, Vec<Stood>), Garbled> {
    let mut bytes = Unpacked(bytes);
    let mut all = Vec::new();

    let after = bytes.small_count()?;

    while !bytes.is_over() {
        all.push(Stood::unpacked(&mut bytes)?);
    }

    Ok((after, all))
}
