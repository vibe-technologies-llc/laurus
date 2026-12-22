use bevy_ecs::{entity::Entity, world::World};
use laurus_core::{Asking, ReadId, Reading};
use laurus_interface::Stroke;
use laurus_platform::{ActionRequest, Reader as _, TreeUpdate};
use laurus_scene::Id;

use crate::{
    backend::Reader,
    error::{Error, Result},
    interface::Strokes,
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

    pub fn tells_a_tree(&mut self, tree: TreeUpdate) {
        self.reader.reads_a_tree(tree);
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

pub(crate) fn is_asked_of(world: &mut World, asking: Asking) {
    let ReadId(bits) = asking.of;
    let id = Entity::try_from_bits(bits)
        .and_then(|of| world.get::<Id>(of))
        .cloned();

    if let Some(id) = id {
        world.resource_mut::<Strokes>().makes(Stroke::AsksOf {
            id,
            asks: asking.what,
        });
    }
}
