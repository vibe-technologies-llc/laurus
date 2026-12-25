use std::{
    mem,
    path::PathBuf,
    sync::mpsc::{Receiver, TryRecvError, channel},
    thread::Builder,
};

use laurus_runtime::{Folders, Uses};

use crate::error::{Error, Result};

const CHECKER: &str = "laurus-checker";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsItStands {
    pub place: PathBuf,
    pub folders: Folders,
    pub listing: u64,
    pub changes: u64,
}

struct Going {
    of: AsItStands,
    came: Receiver<laurus_runtime::Result<Uses>>,
}

struct Known {
    of: AsItStands,
    is: Result<Uses>,
}

#[derive(Default)]
pub struct Checking {
    is_wanted: bool,
    now: Option<AsItStands>,
    going: Option<Going>,
    known: Option<Known>,
    times_known: u64,
}

impl Checking {
    pub const fn is_looked_at(&mut self) {
        self.is_wanted = true;
    }

    pub fn follows(&mut self, now: Option<AsItStands>) {
        let is_wanted = mem::take(&mut self.is_wanted);
        let is_elsewhere = |of: &AsItStands| {
            now.as_ref()
                .is_none_or(|now| (&now.place, &now.folders) != (&of.place, &of.folders))
        };

        if self
            .known
            .as_ref()
            .is_some_and(|known| is_elsewhere(&known.of))
        {
            self.known = None;
        }

        if self
            .going
            .as_ref()
            .is_some_and(|going| is_elsewhere(&going.of))
        {
            self.going = None;
        }

        self.now = now;
        self.hears();

        if is_wanted && !self.is_as_it_stands() && self.going.is_none() {
            self.begins();
        }
    }

    fn begins(&mut self) {
        let Some(of) = self.now.clone() else {
            return;
        };
        let (says, came) = channel();
        let (place, folders) = (of.place.clone(), of.folders.clone());

        let begun = Builder::new().name(CHECKER.to_owned()).spawn(move || {
            says.send(Uses::of(&place, &folders)).ok();
        });

        match begun {
            Ok(_) => self.going = Some(Going { of, came }),
            Err(source) => self.knows(of, Err(Error::CheckerNotStarted { source })),
        }
    }

    fn hears(&mut self) {
        let Some(going) = &self.going else {
            return;
        };

        let is = match going.came.try_recv() {
            Ok(is) => is.map_err(|source| Error::Checking {
                place: going.of.place.clone(),
                source: Box::new(source),
            }),

            Err(TryRecvError::Empty) => return,

            Err(TryRecvError::Disconnected) => Err(Error::CheckerStopped {
                place: going.of.place.clone(),
            }),
        };

        if let Some(Going { of, .. }) = self.going.take() {
            self.knows(of, is);
        }
    }

    fn knows(&mut self, of: AsItStands, is: Result<Uses>) {
        self.known = Some(Known { of, is });
        self.times_known += 1;
    }

    pub fn is_as_it_stands(&self) -> bool {
        self.known.as_ref().map(|known| &known.of) == self.now.as_ref()
    }

    pub fn is_awaited(&self) -> bool {
        self.going.is_some() || self.is_wanted && !self.is_as_it_stands()
    }

    pub fn known(&self) -> Option<&Result<Uses>> {
        self.known.as_ref().map(|known| &known.is)
    }

    pub const fn times_known(&self) -> u64 {
        self.times_known
    }
}
