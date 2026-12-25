use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
    thread::Builder,
};

use parking_lot::{Condvar, Mutex};

use super::{
    past::Past,
    run::{Run, Stretch},
};
use crate::{
    course::Makes,
    error::{Error, Result},
};

const LOOKS_BACK: &str = "laurus-rerun";

pub(crate) struct Arrived {
    to: u64,
    pub how: Result<Box<Past>>,
}

struct Way {
    stretch: Stretch,
    to: u64,
}

#[derive(Default)]
struct Desk {
    wished: Option<Way>,
    heads_for: Option<u64>,
    arrived: Option<Arrived>,
    is_left: bool,
}

#[derive(Default)]
struct Room {
    desk: Mutex<Desk>,
    changed: Condvar,
}

pub(crate) struct Goer {
    room: Arc<Room>,
}

impl Way {
    fn begins_from(run: &Run, to: u64) -> Option<Self> {
        let of = run.stretch_of(to)?;

        Some(Self {
            stretch: run.stretches[of].clone(),
            to,
        })
    }

    fn leads_through(&self, past: &Past) -> bool {
        (self.stretch.first..=self.to).contains(&past.frame())
    }

    fn begun(&self, makes: &Makes) -> Result<Past> {
        Past::begun(&self.stretch.footing, self.stretch.first, makes)
    }
}

impl Room {
    fn waits_for_a_wish(&self) -> Option<Way> {
        let mut desk = self.desk.lock();

        loop {
            if desk.is_left {
                return None;
            }

            if let Some(way) = desk.wished.take() {
                return Some(way);
            }

            self.changed.wait(&mut desk);
        }
    }

    fn is_asked_otherwise(&self) -> bool {
        let desk = self.desk.lock();

        desk.is_left || desk.wished.is_some() || desk.heads_for.is_none()
    }

    fn arrives(&self, to: u64, how: Result<Past>) {
        let mut desk = self.desk.lock();

        if desk.wished.is_some() || desk.heads_for != Some(to) {
            return;
        }

        desk.heads_for = None;
        desk.arrived = Some(Arrived {
            to,
            how: how.map(Box::new),
        });
        self.changed.notify_all();
    }

    fn goes(&self, makes: &Makes) {
        let mut left_on_the_way: Option<Past> = None;

        while let Some(way) = self.waits_for_a_wish() {
            let begun = match left_on_the_way.take() {
                Some(past) if way.leads_through(&past) => Ok(past),
                _ => way.begun(makes),
            };
            let mut past = match begun {
                Ok(past) => past,

                Err(error) => {
                    self.arrives(way.to, Err(error));

                    continue;
                }
            };

            while past.frame() < way.to
                && !self.is_asked_otherwise()
                && past.is_led_on_by(way.stretch.shot(past.frame() + 1))
            {}

            if past.frame() == way.to {
                self.arrives(way.to, Ok(past));
            } else if self.is_asked_otherwise() {
                left_on_the_way = Some(past);
            } else {
                self.arrives(way.to, Err(Error::NothingToLookBackFrom));
            }
        }
    }
}

impl Goer {
    pub fn begin(makes: Makes) -> Result<Self> {
        let room = Arc::new(Room::default());
        let shared = Arc::clone(&room);

        Builder::new()
            .name(LOOKS_BACK.to_owned())
            .spawn(move || {
                while catch_unwind(AssertUnwindSafe(|| shared.goes(&makes))).is_err() {
                    let to = shared.desk.lock().heads_for;

                    if let Some(to) = to {
                        shared.arrives(to, Err(Error::LookingBackBrokeOff));
                    }
                }
            })
            .map_err(|source| Error::NoThreadToLookBackOn { source })?;

        Ok(Self { room })
    }

    pub fn goes_to(&self, run: &Run, to: u64) {
        let mut desk = self.room.desk.lock();

        desk.wished = Way::begins_from(run, to);
        desk.heads_for = desk.wished.as_ref().map(|way| way.to);
        desk.arrived = None;
        self.room.changed.notify_all();
    }

    pub fn is_called_off(&self) {
        let mut desk = self.room.desk.lock();

        desk.wished = None;
        desk.heads_for = None;
        desk.arrived = None;
    }

    pub fn heads_for(&self) -> Option<u64> {
        self.room.desk.lock().heads_for
    }

    pub fn is_going_to(&self, to: u64) -> bool {
        let desk = self.room.desk.lock();

        desk.heads_for == Some(to) || desk.arrived.as_ref().is_some_and(|there| there.to == to)
    }

    pub fn takes_who_arrived(&self) -> Option<Arrived> {
        self.room.desk.lock().arrived.take()
    }

    #[cfg(test)]
    pub fn waits_until_there(&self) -> Option<Arrived> {
        let mut desk = self.room.desk.lock();

        while desk.arrived.is_none() && desk.heads_for.is_some() {
            self.room.changed.wait(&mut desk);
        }

        desk.arrived.take()
    }
}

impl Drop for Goer {
    fn drop(&mut self) {
        self.room.desk.lock().is_left = true;
        self.room.changed.notify_all();
    }
}
