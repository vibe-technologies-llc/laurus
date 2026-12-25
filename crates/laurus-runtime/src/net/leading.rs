use std::collections::BTreeMap;

use bevy_ecs::{
    entity::{Entity, EntityHashMap, EntityHashSet},
    hierarchy::{ChildOf, Children},
    query::{Changed, With},
    resource::Resource,
    world::World,
};
use glam::{DVec3, Vec3};
use laurus_input::{Input, Player, asked_between};
use laurus_physics::{
    Body, Driving, Hands, Limp, Seating, WalkedApart, Walker, Walking, bodies_about, is_driven,
    rests, tied_to, underway, walks_alone,
};
use laurus_scene::{Clock, EvenAtRest, Place, View, is_out_of_play};
use laurus_script::{Hook, Said, any_script_answers, scripts_answer};

use crate::{
    cutscenes::Rollings,
    driving::{driver_of, hands_of, seat_of, vehicle_driven_by},
    game::{Asked, Bound, Seat},
    net::{
        Net,
        following::ToldLoose,
        input::{Does, Flight, Gets, Holds, Levers, Looks, Stepped, Wish},
        riding::who_is_left_is_set_down,
        righting::{Kept, KeptWalk, Taken},
    },
    person::{Person, speed_of_a_leap},
    ragdolls::a_person_rises,
    regions::from_where_one_looks,
    walk::FLYING,
};

const STEPS_A_THING_IS_LED_AFTER_IT_WAS_TOUCHED: u32 = 120;
const MOST_LED: usize = 256;
pub const MOST_SHOVED: usize = 16;
const MOST_TOWED: usize = 16;
const METRES_A_THING_IS_SHOVED_WITHIN: f64 = 0.35;
const SLACK_OF_A_PACE: f32 = 1.01;

pub type StepsOfEach = Vec<(Player, Vec<Stepped>)>;

#[derive(Debug, Default)]
struct ByOne {
    before: Option<Holds>,
    touched: EntityHashMap<u32>,
    flies: Option<DVec3>,
    stands: Option<Entity>,
}

#[derive(Debug, Default, Resource)]
pub struct Led {
    pub steps: StepsOfEach,
    pub own: Option<Player>,
    pub gets: Option<Gets>,
    pub lands: Option<DVec3>,
    by: BTreeMap<Player, ByOne>,
}

pub fn person_of(world: &mut World, player: Player) -> Option<Entity> {
    let mut people = world.query_filtered::<(Entity, &Person), (With<Walker>, EvenAtRest)>();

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

    !sits && world.get::<Limp>(person).is_none() && !is_out_of_play(world, person)
}

fn turns_the_eyes(world: &mut World, person: Entity, does: &Does) {
    if let Some([bearing, pitch]) = does.looks()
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

fn may_be_shoved(world: &World, entity: Entity, by: Option<Entity>) -> bool {
    let goes_loose = world.get::<ToldLoose>(entity).is_some()
        || world.get::<Body>(entity).is_some_and(|body| !body.is_led());

    goes_loose
        && !is_out_of_play(world, entity)
        && world.get::<Walker>(entity).is_none()
        && driver_of(world, entity).is_none_or(|driver| Some(driver) == by)
}

pub fn driven_and_towed_by(world: &World, person: Entity) -> Vec<Entity> {
    let mut train = vehicle_driven_by(world, person).map_or_else(Vec::new, |vehicle| {
        tied_to(world, vehicle, |entity| {
            may_be_shoved(world, entity, Some(person))
        })
    });

    train.truncate(1 + MOST_TOWED);
    train
}

impl ByOne {
    fn lands(&mut self, world: &mut World, figure: Option<Entity>, step: &Stepped) {
        let flew = self.flies.is_some();
        let may_fly = world.resource::<Bound>().0.context(FLYING).is_some();

        self.flies = match step.does {
            Does::Flies(flight) if may_fly => Some(flight.looks_from()),
            Does::Nothing | Does::Walks(_) | Does::Drives(_) | Does::Flies(_) => None,
        };

        if (flew || may_fly)
            && let (Some(figure), Some(lands)) = (figure, step.lands)
            && let Some(mut place) = world.get_mut::<Place>(figure)
            && place.at != lands.to_array()
        {
            place.at = lands.to_array();
        }
    }

    fn shoves(&mut self, world: &World, person: Option<Entity>, by: &[Entity], number: u32) {
        let already: Vec<Entity> = in_order(self.touched.keys().copied())
            .into_iter()
            .filter(|entity| may_be_shoved(world, *entity, person))
            .collect();

        let from: Vec<Entity> = by
            .iter()
            .chain(already.iter().filter(|entity| !rests(world, **entity)))
            .copied()
            .collect();
        let met: Vec<Entity> = bodies_about(world, &from, METRES_A_THING_IS_SHOVED_WITHIN)
            .into_iter()
            .filter(|met| may_be_shoved(world, *met, person))
            .collect();
        let mut room = MOST_SHOVED.saturating_sub(already.len());

        for met in &met {
            self.is_shoved(*met, number, &mut room);
        }

        for met in met {
            if !self.touched.contains_key(&met) {
                continue;
            }

            let tied = tied_to(world, met, |tied| may_be_shoved(world, tied, person));

            for tied in tied {
                self.is_shoved(tied, number, &mut room);
            }
        }
    }

    fn is_shoved(&mut self, entity: Entity, number: u32, room: &mut usize) {
        if let Some(touched) = self.touched.get_mut(&entity) {
            *touched = number;
        } else if *room > 0 {
            *room -= 1;
            self.touched.insert(entity, number);
        }
    }

    fn takes(&mut self, world: &mut World, player: Player, step: &Stepped) -> Vec<Entity> {
        let person = person_of(world, player);

        self.stands = person;

        let figure = person.filter(|person| walks_by_themselves(world, *person));
        let drives = person.map_or_else(Vec::new, |person| driven_and_towed_by(world, person));

        if let Some(person) = person {
            turns_the_eyes(world, person, &step.does);
        }

        self.lands(world, figure, step);

        if let Some(figure) = figure {
            wishes(world, figure, step.does.walks());
        }

        let asks_to_rise = step.does.walks().is_some_and(|wish| wish.leaps() > 0.0);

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

        let moves_by_themselves: Vec<Entity> = figure.into_iter().chain(drives).collect();

        self.shoves(world, person, &moves_by_themselves, step.number);

        for entity in moves_by_themselves {
            self.touched.insert(entity, step.number);
        }

        if let Some(person) = person {
            if seat_of(world, person).is_some() || figure.is_some() {
                self.touched.insert(person, step.number);
            } else {
                self.touched.remove(&person);
                walks_with_the_others(world, person);
            }
        }

        let let_go: Vec<Entity> = self
            .touched
            .iter()
            .filter(|(entity, touched)| {
                let is_driven_by_another = is_driven(world, **entity)
                    && driver_of(world, **entity).is_some_and(|driver| Some(driver) != person);

                step.number.saturating_sub(**touched) > STEPS_A_THING_IS_LED_AFTER_IT_WAS_TOUCHED
                    || world.get::<Place>(**entity).is_none()
                    || is_out_of_play(world, **entity)
                    || is_driven_by_another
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

    if !walks_by_themselves(world, entity) {
        return None;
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

fn walks_as(world: &World, person: Entity) -> Does {
    let entity = world.entity(person);
    let looks = eyes_of(world, person)
        .and_then(|eyes| world.get::<Place>(eyes))
        .map_or_else(Looks::default, |place| {
            Looks::at([place.bearing, place.pitch])
        });

    match (entity.get::<Walking>(), entity.get::<Walker>()) {
        (Some(walking), Some(walker)) => Does::Walks(Wish::of(
            walking.wanted,
            walking.leaps,
            walker.crouches,
            looks,
        )),

        _ => Does::Nothing,
    }
}

fn drives_as_told(world: &mut World, person: Entity, vehicle: Entity) -> Does {
    let looks = eyes_of(world, person)
        .and_then(|eyes| world.get::<Place>(eyes))
        .map_or_else(Looks::default, |place| {
            Looks::at([place.bearing, place.pitch])
        });
    let hands = hands_of(world.resource::<Asked>().0.of(Player::FIRST));

    let levers = Levers::of(&hands, looks);

    if let Some(mut driving) = world.get_mut::<Driving>(vehicle) {
        let already_shifted = Hands {
            shifts: 0,
            ..levers.hands()
        };

        driving.is_handled(&already_shifted, None);
    }

    Does::Drives(levers)
}

fn done_here(world: &mut World, own: Player) -> Does {
    let flies =
        world.resource::<Seat>().watches.is_none() && world.resource::<Bound>().0.is_in(FLYING);

    if flies {
        return from_where_one_looks(world)
            .map_or(Does::Nothing, |from| Does::Flies(Flight::at(from)));
    }

    let Some(person) = person_of(world, own) else {
        return Does::Nothing;
    };

    match vehicle_driven_by(world, person) {
        Some(vehicle) => drives_as_told(world, person, vehicle),
        None => walks_as(world, person),
    }
}

pub fn who_plays_here_wishes(world: &mut World) {
    let Some(own) = world.resource::<Led>().own else {
        return;
    };

    let does = done_here(world, own);
    let skips = world.resource::<Rollings>().asks_to_skip;
    let mut led = world.resource_mut::<Led>();

    let gets = led.gets.take();
    let lands = led.lands.take();

    let Some(step) = led
        .steps
        .iter_mut()
        .find(|(player, _)| *player == own)
        .and_then(|(_, steps)| steps.last_mut())
    else {
        return;
    };

    step.does = does;
    step.gets = gets;
    step.lands = lands;
    step.skips = skips;

    let step = step.clone();

    if let Some(mut net) = world.get_resource_mut::<Net>() {
        net.did(&step);
    }
}

fn is_kept(world: &World, entity: Entity, walks: Option<KeptWalk>) -> Option<Kept> {
    let goes_loose = world.get::<Walker>(entity).is_none()
        && world.get::<Body>(entity).is_some_and(|body| !body.is_led());

    Some(Kept {
        place: world.get::<Place>(entity)?.clone(),
        walks,
        sits_in: seat_of(world, entity),
        goes: underway(world, entity).filter(|_| goes_loose),
    })
}

pub fn who_is_led_goes(world: &mut World) {
    let mut led = world.resource_mut::<Led>();

    if led.steps.is_empty() && led.by.is_empty() {
        return;
    }

    let steps = std::mem::take(&mut led.steps);
    let own = led.own;

    let gone: Vec<Player> = led
        .by
        .keys()
        .filter(|player| steps.iter().all(|(plays, _)| plays != *player))
        .copied()
        .collect();

    for player in gone {
        lets_go(world, player);
        who_is_left_is_set_down(world, player);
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

                    Some((entity, is_kept(world, entity, walks)?))
                })
                .collect();

            world.resource_mut::<Led>().by.insert(*player, by);

            if own == Some(*player) {
                world.resource_mut::<Taken>().remembers(step, things);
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
    pub fn who_stand_afar(&self) -> impl Iterator<Item = Entity> + '_ {
        self.by
            .values()
            .filter(|_| self.own.is_none())
            .filter_map(|by| by.stands)
    }

    pub fn is_let_go(world: &mut World) {
        let players: Vec<Player> = world.resource::<Self>().by.keys().copied().collect();

        for player in players {
            lets_go(world, player);
        }

        *world.resource_mut::<Self>() = Self::default();
        Taken::forgets(world);
    }

    pub fn flies(&self, player: Player) -> Option<DVec3> {
        self.by.get(&player)?.flies
    }

    pub fn things_of(&self, player: Player) -> Vec<Entity> {
        self.by
            .get(&player)
            .map(|by| in_order(by.touched.keys().copied()))
            .unwrap_or_default()
    }
}
