use std::collections::BTreeMap;

use glam::DVec3;

const LEAST_TIMES: f64 = 0.01;
const MOST_TIMES: f64 = 1000.0;
const TIMES_UNTIL_ONE_IS_OFF: f64 = 1e4;

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Footing(u8);

pub type Underfoot<'a> = &'a (dyn Fn(DVec3) -> Footing + Sync);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Toll {
    Times(f64),
    Never,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tolls(BTreeMap<Footing, Toll>);

impl Footing {
    pub const PLAIN: Self = Self(0);
    pub const MOST: usize = 254;

    pub fn numbered(number: usize) -> Option<Self> {
        (number <= Self::MOST).then_some(Self(number as u8))
    }

    pub const fn number(self) -> usize {
        self.0 as usize
    }
}

impl Tolls {
    pub fn costs(&mut self, footing: Footing, toll: Toll) {
        let toll = match toll {
            Toll::Times(times) if times.is_finite() => {
                Toll::Times(times.clamp(LEAST_TIMES, MOST_TIMES))
            }

            Toll::Times(_) => Toll::Times(1.0),
            Toll::Never => Toll::Never,
        };

        self.0.insert(footing, toll);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn has_never(&self) -> bool {
        self.0.values().any(|toll| *toll == Toll::Never)
    }

    pub fn allows(&self, footing: Footing) -> bool {
        self.0.get(&footing) != Some(&Toll::Never)
    }

    pub(crate) fn times(&self, footing: Footing) -> f64 {
        match self.0.get(&footing) {
            None => 1.0,
            Some(Toll::Times(times)) => *times,
            Some(Toll::Never) => TIMES_UNTIL_ONE_IS_OFF,
        }
    }

    pub(crate) fn least_of(&self, laid: impl Fn(Footing) -> bool) -> f64 {
        self.0
            .iter()
            .filter(|(footing, _)| laid(**footing))
            .map(|(footing, _)| self.times(*footing))
            .fold(1.0, f64::min)
    }
}
