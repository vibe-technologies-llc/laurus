mod filming;
mod followed;
mod laid;
mod parts;
mod rolling;
mod verbs;
mod voices;

use std::{collections::BTreeMap, mem};

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    resource::Resource,
    world::{Mut, World},
};
use glam::DVec3;
use laurus_input::{Context, Reads, Source};
use laurus_interface::{Speech, Values};
use laurus_platform::{Key, PadButton};
use laurus_scene::{Clock, Id, is_out_of_play};
use laurus_script::{Hook, Said, scripts_answer};

pub(crate) use self::{filming::closes, laid::named};
pub use self::{
    filming::{Filmed, blended, filmed, filmed_at, points_of, rail_of, shown_at},
    followed::Covers,
    parts::{Act, Cue, Cutscene, Dolly, Lane, Line, Prompt, Shot},
    rolling::{StoodAt, stands_at},
    verbs::VERBS,
    voices::{AtTheScreen, Voices},
};
use self::{
    followed::follows,
    laid::Laid,
    rolling::Rolling,
    voices::{Askers, THE_HOST},
};
use crate::{
    game::{Bound, pace_within_bounds},
    lines_shown::{LineAt, LineShown},
    net::rolls::ToldRolls,
    speech::engine::EngineWords,
    stage::watched,
};

pub const CUTSCENE: &str = "cutscene";
pub const SKIP: &str = "skip-cutscene";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Ended,
    Skipped,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IsOver {
    pub roll: u32,
    pub how: How,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Going {
    pub cutscene: Entity,
    pub roll: u32,
    pub seconds: f64,
    pub voices: Voices,
}

#[derive(Clone, Debug, Default)]
pub struct Rolls {
    pub going: Vec<Going>,
    pub over: EntityHashMap<IsOver>,
    pub pace: f32,
}

#[derive(Default, Resource)]
pub struct Rollings {
    each: EntityHashMap<Rolling>,
    playing: Vec<Entity>,
    begun: u32,
    askers: Askers,
    over: EntityHashMap<IsOver>,
    pub asks_to_skip: Option<u32>,
    pub holds_who_plays: bool,
    pub films_from: Option<DVec3>,
}

#[derive(Default, Resource)]
pub struct Over(Vec<Entity>);

impl Over {
    pub fn hears_of(&mut self, over: Entity) {
        self.0.push(over);
    }
}

pub fn in_a_cutscene() -> Context {
    Context::default().with(
        SKIP,
        Reads::button([Source::from(Key::Enter), PadButton::East.into()]),
    )
}

fn playing(world: &mut World) -> Vec<(Entity, Cutscene)> {
    let mut held = world.query::<(Entity, Option<&Id>, &Cutscene)>();

    let rolls_as_told = |cutscene: &Entity| {
        world
            .get_resource::<Rollings>()
            .is_some_and(|rollings| rollings.each.contains_key(cutscene))
    };
    let follows = world.contains_resource::<ToldRolls>();

    let mut playing: Vec<_> = held
        .iter(world)
        .filter(|(entity, _, cutscene)| cutscene.plays && (!follows || rolls_as_told(entity)))
        .collect();

    playing.sort_by_key(|(entity, id, _)| (*id, *entity));

    playing
        .into_iter()
        .map(|(entity, _, cutscene)| (entity, cutscene.clone()))
        .collect()
}

fn is_over(world: &mut World, cutscene: Entity) {
    if let Some(mut said) = world.get_mut::<Cutscene>(cutscene) {
        said.plays = false;
        said.seconds = 0.0;
    }

    world.resource_mut::<Over>().hears_of(cutscene);
}

impl Rollings {
    fn roll_of(&mut self, cutscene: Entity) -> u32 {
        self.each.get(&cutscene).map_or_else(
            || {
                self.begun += 1;
                self.begun
            },
            |rolling| rolling.roll,
        )
    }

    fn is_over(&mut self, world: &World, cutscene: Entity, over: IsOver) {
        self.over
            .retain(|cutscene, _| world.get_entity(*cutscene).is_ok());
        self.over.insert(cutscene, over);
    }
}

fn goes_on(
    world: &mut World,
    rollings: &mut Rollings,
    (cutscene, said, roll): (Entity, &Cutscene, u32),
    voices: Voices,
    is_skipped: bool,
) {
    let laid = Laid::on(world, cutscene);
    let was = rollings.each.remove(&cutscene);
    let was_sent_elsewhere = was
        .as_ref()
        .is_some_and(|rolling| rolling.seconds != said.seconds);

    let mut rolling = match was {
        Some(rolling) if !was_sent_elsewhere => rolling,

        was => {
            if let Some(mut was) = was {
                was.stops(world);
            }

            Rolling::taken_up_at(world, &laid, said.seconds.min(said.lasts))
        }
    };

    rolling.roll = roll;
    rolling.voices = voices;

    let has_ended = if is_skipped {
        rolling.skips(world, &laid, said.lasts);

        true
    } else {
        rolling.steps(world, &laid, said.lasts)
    };

    if has_ended {
        let how = if is_skipped { How::Skipped } else { How::Ended };

        is_over(world, cutscene);
        rollings.is_over(world, cutscene, IsOver { roll, how });
    } else {
        if let Some(mut said) = world.get_mut::<Cutscene>(cutscene) {
            said.seconds = rolling.seconds;
        }

        rollings.each.insert(cutscene, rolling);
    }
}

pub fn is_skipped(world: &mut World, cutscene: Entity) {
    let Some(said) = world.get::<Cutscene>(cutscene).cloned() else {
        return;
    };

    if said.plays && !world.contains_resource::<ToldRolls>() {
        world.resource_scope(|world, mut rollings: Mut<'_, Rollings>| {
            let roll = rollings.roll_of(cutscene);

            goes_on(
                world,
                &mut rollings,
                (cutscene, &said, roll),
                Voices::default(),
                true,
            );
        });
    }
}

fn who_no_longer_plays_stops(
    world: &mut World,
    rollings: &mut Rollings,
    playing: &[(Entity, Cutscene)],
) {
    let stopped: Vec<Entity> = rollings
        .each
        .keys()
        .copied()
        .filter(|rolling| playing.iter().all(|(playing, _)| playing != rolling))
        .collect();

    for cutscene in stopped {
        let Some(mut rolling) = rollings.each.remove(&cutscene) else {
            continue;
        };

        rolling.stops(world);

        if world.get_entity(cutscene).is_ok() && !is_out_of_play(world, cutscene) {
            let over = IsOver {
                roll: rolling.roll,
                how: How::Stopped,
            };

            is_over(world, cutscene);
            rollings.is_over(world, cutscene, over);
        }
    }
}

pub fn cutscenes_go_on(world: &mut World) {
    let is_followed = world
        .try_resource_scope(|world, mut told: Mut<'_, ToldRolls>| {
            world.resource_scope(|world, mut rollings: Mut<'_, Rollings>| {
                follows(world, &mut rollings, &mut told);
            });
        })
        .is_some();

    if is_followed {
        return;
    }

    let playing = playing(world);

    if playing.is_empty() && world.resource::<Rollings>().each.is_empty() {
        return;
    }

    let is_nobody_here = world.resource::<AtTheScreen>().is_nobody;

    world.resource_scope(|world, mut rollings: Mut<'_, Rollings>| {
        who_no_longer_plays_stops(world, &mut rollings, &playing);

        let playing: Vec<(Entity, Cutscene, u32)> = playing
            .into_iter()
            .map(|(cutscene, said)| {
                let roll = rollings.roll_of(cutscene);

                (cutscene, said, roll)
            })
            .collect();

        let last = rollings.begun;

        rollings.askers.hear(world, last);

        for (cutscene, said, roll) in &playing {
            let voices = rollings.askers.voices(said, *roll, is_nobody_here);

            goes_on(
                world,
                &mut rollings,
                (*cutscene, said, *roll),
                voices,
                said.skips && voices.agree(),
            );
        }
    });
}

pub fn voices_of(world: &World, cutscene: Entity) -> Voices {
    world
        .resource::<Rollings>()
        .each
        .get(&cutscene)
        .map(|rolling| rolling.voices)
        .unwrap_or_default()
}

pub const SKIPPING_WAITS: EngineWords = EngineWords::by("engine.cutscenes.skipping-waits");
pub const SKIPPING_WAITS_FOR_YOU: EngineWords =
    EngineWords::by("engine.cutscenes.skipping-waits-for-you");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaitsToSkip {
    pub voices: Voices,
    pub have_asked_here: bool,
}

pub fn who_waits_to_skip(world: &World) -> Option<WaitsToSkip> {
    let rollings = world.get_resource::<Rollings>()?;

    rollings
        .playing
        .iter()
        .filter(|cutscene| {
            world
                .get::<Cutscene>(**cutscene)
                .is_some_and(|said| said.skips)
        })
        .filter_map(|cutscene| rollings.each.get(cutscene))
        .find(|rolling| rolling.voices.asked > 0 && !rolling.voices.agree())
        .map(|rolling| WaitsToSkip {
            voices: rolling.voices,
            have_asked_here: rollings.askers.have_asked_here(rolling.roll)
                || rollings.asks_to_skip >= Some(rolling.roll),
        })
}

pub fn what_rolls(world: &World) -> Rolls {
    let rollings = world.resource::<Rollings>();
    let clock = world.resource::<Clock>();

    Rolls {
        going: rollings
            .each
            .iter()
            .map(|(cutscene, rolling)| Going {
                cutscene: *cutscene,
                roll: rolling.roll,
                seconds: rolling.seconds,
                voices: rolling.voices,
            })
            .collect(),
        over: rollings.over.clone(),
        pace: if clock.is_paused {
            0.0
        } else {
            pace_within_bounds(clock.goes_at())
        },
    }
}

pub fn cutscenes_are_known(world: &mut World) {
    let playing = playing(world);
    let follows = world.contains_resource::<ToldRolls>();

    let may_be_skipped = playing
        .iter()
        .any(|(_, cutscene)| cutscene.skips && !(follows && cutscene.skipped_by == THE_HOST));
    let holds_who_plays = playing.iter().any(|(_, cutscene)| cutscene.holds);

    let mut rollings = world.resource_mut::<Rollings>();

    rollings.holds_who_plays = holds_who_plays;
    rollings.playing = playing.into_iter().map(|(cutscene, _)| cutscene).collect();

    let films_from = filmed(world, watched(world)).map(|filmed| filmed.view.position);

    world.resource_mut::<Rollings>().films_from = films_from;

    let controls = &mut world.resource_mut::<Bound>().0;

    if may_be_skipped {
        controls.enter(CUTSCENE);
    } else {
        controls.leave(CUTSCENE);
    }
}

pub fn scripts_hear_what_is_over(world: &mut World) {
    let over = mem::take(&mut world.resource_mut::<Over>().0);

    for cutscene in over {
        scripts_answer(world, Hook::Ends, &[Said::Entity(cutscene)]);
    }
}

fn said_in(speech: &Speech, line: &Line) -> String {
    let said = (!line.key.is_empty())
        .then(|| speech.says(&line.key, &Values::new()).says)
        .flatten();

    said.unwrap_or_else(|| line.says.clone())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaidIn {
    pub says: String,
    pub always: bool,
}

pub fn lines_at(world: &World, cutscene: Entity, seconds: f64) -> Vec<SaidIn> {
    let Some(speech) = world.get_resource::<Speech>() else {
        return Vec::new();
    };

    Laid::on(world, cutscene)
        .lines
        .iter()
        .filter(|(_, line)| line.is_shown_at(seconds))
        .map(|(_, line)| SaidIn {
            says: said_in(speech, line),
            always: line.always,
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CuedSince {
    pub seconds: f64,
    pub turn: u32,
}

pub fn cued_at(world: &World, cutscene: Entity, seconds: f64) -> BTreeMap<Entity, CuedSince> {
    let laid = Laid::on(world, cutscene);

    laid.cues_on_at(seconds)
        .filter_map(|(cue, said)| {
            let cued = CuedSince {
                seconds: seconds - said.begins,
                turn: laid.turn_of(world, *cue),
            };

            Some((named(world, *cue, &said.of)?, cued))
        })
        .collect()
}

pub fn cued_ever(world: &World, cutscene: Entity) -> Vec<Entity> {
    Laid::on(world, cutscene)
        .cues
        .iter()
        .filter_map(|(cue, said)| named(world, *cue, &said.of))
        .collect()
}

pub fn lines_said(world: &World) -> Vec<SaidIn> {
    world
        .resource::<Rollings>()
        .playing
        .iter()
        .flat_map(|cutscene| lines_at(world, *cutscene, shown_at(world, *cutscene)))
        .collect()
}

pub(crate) fn lines_shown(world: &World) -> Vec<LineShown> {
    let (Some(rollings), Some(speech)) = (
        world.get_resource::<Rollings>(),
        world.get_resource::<Speech>(),
    ) else {
        return Vec::new();
    };

    rollings
        .playing
        .iter()
        .flat_map(|cutscene| {
            let seconds = shown_at(world, *cutscene);
            let roll = rollings
                .each
                .get(cutscene)
                .map_or(0, |rolling| rolling.roll);

            Laid::on(world, *cutscene)
                .lines
                .into_iter()
                .filter(move |(_, line)| line.is_shown_at(seconds))
                .map(move |(entity, line)| LineShown {
                    at: LineAt::OfACutscene { line: entity, roll },
                    who: String::new(),
                    says: said_in(speech, &line),
                })
        })
        .filter(|shown| !shown.says.is_empty())
        .collect()
}

#[cfg(test)]
pub mod tests;
