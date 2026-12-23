use laurus_vk::Switches;

use crate::{error::Result, eye::Readied};

pub(crate) const KNOWS_NO_SHEEN: Switches = Switches::on(4);

pub(crate) struct Sheened<T> {
    where_some_shine: T,
    where_none_does: T,
}

impl<T> Sheened<T> {
    pub fn made(make: impl Fn(Switches) -> Result<T>) -> Result<Self> {
        Ok(Self {
            where_some_shine: make(Switches::NONE)?,
            where_none_does: make(KNOWS_NO_SHEEN)?,
        })
    }

    pub const fn by(&self, readied: &Readied) -> &T {
        if readied.shows_sheens {
            &self.where_some_shine
        } else {
            &self.where_none_does
        }
    }
}
