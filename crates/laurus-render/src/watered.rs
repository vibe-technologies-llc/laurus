use laurus_vk::Switches;

use crate::{error::Result, eye::Readied, rays::Either, weather::KNOWS_NO_WEATHER};

const KNOWS_ONE_WATER_AT_MOST: Switches = Switches::on(2);

pub(crate) struct Watered<T> {
    of_waters_that_meet: T,
    of_one_at_most: T,
}

pub(crate) struct Bouncing {
    in_weather: Either,
    in_none: Watered<Either>,
}

impl<T> Watered<T> {
    pub fn made(make: impl Fn(Switches) -> Result<T>) -> Result<Self> {
        Ok(Self {
            of_waters_that_meet: make(Switches::NONE)?,
            of_one_at_most: make(KNOWS_ONE_WATER_AT_MOST)?,
        })
    }

    pub const fn by(&self, readied: &Readied) -> &T {
        if readied.are_waters_met {
            &self.of_waters_that_meet
        } else {
            &self.of_one_at_most
        }
    }
}

impl Bouncing {
    pub fn made(make: impl Fn(Switches) -> Result<Either>) -> Result<Self> {
        Ok(Self {
            in_weather: make(Switches::NONE)?,
            in_none: Watered::made(|switches| make(switches.and(KNOWS_NO_WEATHER)))?,
        })
    }

    pub const fn by(&self, readied: &Readied) -> &Either {
        if readied.lookout.is_some() {
            &self.in_weather
        } else {
            self.in_none.by(readied)
        }
    }
}
