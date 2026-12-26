use std::mem;

use bevy_ecs::{entity::Entity, world::World};
use laurus_core::{Asking, ReadId, Reading};
use laurus_interface::{Interface, Stroke};
use laurus_platform::{ActionRequest, Placed, Reader as _, TreeUpdate, Trees, WHAT_IS_PLAYED};
use laurus_scene::Id;

use crate::{
    backend::{Reader, asked_by, tree_within},
    error::{Error, Result},
    interface::{Keyboard, Strokes, Wishes},
    stage::Stage,
};

pub struct Aloud {
    reader: Reader,
    title: String,
    told: Option<Reading>,
    has_the_keyboard: bool,
}

impl Aloud {
    pub fn open(title: &str) -> Result<Self> {
        let reader = Reader::open().map_err(|source| Error::ScreenReader { source })?;

        Ok(Self {
            reader,
            title: title.to_owned(),
            told: None,
            has_the_keyboard: false,
        })
    }

    pub(crate) fn take_what_is_asked(&mut self) -> Vec<Asking> {
        self.reader.take_what_is_asked()
    }

    pub fn is_asked_of_the_tree(&mut self) -> Option<Vec<ActionRequest>> {
        self.reader
            .is_listening()
            .then(|| self.reader.take_what_is_asked_of_the_tree())
    }

    pub fn tells_trees(&mut self, trees: Trees) {
        self.reader.reads_trees(trees);
    }

    pub fn has_the_keyboard(&mut self, has: bool) {
        if self.has_the_keyboard != has {
            self.has_the_keyboard = has;
            self.reader.has_the_keyboard(has);
        }
    }

    pub(crate) fn tells(&mut self, reads: impl FnOnce(String) -> Reading) {
        if !self.reader.is_listening() {
            self.told = None;

            return;
        }

        let reading = reads(self.title.clone());

        if self.told.as_ref() != Some(&reading) {
            self.reader.reads(reading.clone());
            self.told = Some(reading);
        }
    }
}

#[derive(Debug, Default)]
pub struct Overheard {
    stood_on: Option<ReadId>,
}

impl Overheard {
    pub fn reads(&mut self, stage: &Stage, named: &str, placed: Placed) -> TreeUpdate {
        let reading = stage.reads(named.to_owned());
        let stood_on_before = mem::replace(&mut self.stood_on, reading.stands_on);

        tree_within(&reading, stood_on_before, WHAT_IS_PLAYED, placed)
    }
}

pub fn is_asked_of_what_is_played(stage: &mut Stage, request: ActionRequest) {
    if let Some(asking) = asked_by(request) {
        stage.is_asked(&asking);
    }
}

pub(crate) fn reads_the_game(world: &World, title: String) -> Reading {
    let mut reading = world.resource::<Interface>().reads(world, title);

    if let Some(keyboard) = world.resource::<Keyboard>().reads() {
        reading.parts.extend(keyboard.parts);
        reading.tops.extend(keyboard.tops);
        reading.stands_on = keyboard.stands_on.or(reading.stands_on);
    }

    reading
}

pub(crate) fn is_asked_of(world: &mut World, asking: Asking) {
    let typed = world.resource_mut::<Keyboard>().is_asked(&asking);

    if let Some(typed) = typed {
        for stroke in typed {
            world.resource_mut::<Strokes>().makes(stroke);
        }

        return;
    }

    let ReadId(bits) = asking.of;
    let Some(of) = Entity::try_from_bits(bits).filter(|of| world.get_entity(*of).is_ok()) else {
        return;
    };

    if let Some(id) = world.get::<Id>(of).cloned() {
        world.resource_mut::<Strokes>().makes(Stroke::AsksOf {
            id,
            asks: asking.what,
        });
    } else {
        world.resource_mut::<Wishes>().asks(of, asking.what);
    }
}
