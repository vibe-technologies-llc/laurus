use std::{collections::BTreeSet, mem};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, resource::Resource, world::World};
use laurus_core::Asks;
use laurus_input::{Context, Input, Reads, Source};
use laurus_interface::{Button, Choice, Handled, Interface, TakesIn};
use laurus_platform::{Key, PadButton};
use laurus_script::{
    Call, Gives, Hook, Refusal, Refuses, Said, Takes, Verb, script_answers, script_is_asked,
    scripts_answer_each,
};

use crate::{game::Bound, verbs::tells_it_and_all_above};

pub const OPENED: &str = "lists";
pub const PAGES: &str = "pages";
pub const CARRIES: &str = "carrying";

const GO_BACK: &str = "go-back";
const PAGE_BEFORE: &str = "page-before";
const PAGE_AFTER: &str = "page-after";
const PICK_UP: &str = "pick-up";
const ENTITY: (&str, Takes) = ("entity", Takes::Entity);
const MOST_WISHES: usize = 64;

#[derive(Debug, Default, Resource)]
pub struct Wishes(Vec<(Entity, Asks)>);

fn wishes(world: &mut World, call: &Call<'_>, asks: Asks) -> Result<Said, Refusal> {
    let of = call.entity(0)?;

    world.get_entity(of).map_err(|_| Refusal::Gone)?;

    if world.get::<Button>(of).is_none() && world.get::<TakesIn>(of).is_none() {
        return Err(Refusal::Without { part: "button" });
    }

    world.resource_mut::<Wishes>().asks(of, asks);

    Ok(Said::Nothing)
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "stand_on",
        takes: &[ENTITY],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Stands on a button that is shown, or on a place while something is carried, as going there with the keys does, so a menu begins where it is most use.",
        example: "let play = make();\n\nplay.panel = #{};\nplay.button = #{};\nplay.stand_on();",
        does: |world, call| wishes(world, call, Asks::StandsOnIt),
    },
    Verb {
        name: "choose",
        takes: &[ENTITY],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Chooses a button that is shown, or a place while something is carried, as whoever plays would: it tells, opens the list that hangs from it, picks up what drags or sets it down.",
        example: "let play = make();\n\nplay.panel = #{};\nplay.button = #{ tells: \"play\" };\nplay.choose();",
        does: |world, call| wishes(world, call, Asks::ChoosesIt),
    },
];

pub fn while_something_is_open() -> Context {
    Context::default().with(
        GO_BACK,
        Reads::button([Source::from(Key::Escape), PadButton::East.into()]),
    )
}

pub fn among_pages() -> Context {
    let with_control = |key: Key| Source::from(Key::ControlLeft).held_with(key.into());

    Context::default()
        .with(
            PAGE_BEFORE,
            Reads::button(
                [
                    Some(PadButton::LeftShoulder.into()),
                    with_control(Key::PageUp),
                ]
                .into_iter()
                .flatten(),
            ),
        )
        .with(
            PAGE_AFTER,
            Reads::button(
                [
                    Some(PadButton::RightShoulder.into()),
                    with_control(Key::PageDown),
                    with_control(Key::Tab),
                ]
                .into_iter()
                .flatten(),
            ),
        )
}

pub fn over_what_drags() -> Context {
    Context::default().with(
        PICK_UP,
        Reads::button([Source::from(Key::KeyX), PadButton::West.into()]),
    )
}

impl Wishes {
    pub(crate) fn asks(&mut self, of: Entity, asks: Asks) {
        if self.0.len() < MOST_WISHES {
            self.0.push((of, asks));
        }
    }

    pub(super) fn are_taken(&mut self) -> Vec<(Entity, Asks)> {
        mem::take(&mut self.0)
    }
}

pub(super) fn hears_what_goes_on_beside(
    interface: &mut Interface,
    world: &mut World,
    asked: &Input,
) -> Option<Entity> {
    if asked.pressed(GO_BACK) {
        interface.goes_back();
    }

    if asked.pressed(PICK_UP) {
        interface.picks_up_what_is_over(world);
    }

    if asked.pressed(PAGE_BEFORE) {
        interface.turns_the_page(world, false)
    } else if asked.pressed(PAGE_AFTER) {
        interface.turns_the_page(world, true)
    } else {
        None
    }
}

pub(super) fn is_no_longer_heard(world: &mut World) {
    let bound = &mut world.resource_mut::<Bound>().0;

    for context in [OPENED, PAGES, CARRIES] {
        bound.leave(context);
    }
}

pub(super) fn is_heard_while_it_lasts(interface: &Interface, world: &mut World) {
    let lasts = [
        (PAGES, interface.has_pages()),
        (CARRIES, interface.may_carry(world)),
        (OPENED, interface.is_open() || interface.carries().is_some()),
    ];
    let bound = &mut world.resource_mut::<Bound>().0;

    for (context, lasts) in lasts {
        if lasts {
            bound.enter_above_all(context);
        } else {
            bound.leave(context);
        }
    }
}

pub fn itself_and_above(world: &World, of: Entity) -> Vec<Entity> {
    std::iter::successors(Some(of), |below| {
        world.get::<ChildOf>(*below).map(ChildOf::parent)
    })
    .collect()
}

fn would_be_taken(world: &mut World, thing: Entity, place: Entity) -> bool {
    if !Interface::takes_the_kind(world, thing, place) {
        return false;
    }

    if Interface::is_where_it_was(world, thing, place) {
        return true;
    }

    let asked = itself_and_above(world, place)
        .into_iter()
        .find(|above| script_answers(world, *above, Hook::WouldTake));

    let gave = asked.and_then(|asked| {
        script_is_asked(
            world,
            asked,
            Hook::WouldTake,
            vec![Said::Entity(thing), Said::Entity(place)],
        )
    });

    gave != Some(Said::Flag(false))
}

fn is_called_with(world: &mut World, hook: Hook, thing: Entity, place: Option<Entity>) {
    let mut called = itself_and_above(world, thing);

    if let Some(place) = place {
        called.extend(itself_and_above(world, place));
    }

    let mut had = BTreeSet::new();

    called.retain(|one| had.insert(*one));

    let with = match hook {
        Hook::SetsDown => vec![
            Said::Entity(thing),
            place.map_or(Said::Nothing, Said::Entity),
        ],
        _ => vec![Said::Entity(thing)],
    };

    scripts_answer_each(
        world,
        hook,
        called.into_iter().map(|of| (of, with.clone())).collect(),
    );
}

pub(super) fn scripts_hear_what_was_handled(world: &mut World) {
    let handled = world.resource_mut::<Interface>().take_what_was_handled();

    for one in handled {
        match one {
            Handled::PickedUp { thing } => is_called_with(world, Hook::PicksUp, thing, None),
            Handled::GivenUp { thing } => is_called_with(world, Hook::PutsBack, thing, None),

            Handled::SetDown { thing, on: None } => {
                is_called_with(world, Hook::SetsDown, thing, None);
            }

            Handled::SetDown {
                thing,
                on: Some(place),
            } => {
                let is_there = [thing, place]
                    .into_iter()
                    .all(|one| world.get_entity(one).is_ok());

                if !is_there {
                    continue;
                }

                let stays = Interface::is_where_it_was(world, thing, place)
                    || !would_be_taken(world, thing, place);

                if stays {
                    is_called_with(world, Hook::PutsBack, thing, None);
                } else {
                    is_called_with(world, Hook::SetsDown, thing, Some(place));
                }
            }
        }
    }

    let asks = world.resource::<Interface>().asks_whether();

    if let Some((thing, place)) = asks {
        let takes = would_be_taken(world, thing, place);

        world.resource_mut::<Interface>().is_answered(place, takes);
    }
}

pub(super) fn scripts_hear_what_is_stood_on(world: &mut World) {
    let Some(button) = world
        .resource_mut::<Interface>()
        .take_what_is_newly_stood_on()
    else {
        return;
    };

    let what = world
        .get::<Button>(button)
        .map(|button| button.tells.clone())
        .unwrap_or_default();
    let with = vec![Said::Text(what), Said::Entity(button)];

    let called = itself_and_above(world, button)
        .into_iter()
        .map(|of| (of, with.clone()))
        .collect();

    scripts_answer_each(world, Hook::StandsOn, called);
}

pub(super) fn is_told_of_a_choice(world: &mut World, choice: Entity) {
    let what = world
        .get::<Choice>(choice)
        .map(|choice| choice.tells.clone())
        .unwrap_or_default();

    tells_it_and_all_above(world, choice, &what);
}
