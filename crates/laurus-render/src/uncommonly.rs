use laurus_vk::Switches;

use crate::{error::Result, eye::Readied};

const KNOWS_NO_SHEEN: Switches = Switches::on(4);
const KNOWS_NOTHING_THAT_SEEPS: Switches = Switches::on(5);
pub(crate) const KNOWS_NOTHING_UNCOMMON: Switches = KNOWS_NO_SHEEN.and(KNOWS_NOTHING_THAT_SEEPS);

pub(crate) struct Uncommonly<T> {
    where_some_are: T,
    where_none_is: T,
}

pub(crate) struct Wandered<T> {
    where_light_seeps: T,
    where_some_shine: T,
    where_neither_is: T,
}

impl<T> Uncommonly<T> {
    pub fn made(make: impl Fn(Switches) -> Result<T>) -> Result<Self> {
        Ok(Self {
            where_some_are: make(Switches::NONE)?,
            where_none_is: make(KNOWS_NOTHING_UNCOMMON)?,
        })
    }

    pub const fn by(&self, readied: &Readied) -> &T {
        if readied.shows.sheens || readied.shows.seeps {
            &self.where_some_are
        } else {
            &self.where_none_is
        }
    }
}

impl<T> Wandered<T> {
    pub fn made(make: impl Fn(Switches) -> Result<T>) -> Result<Self> {
        Ok(Self {
            where_light_seeps: make(Switches::NONE)?,
            where_some_shine: make(KNOWS_NOTHING_THAT_SEEPS)?,
            where_neither_is: make(KNOWS_NOTHING_UNCOMMON)?,
        })
    }

    pub const fn by(&self, readied: &Readied) -> &T {
        if readied.shows.seeps {
            &self.where_light_seeps
        } else if readied.shows.sheens {
            &self.where_some_shine
        } else {
            &self.where_neither_is
        }
    }
}
