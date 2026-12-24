use laurus_vk::{Switches, shader::Entry};

use crate::{error::Result, eye::Readied};

const KNOWS_NO_SHEEN: Switches = Switches::on(4);
const KNOWS_NOTHING_THAT_SEEPS: Switches = Switches::on(5);
const KNOWS_NOTHING_POLISHED: Switches = Switches::on(7);
pub(crate) const KNOWS_NOTHING_UNCOMMON: Switches = KNOWS_NO_SHEEN
    .and(KNOWS_NOTHING_THAT_SEEPS)
    .and(KNOWS_NOTHING_POLISHED);

pub(crate) struct Uncommonly<T> {
    where_some_are: T,
    where_none_is: T,
}

pub(crate) struct Wandered<T> {
    where_light_seeps: T,
    where_some_shine: T,
    where_neither_is: T,
}

pub(crate) struct Entries {
    pub where_light_seeps: &'static Entry,
    pub where_none_does: &'static Entry,
}

pub(crate) struct Walked<T> {
    where_light_seeps: T,
    where_none_does: T,
}

impl<T> Uncommonly<T> {
    pub fn made(make: impl Fn(Switches) -> Result<T>) -> Result<Self> {
        Ok(Self {
            where_some_are: make(Switches::NONE)?,
            where_none_is: make(KNOWS_NOTHING_UNCOMMON)?,
        })
    }

    pub const fn by(&self, readied: &Readied) -> &T {
        if readied.shows.is_anything() {
            &self.where_some_are
        } else {
            &self.where_none_is
        }
    }
}

impl<T> Walked<T> {
    pub fn made(
        entries: &Entries,
        make: impl Fn(&'static Entry, Switches) -> Result<T>,
    ) -> Result<Self> {
        Ok(Self {
            where_light_seeps: make(entries.where_light_seeps, Switches::NONE)?,
            where_none_does: make(entries.where_none_does, KNOWS_NOTHING_THAT_SEEPS)?,
        })
    }

    pub const fn by(&self, readied: &Readied) -> &T {
        if readied.shows.seeps {
            &self.where_light_seeps
        } else {
            &self.where_none_does
        }
    }
}

impl<T> Wandered<T> {
    pub fn made(
        entries: &Entries,
        make: impl Fn(&'static Entry, Switches) -> Result<T>,
    ) -> Result<Self> {
        Ok(Self {
            where_light_seeps: make(entries.where_light_seeps, Switches::NONE)?,
            where_some_shine: make(entries.where_none_does, KNOWS_NOTHING_THAT_SEEPS)?,
            where_neither_is: make(entries.where_none_does, KNOWS_NOTHING_UNCOMMON)?,
        })
    }

    pub const fn by(&self, readied: &Readied) -> &T {
        if readied.shows.seeps {
            &self.where_light_seeps
        } else if readied.shows.is_anything() {
            &self.where_some_shine
        } else {
            &self.where_neither_is
        }
    }
}
