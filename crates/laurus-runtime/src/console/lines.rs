use std::mem;

use bevy_ecs::{entity::Entity, query::With, resource::Resource, world::World};
use laurus_scene::{Id, Known, Whole};
use laurus_script::{Answered, Helped, Scripting, Shown, Slate};

use crate::net::Net;

const MOST_ASKED: usize = 64;
const DEEPEST_SHOWN: usize = 3;
const MOST_SHOWN_WITHIN: usize = 12;
const LONGEST_SHOWN: usize = 600;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineAsked {
    pub says: String,
    pub to: Option<Id>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Given {
    Nothing,
    Value(String),
    Wrong(String),
    RefusedToWhoJoined,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub line: LineAsked,
    pub printed: Vec<String>,
    pub gives: Given,
}

#[derive(Default, Resource)]
pub struct Lines {
    asked: Vec<LineAsked>,
    slate: Slate,
    answers: Vec<Answer>,
    also_of_who_joined: bool,
}

fn shortened(says: &str) -> String {
    let mut letters = says.chars();

    let mut shown: String = letters.by_ref().take(LONGEST_SHOWN).collect();

    if letters.next().is_some() {
        shown.push('…');
    }

    shown
}

fn on_a_line(shown: &Shown, deep: usize) -> String {
    let Some(deeper) = deep.checked_sub(1).filter(|_| !shown.within.is_empty()) else {
        return shown.says.clone();
    };

    let mut each: Vec<String> = shown
        .within
        .iter()
        .take(MOST_SHOWN_WITHIN)
        .map(|within| {
            let says = on_a_line(within, deeper);
            let is_numbered = within.name.chars().all(|letter| letter.is_ascii_digit());

            if is_numbered {
                says
            } else {
                format!("{}: {says}", within.name)
            }
        })
        .collect();

    if shown.left_out > 0 || shown.within.len() > MOST_SHOWN_WITHIN {
        each.push("…".to_owned());
    }

    format!("{} ({})", shown.says, each.join(", "))
}

fn given(answered: &Answered) -> Given {
    match &answered.gives {
        Ok(None) => Given::Nothing,
        Ok(Some(shown)) => Given::Value(shortened(&on_a_line(shown, DEEPEST_SHOWN))),

        Err(error) => Given::Wrong(shortened(&format!(
            "{}{}: {}",
            error.file(),
            error.at(),
            error.words()
        ))),
    }
}

pub fn whom(world: &mut World, to: Option<&Id>) -> Entity {
    let named = to.and_then(|id| world.resource::<Known>().entity(id));

    named
        .or_else(|| {
            world
                .query_filtered::<Entity, With<Whole>>()
                .iter(world)
                .next()
        })
        .unwrap_or(Entity::PLACEHOLDER)
}

impl Lines {
    pub fn asks(&mut self, line: LineAsked) {
        if self.asked.len() < MOST_ASKED {
            self.asked.push(line);
        }
    }

    pub const fn are_also_of_who_joined(&mut self, also: bool) {
        self.also_of_who_joined = also;
    }

    pub(crate) fn is_answered(&mut self, answer: Answer) {
        if self.answers.len() >= MOST_ASKED {
            self.answers.remove(0);
        }

        self.answers.push(answer);
    }

    pub fn take_answers(&mut self) -> Vec<Answer> {
        mem::take(&mut self.answers)
    }
}

pub fn what_helps(
    world: &mut World,
    scripting: &Scripting,
    (says, caret): (&str, usize),
    to: Option<&Id>,
) -> Helped {
    let me = whom(world, to);

    world
        .resource::<Lines>()
        .slate
        .helps((world, scripting), (says, caret), me)
}

pub fn lines_are_run(world: &mut World) -> Vec<LineAsked> {
    let mut asked = mem::take(&mut world.resource_mut::<Lines>().asked);

    let is_refused = world.get_resource::<Net>().is_some_and(|net| !net.hosts())
        && !world.resource::<Lines>().also_of_who_joined;

    for line in &asked {
        let answered = (!is_refused).then(|| {
            let me = whom(world, line.to.as_ref());
            let mut slate = mem::take(&mut world.resource_mut::<Lines>().slate);

            let answered = slate.runs(world, &line.says, me);

            world.resource_mut::<Lines>().slate = slate;

            answered
        });

        let gives = answered.as_ref().map_or(Given::RefusedToWhoJoined, given);
        let printed = answered
            .map(|answered| answered.printed)
            .unwrap_or_default();

        world.resource_mut::<Lines>().is_answered(Answer {
            line: line.clone(),
            printed,
            gives,
        });
    }

    if is_refused {
        asked.clear();
    }

    asked
}
