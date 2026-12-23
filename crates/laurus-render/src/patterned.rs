use laurus_vk::Switches;

use crate::{error::Result, eye::Readied, sheened::KNOWS_NO_SHEEN, weather::KNOWS_NO_WEATHER};

const KNOWS_NO_PATTERN: Switches = Switches::on(6);

pub(crate) struct Patterned<T> {
    within: T,
    without: T,
}

pub(crate) struct Spared<T> {
    whole: T,
    of_patterns_alone: T,
    of_none: T,
}

impl<T> Patterned<T> {
    pub fn made(make: impl Fn(Switches) -> Result<T>) -> Result<Self> {
        Ok(Self {
            within: make(Switches::NONE)?,
            without: make(KNOWS_NO_PATTERN)?,
        })
    }

    pub const fn by(&self, readied: &Readied) -> &T {
        if readied.throws_patterns {
            &self.within
        } else {
            &self.without
        }
    }
}

impl<T> Spared<T> {
    pub fn made(make: impl Fn(Switches) -> Result<T>) -> Result<Self> {
        let neither_weather_nor_a_sheen = KNOWS_NO_WEATHER.and(KNOWS_NO_SHEEN);

        Ok(Self {
            whole: make(Switches::NONE)?,
            of_patterns_alone: make(neither_weather_nor_a_sheen)?,
            of_none: make(neither_weather_nor_a_sheen.and(KNOWS_NO_PATTERN))?,
        })
    }

    pub const fn by(&self, readied: &Readied) -> &T {
        if readied.lookout.is_some() || readied.shows_sheens {
            &self.whole
        } else if readied.throws_patterns {
            &self.of_patterns_alone
        } else {
            &self.of_none
        }
    }
}
