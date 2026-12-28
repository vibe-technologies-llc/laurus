use std::mem;

use bevy_ecs::{entity::Entity, resource::Resource, world::World};
use laurus_core::Asks;
use laurus_input::{Player, Source};
use laurus_interface::{Field, Interface, Stroke, Taken, Toward, in_lines};
use laurus_platform::{Key, Modifiers};
use laurus_scene::{Id, Known};

use super::strokes::stroke_of;
use crate::{
    choices::Ends,
    stories::{Chooses, Picked, Pressed},
};

pub const LONGEST_SAID: usize = 4096;
pub const MOST_GESTURES_IN_A_MOMENT: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gesture {
    Presses(Id),
    PressesTwice(Id),
    PressesSecond(Id),
    Says(String),
    Strikes(String),
    TakesBack {
        before: usize,
        after: usize,
    },
    Answers {
        story: Id,
        answer: Id,
        by: Option<Player>,
    },
    GoesOn(Id),
    Binds(Source),
    GivesUpBinding,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Resource)]
pub struct Gestures {
    pub made: Vec<Gesture>,
    pub has_left_out_a_secret: bool,
}

pub(crate) fn chord_of(name: &str) -> Option<(Key, Modifiers)> {
    let mut held = Modifiers::default();
    let mut parts = name.split('+').collect::<Vec<_>>();

    let key = Key::named(parts.pop()?)?;

    for part in parts {
        match part {
            "Shift" => held.shift = true,
            "Control" => held.control = true,
            "Alt" => held.alt = true,
            _ => return None,
        }
    }

    Some((key, held))
}

fn name_of(stroke: &Stroke) -> Option<&'static str> {
    let name = match stroke {
        Stroke::Goes { toward, chooses } => return Some(name_of_a_way(*toward, *chooses)),
        Stroke::Takes(Taken::Back) => "Backspace",
        Stroke::Takes(Taken::Ahead) => "Delete",
        Stroke::Takes(Taken::WordBack) => "Control+Backspace",
        Stroke::Takes(Taken::WordAhead) => "Control+Delete",
        Stroke::ChoosesAll => "Control+KeyA",
        Stroke::Copies => "Control+Insert",
        Stroke::Cuts => "Shift+Delete",
        Stroke::Breaks => "Enter",
        Stroke::Done => "Control+Enter",
        Stroke::GivesUp => "Escape",

        Stroke::Letter(_)
        | Stroke::Writes(_)
        | Stroke::PastesAt { .. }
        | Stroke::Composes { .. }
        | Stroke::TakesBack { .. }
        | Stroke::AsksOf { .. }
        | Stroke::PressesTwice { .. }
        | Stroke::PressesSecond { .. } => return None,
    };

    Some(name)
}

const fn name_of_a_way(toward: Toward, chooses: bool) -> &'static str {
    let (plain, with_shift) = match toward {
        Toward::Left => ("ArrowLeft", "Shift+ArrowLeft"),
        Toward::Right => ("ArrowRight", "Shift+ArrowRight"),
        Toward::Up => ("ArrowUp", "Shift+ArrowUp"),
        Toward::Down => ("ArrowDown", "Shift+ArrowDown"),
        Toward::PageUp => ("PageUp", "Shift+PageUp"),
        Toward::PageDown => ("PageDown", "Shift+PageDown"),
        Toward::Start => ("Home", "Shift+Home"),
        Toward::End => ("End", "Shift+End"),
        Toward::WordLeft => ("Control+ArrowLeft", "Control+Shift+ArrowLeft"),
        Toward::WordRight => ("Control+ArrowRight", "Control+Shift+ArrowRight"),
        Toward::First => ("Control+Home", "Control+Shift+Home"),
        Toward::Last => ("Control+End", "Control+Shift+End"),
    };

    if chooses { with_shift } else { plain }
}

impl Gesture {
    pub(crate) fn stroke(&self) -> Option<Stroke> {
        match self {
            Self::Presses(id) => Some(Stroke::AsksOf {
                id: id.clone(),
                asks: Asks::ChoosesIt,
            }),
            Self::PressesTwice(id) => Some(Stroke::PressesTwice { id: id.clone() }),
            Self::PressesSecond(id) => Some(Stroke::PressesSecond { id: id.clone() }),
            Self::Says(says) => Some(Stroke::Writes(in_lines(says))),
            Self::Strikes(name) => stroke_of(chord_of(name)?),
            Self::TakesBack { before, after } => Some(Stroke::TakesBack {
                before: *before,
                after: *after,
            }),
            Self::Answers { .. } | Self::GoesOn(_) | Self::Binds(_) | Self::GivesUpBinding => None,
        }
    }

    pub(crate) fn picks(&self) -> Option<Picked> {
        let (story, chooses, by) = match self {
            Self::Answers { story, answer, by } => (story, Chooses::Answer(answer.clone()), *by),
            Self::GoesOn(story) => (story, Chooses::ToGoOn, None),

            Self::Presses(_)
            | Self::PressesTwice(_)
            | Self::PressesSecond(_)
            | Self::Says(_)
            | Self::Strikes(_)
            | Self::TakesBack { .. }
            | Self::Binds(_)
            | Self::GivesUpBinding => return None,
        };

        Some(Picked {
            story: story.clone(),
            chooses,
            by,
            question: None,
        })
    }

    pub(crate) const fn ends(&self) -> Option<Ends> {
        match self {
            Self::Binds(source) => Some(Ends::Picks(*source)),
            Self::GivesUpBinding => Some(Ends::GivesUp),

            Self::Presses(_)
            | Self::PressesTwice(_)
            | Self::PressesSecond(_)
            | Self::Says(_)
            | Self::Strikes(_)
            | Self::TakesBack { .. }
            | Self::Answers { .. }
            | Self::GoesOn(_) => None,
        }
    }
}

fn takes_what_is_secret(interface: &Interface, world: &World) -> bool {
    interface
        .typed_in()
        .and_then(|of| world.get::<Field>(of))
        .is_some_and(|field| field.is_secret)
}

fn takes_what_is_typed(interface: &Interface) -> bool {
    interface.typed_in().is_some() || interface.is_open()
}

impl Gestures {
    pub(crate) fn notes(&mut self, gesture: Gesture) {
        if self.made.len() < MOST_GESTURES_IN_A_MOMENT {
            self.made.push(gesture);
        }
    }

    pub(crate) fn take(&mut self) -> Self {
        mem::take(self)
    }
}

fn notes_of_a_button(world: &mut World, of: Entity, gesture: fn(Id) -> Gesture) -> bool {
    let Some(id) = world.get::<Id>(of).cloned() else {
        return false;
    };

    world.get_resource_or_init::<Gestures>().notes(gesture(id));

    true
}

pub(crate) fn notes_a_press(world: &mut World, of: Entity, is_twice: bool) {
    let gesture = if is_twice {
        Gesture::PressesTwice
    } else {
        Gesture::Presses
    };

    if !notes_of_a_button(world, of, gesture) {
        notes_a_press_of_a_story(world, of);
    }
}

pub(crate) fn notes_a_second_press(world: &mut World, of: Entity) {
    notes_of_a_button(world, of, Gesture::PressesSecond);
}

pub(crate) fn notes_a_press_of_a_story(world: &mut World, of: Entity) {
    let Some(Pressed { story, chooses, .. }) = world.get::<Pressed>(of).cloned() else {
        return;
    };

    if let Some(story) = world.get::<Id>(story).cloned() {
        notes_a_pick(world, story, &chooses, None);
    }
}

pub(crate) fn notes_a_pick(world: &mut World, story: Id, chooses: &Chooses, by: Option<Player>) {
    let gesture = match chooses {
        Chooses::ToGoOn => Gesture::GoesOn(story),
        Chooses::Answer(answer) => Gesture::Answers {
            story,
            answer: answer.clone(),
            by,
        },
    };

    world.get_resource_or_init::<Gestures>().notes(gesture);
}

pub(crate) fn notes_a_stroke(world: &mut World, interface: &Interface, stroke: &Stroke) {
    let pressed = match stroke {
        Stroke::PressesTwice { id } => Some(Gesture::PressesTwice(id.clone())),
        Stroke::PressesSecond { id } => Some(Gesture::PressesSecond(id.clone())),
        _ => None,
    };

    if let Some(pressed) = pressed {
        world.get_resource_or_init::<Gestures>().notes(pressed);

        return;
    }

    let is_secret = takes_what_is_secret(interface, world);

    if let Stroke::AsksOf { id, asks } = stroke {
        let is_secret = world
            .resource::<Known>()
            .entity(id)
            .and_then(|of| world.get::<Field>(of))
            .is_some_and(|field| field.is_secret);
        let mut gathered = world.get_resource_or_init::<Gestures>();

        match asks {
            Asks::ChoosesIt => gathered.notes(Gesture::Presses(id.clone())),

            Asks::Writes(_) if is_secret => gathered.has_left_out_a_secret = true,

            Asks::Writes(says) => {
                gathered.notes(Gesture::Presses(id.clone()));
                gathered.notes(Gesture::Strikes("Control+KeyA".to_owned()));
                gathered.notes(Gesture::Says(says.clone()));
            }

            Asks::StandsOnIt | Asks::SetsItTo(_) | Asks::TakesAStep { .. } => {}
        }

        return;
    }

    if !takes_what_is_typed(interface) {
        return;
    }

    let mut gathered = world.get_resource_or_init::<Gestures>();

    if is_secret {
        gathered.has_left_out_a_secret = true;

        return;
    }

    let said = match stroke {
        Stroke::Letter(letter) => Some(Gesture::Says(letter.to_string())),
        Stroke::Writes(says) | Stroke::PastesAt { says, .. } => Some(Gesture::Says(says.clone())),
        Stroke::TakesBack { before, after } => Some(Gesture::TakesBack {
            before: *before,
            after: *after,
        }),
        stroke => name_of(stroke).map(|name| Gesture::Strikes(name.to_owned())),
    };

    if let Some(said) = said {
        gathered.notes(said);
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::world::World;
    use laurus_interface::{Stroke, Toward};
    use laurus_scene::Id;

    use super::{Gesture, Gestures, chord_of, name_of, notes_a_press, notes_a_second_press};
    use crate::stories::{Chooses, Pressed};

    #[test]
    fn every_stroke_with_a_name_is_made_again_by_that_name() {
        let ways = [
            Toward::Left,
            Toward::Right,
            Toward::Up,
            Toward::Down,
            Toward::PageUp,
            Toward::PageDown,
            Toward::Start,
            Toward::End,
            Toward::WordLeft,
            Toward::WordRight,
            Toward::First,
            Toward::Last,
        ];
        let goes = ways
            .into_iter()
            .flat_map(|toward| [false, true].map(|chooses| Stroke::Goes { toward, chooses }));
        let others = [
            Stroke::ChoosesAll,
            Stroke::Copies,
            Stroke::Cuts,
            Stroke::Breaks,
            Stroke::Done,
            Stroke::GivesUp,
        ];

        for stroke in goes.chain(others) {
            let name = name_of(&stroke).expect("a name");
            let again = Gesture::Strikes(name.to_owned()).stroke();

            assert_eq!(again, Some(stroke), "{name}");
        }
    }

    #[test]
    fn a_chord_of_a_word_that_is_no_key_is_none() {
        assert!(chord_of("Control+KeyA").is_some());
        assert!(chord_of("Super+KeyA").is_none());
        assert!(chord_of("Control+nothing").is_none());
        assert!(chord_of("").is_none());
    }

    #[test]
    fn a_button_with_no_id_keeps_its_pick_when_pressed_twice_and_leaves_no_second_press() {
        let mut world = World::new();

        let id = Id::new("talk").expect("an id");
        let story = world.spawn(id.clone()).id();
        let button = world
            .spawn(Pressed {
                story,
                question: 0,
                chooses: Chooses::ToGoOn,
            })
            .id();

        notes_a_press(&mut world, button, true);
        notes_a_second_press(&mut world, button);

        assert_eq!(world.resource::<Gestures>().made, [Gesture::GoesOn(id)]);
    }
}
