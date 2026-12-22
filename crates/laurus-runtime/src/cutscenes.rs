mod filming;
mod laid;
mod parts;
mod rail;
mod rolling;
mod verbs;

use std::mem;

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    resource::Resource,
    world::{Mut, World},
};
use glam::DVec3;
use laurus_input::{Context, Reads, Source};
use laurus_interface::{Speech, Values};
use laurus_platform::{Key, PadButton};
use laurus_scene::Id;
use laurus_script::{Hook, Said, scripts_answer};

pub use self::{
    filming::{filmed, filmed_at, points_of, rail_of, shown_at},
    parts::{Act, Cue, Cutscene, Dolly, Lane, Line, Point, Prompt, Shot},
    rail::{MOST_POINTS, Rail},
    rolling::{StoodAt, stands_at},
    verbs::VERBS,
};
use self::{laid::Laid, rolling::Rolling};
use crate::{
    game::{Asked, Bound},
    stage::watched,
};

pub const CUTSCENE: &str = "cutscene";
const SKIP: &str = "skip-cutscene";

#[derive(Default, Resource)]
pub struct Rollings {
    each: EntityHashMap<Rolling>,
    playing: Vec<Entity>,
    pub holds_who_plays: bool,
    pub films_from: Option<DVec3>,
}

#[derive(Default, Resource)]
pub struct Over(Vec<Entity>);

pub fn in_a_cutscene() -> Context {
    Context::default().with(
        SKIP,
        Reads::button([Source::from(Key::Enter), PadButton::East.into()]),
    )
}

fn playing(world: &mut World) -> Vec<(Entity, Cutscene)> {
    let mut held = world.query::<(Entity, Option<&Id>, &Cutscene)>();

    let mut playing: Vec<_> = held
        .iter(world)
        .filter(|(.., cutscene)| cutscene.plays)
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

    world.resource_mut::<Over>().0.push(cutscene);
}

fn goes_on(
    world: &mut World,
    rollings: &mut Rollings,
    (cutscene, said): (Entity, &Cutscene),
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

    let has_ended = if is_skipped {
        rolling.skips(world, &laid, said.lasts);

        true
    } else {
        rolling.steps(world, &laid, said.lasts)
    };

    if has_ended {
        is_over(world, cutscene);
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

    if said.plays {
        world.resource_scope(|world, mut rollings: Mut<'_, Rollings>| {
            goes_on(world, &mut rollings, (cutscene, &said), true);
        });
    }
}

pub fn cutscenes_go_on(world: &mut World) {
    let playing = playing(world);

    if playing.is_empty() && world.resource::<Rollings>().each.is_empty() {
        return;
    }

    let asked = &world.resource::<Asked>().0;
    let is_asked_to_skip = asked
        .players()
        .into_iter()
        .any(|player| asked.of(player).pressed(SKIP));

    world.resource_scope(|world, mut rollings: Mut<'_, Rollings>| {
        let stopped: Vec<Entity> = rollings
            .each
            .keys()
            .copied()
            .filter(|rolling| playing.iter().all(|(playing, _)| playing != rolling))
            .collect();

        for cutscene in stopped {
            if let Some(mut rolling) = rollings.each.remove(&cutscene) {
                rolling.stops(world);
            }

            if world.get_entity(cutscene).is_ok() {
                is_over(world, cutscene);
            }
        }

        for (cutscene, said) in &playing {
            goes_on(
                world,
                &mut rollings,
                (*cutscene, said),
                is_asked_to_skip && said.skips,
            );
        }
    });
}

pub fn cutscenes_are_known(world: &mut World) {
    let playing = playing(world);
    let may_be_skipped = playing.iter().any(|(_, cutscene)| cutscene.skips);
    let holds_who_plays = playing.iter().any(|(_, cutscene)| cutscene.holds);

    let mut rollings = world.resource_mut::<Rollings>();

    rollings.holds_who_plays = holds_who_plays;
    rollings.playing = playing.into_iter().map(|(cutscene, _)| cutscene).collect();

    let films_from = filmed(world, watched(world)).map(|view| view.position);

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

pub fn lines_said(world: &World) -> Vec<SaidIn> {
    world
        .resource::<Rollings>()
        .playing
        .iter()
        .flat_map(|cutscene| lines_at(world, *cutscene, shown_at(world, *cutscene)))
        .collect()
}

#[cfg(test)]
mod tests;
