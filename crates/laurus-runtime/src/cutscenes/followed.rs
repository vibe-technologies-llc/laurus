use std::collections::BTreeSet;

use bevy_ecs::{
    entity::{Entity, EntityHashMap, EntityHashSet},
    world::World,
};
use laurus_physics::Walker;
use laurus_scene::{Id, Known, Part, Place, Whole};

use super::{
    How, Rollings, is_over,
    laid::{Laid, named},
    parts::Cutscene,
    rolling::{Rolling, whose_field},
    voices::{THE_HOST, is_pressed_here},
};
use crate::{
    films::Video,
    game::STEP,
    motion::{LedByAnAct, Motion},
    music::Music,
    net::rolls::{Followed, ToldRolls},
    sound::Sound,
};

const SHARE_OF_THE_DRIFT_PUT_RIGHT: f64 = 0.05;
const DRIFT_NOT_SEEN: f64 = 1e-3;
const DRIFT_LEFT_TO_ITS_PACE: f64 = 0.25;
const DRIFT_PLAYED_THROUGH_AT_ONCE: f64 = 1.0;

#[derive(Debug, Default)]
pub struct Covers {
    pub parts: EntityHashMap<BTreeSet<String>>,
    pub places: EntityHashSet,
    pub whole: BTreeSet<String>,
}

fn part_of(sets: &str) -> Option<&str> {
    sets.split_once('.').map(|(part, _)| part)
}

impl Covers {
    fn all_of(world: &mut World, cutscenes: &[(Entity, bool)]) -> Self {
        let mut covers = Self::default();

        for (cutscene, rolls_here) in cutscenes {
            covers.covers_one(world, *cutscene, *rolls_here);
        }

        covers
    }

    fn covers_one(&mut self, world: &mut World, cutscene: Entity, rolls_here: bool) {
        let laid = Laid::on(world, cutscene);

        for (act, said) in &laid.acts {
            let Some(of) = named(world, *act, &said.of) else {
                continue;
            };

            self.part(of, Motion::NAME);

            if rolls_here && world.get::<LedByAnAct>(of).is_some() {
                self.places.insert(of);
            }
        }

        for (cue, said) in &laid.cues {
            if let Some(of) = named(world, *cue, &said.of) {
                self.part(of, Sound::NAME);
                self.part(of, Video::NAME);
                self.part(of, Music::NAME);
            }
        }

        for (lane, said) in &laid.lanes {
            let (Some(of), Some(part)) = (whose_field(world, *lane, said), part_of(&said.sets))
            else {
                continue;
            };

            if world.get::<Whole>(of).is_some() {
                self.whole.insert(part.to_owned());
            } else if part != Place::NAME {
                self.part(of, part);
            } else if rolls_here && world.get::<Walker>(of).is_none() {
                self.places.insert(of);
            }
        }
    }

    fn part(&mut self, of: Entity, part: &str) {
        self.parts.entry(of).or_default().insert(part.to_owned());
    }

    fn no_longer_covered_by(&self, now: &Self) -> EntityHashSet {
        let parts = self.parts.iter().filter(|(of, parts)| {
            now.parts
                .get(*of)
                .is_none_or(|covered| !parts.is_subset(covered))
        });

        parts
            .map(|(of, _)| *of)
            .chain(self.places.difference(&now.places).copied())
            .collect()
    }
}

impl ToldRolls {
    pub fn covers_anew(&mut self, world: &mut World, rollings: &Rollings) {
        let cutscenes: Vec<(Entity, bool)> = self
            .all
            .iter()
            .filter(|(_, all)| all.iter().any(|one| !one.is_done))
            .filter_map(|(id, _)| world.resource::<Known>().entity(id))
            .map(|cutscene| (cutscene, rollings.each.contains_key(&cutscene)))
            .collect();

        if cutscenes.is_empty() && self.covers.parts.is_empty() && self.covers.whole.is_empty() {
            return;
        }

        let covers = Covers::all_of(world, &cutscenes);

        self.let_go.extend(
            self.covers
                .no_longer_covered_by(&covers)
                .into_iter()
                .filter_map(|of| world.get::<Id>(of).cloned()),
        );
        self.lets_go_of_the_whole |= !self.covers.whole.is_subset(&covers.whole);
        self.covers = covers;
    }
}

fn is_over_as_told(
    world: &mut World,
    rollings: &mut Rollings,
    (cutscene, said): (Entity, &Cutscene),
    how: How,
) {
    let Some(mut rolling) = rollings.each.remove(&cutscene) else {
        return;
    };

    match how {
        How::Stopped => rolling.stops(world),

        How::Ended => rolling.lands_at_its_end(world, &Laid::on(world, cutscene), said.lasts),
        How::Skipped => rolling.skips(world, &Laid::on(world, cutscene), said.lasts),
    }

    is_over(world, cutscene);
}

fn taken_toward(
    world: &mut World,
    laid: &Laid,
    before: Option<Rolling>,
    (lasts, wanted, by_its_pace): (f64, f64, f64),
) -> (Rolling, bool) {
    let begins = before.is_none();
    let mut rolling = before.unwrap_or_else(Rolling::from_its_start);

    let drift = wanted - rolling.seconds;
    let went_past_where_it_holds_still = by_its_pace <= 0.0 && drift < -DRIFT_NOT_SEEN;

    if !went_past_where_it_holds_still
        && (-DRIFT_LEFT_TO_ITS_PACE..=DRIFT_LEFT_TO_ITS_PACE).contains(&drift)
    {
        let by = if begins {
            drift.max(0.0)
        } else {
            (by_its_pace + drift * SHARE_OF_THE_DRIFT_PUT_RIGHT).max(0.0)
        };
        let has_ended = rolling.goes_on_by(world, laid, lasts, by);

        return (rolling, has_ended);
    }

    if (0.0..=DRIFT_PLAYED_THROUGH_AT_ONCE).contains(&drift) {
        let has_ended = rolling.plays_through(world, laid, lasts, drift);

        return (rolling, has_ended);
    }

    rolling.stops(world);

    (Rolling::taken_up_at(world, laid, wanted.min(lasts)), false)
}

fn goes_on_as_told(
    world: &mut World,
    rollings: &mut Rollings,
    (cutscene, said): (Entity, &Cutscene),
    one: &mut Followed,
    shown: f64,
) {
    if let Some((_, how)) = one.over.filter(|(at, _)| shown >= *at) {
        if !one.is_done {
            is_over_as_told(world, rollings, (cutscene, said), how);
            one.is_done = true;
        }

        return;
    }

    let wanted = one.line.seconds_at(shown);

    if one.is_done && wanted < said.lasts - DRIFT_PLAYED_THROUGH_AT_ONCE {
        one.is_done = false;
    }

    if one.is_done || wanted < 0.0 {
        return;
    }

    let mut before = rollings.each.remove(&cutscene);

    if let Some(mut other) = before.take_if(|before| before.roll != one.roll) {
        other.stops(world);
    }

    if before.is_none() && wanted >= said.lasts {
        one.is_done = true;

        return;
    }

    let laid = Laid::on(world, cutscene);
    let by_its_pace = STEP.as_secs_f64() * f64::from(one.line.pace());

    let (mut rolling, has_ended) =
        taken_toward(world, &laid, before, (said.lasts, wanted, by_its_pace));

    if has_ended {
        one.is_done = true;
        is_over(world, cutscene);

        return;
    }

    if let Some(mut said) = world.get_mut::<Cutscene>(cutscene) {
        said.plays = true;
        said.seconds = rolling.seconds;
    }

    rolling.roll = one.roll;
    rolling.voices = one.voices;
    rollings.begun = rollings.begun.max(one.roll);
    rollings.each.insert(cutscene, rolling);
}

fn nothing_else_plays(world: &mut World, rollings: &mut Rollings, told: &ToldRolls) {
    let not_told: Vec<Entity> = rollings
        .each
        .iter()
        .filter(|(cutscene, rolling)| {
            let all = world.get::<Id>(**cutscene).and_then(|id| told.all.get(id));

            all.is_none_or(|all| all.iter().all(|one| one.roll != rolling.roll))
        })
        .map(|(cutscene, _)| *cutscene)
        .collect();

    for cutscene in not_told {
        if let Some(mut rolling) = rollings.each.remove(&cutscene) {
            rolling.stops(world);
        }
    }

    if !told.is_told_the_world {
        return;
    }

    let mut held = world.query::<(Entity, &Cutscene)>();

    let begun_here: Vec<Entity> = held
        .iter(world)
        .filter(|(cutscene, said)| said.plays && !rollings.each.contains_key(cutscene))
        .map(|(cutscene, _)| cutscene)
        .collect();

    for cutscene in begun_here {
        if let Some(mut said) = world.get_mut::<Cutscene>(cutscene) {
            said.plays = false;
            said.seconds = 0.0;
        }
    }
}

fn asks_to_skip(world: &World, rollings: &mut Rollings, told: &ToldRolls) {
    if is_pressed_here(world) {
        let asked = rollings
            .each
            .iter()
            .filter(|(cutscene, _)| {
                world
                    .get::<Cutscene>(**cutscene)
                    .is_some_and(|said| said.skips && said.skipped_by != THE_HOST)
            })
            .map(|(_, rolling)| rolling.roll)
            .max();

        rollings.asks_to_skip = asked.max(rollings.asks_to_skip);
    }

    let is_still_to_skip = |asked: &u32| {
        told.all
            .values()
            .flatten()
            .any(|one| !one.is_done && one.roll <= *asked)
    };

    rollings.asks_to_skip = rollings.asks_to_skip.filter(is_still_to_skip);
}

pub fn follows(world: &mut World, rollings: &mut Rollings, told: &mut ToldRolls) {
    let shown = told.shown;

    for (id, all) in &mut told.all {
        let Some(cutscene) = world.resource::<Known>().entity(id) else {
            if all.back().is_some_and(|one| one.over.is_some()) {
                all.clear();
            }

            continue;
        };

        while let Some(one) = all.front_mut() {
            let Some(said) = world.get::<Cutscene>(cutscene).cloned() else {
                break;
            };

            goes_on_as_told(world, rollings, (cutscene, &said), one, shown);

            if !one.is_done || one.over.is_none() {
                break;
            }

            all.pop_front();
        }
    }

    told.all.retain(|_, all| !all.is_empty());

    nothing_else_plays(world, rollings, told);
    asks_to_skip(world, rollings, told);
    told.covers_anew(world, rollings);
}
