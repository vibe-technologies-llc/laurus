use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread::{Builder, JoinHandle},
    time::{Duration, Instant},
};

use parking_lot::Mutex;

use super::{
    Packed,
    listening::{Listening, Live},
};
use crate::{
    error::{Error, Result},
    mouth::Mouth,
};

const LISTENS: &str = "laurus-voices";
const TURNS_EVERY: Duration = Duration::from_millis(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TalkerId(u64);

enum Told {
    Begins(TalkerId, Box<Listening>),
    Said(TalkerId, Packed),
    IsOver(TalkerId),
}

struct Known {
    mouth: Arc<Mutex<Mouth>>,
    shows_lips: Arc<AtomicBool>,
}

#[derive(Default)]
struct Heeding {
    each: BTreeMap<TalkerId, Box<Listening>>,
}

enum Turned {
    ByAThread(#[expect(dead_code)] JoinHandle<()>),
    ByHand(Receiver<Told>, Heeding),
}

pub struct Talkers {
    tells: Sender<Told>,
    known: BTreeMap<TalkerId, Known>,
    given: u64,
    turned: Turned,
}

impl Heeding {
    fn takes(&mut self, told: Told) {
        match told {
            Told::Begins(id, listening) => {
                self.each.insert(id, listening);
            }

            Told::Said(id, packed) => {
                if let Some(listening) = self.each.get_mut(&id) {
                    listening.hears(packed);
                }
            }

            Told::IsOver(id) => {
                self.each.remove(&id);
            }
        }
    }

    fn turns(&mut self, passed: Duration) {
        self.each.retain(|_, listening| !listening.is_let_go());

        for listening in self.each.values_mut() {
            listening.turns(passed);
        }
    }

    fn goes_on(mut self, told: &Receiver<Told>) {
        let mut last = Instant::now();

        loop {
            if self.each.is_empty() {
                let Ok(told) = told.recv() else {
                    return;
                };

                self.takes(told);
                last = Instant::now();
            }

            let due = last + TURNS_EVERY;

            loop {
                match told.recv_timeout(due.saturating_duration_since(Instant::now())) {
                    Ok(told) => self.takes(told),
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }

            let now = Instant::now();

            self.turns(now.duration_since(last));
            last = now;
        }
    }
}

impl Talkers {
    pub fn new() -> Result<Self> {
        let (tells, told) = channel();

        let thread = Builder::new()
            .name(LISTENS.to_owned())
            .spawn(move || Heeding::default().goes_on(&told))
            .map_err(|source| Error::NoThreadForVoices { source })?;

        Ok(Self::over(tells, Turned::ByAThread(thread)))
    }

    pub fn turned_by_hand() -> Self {
        let (tells, told) = channel();

        Self::over(tells, Turned::ByHand(told, Heeding::default()))
    }

    const fn over(tells: Sender<Told>, turned: Turned) -> Self {
        Self {
            tells,
            known: BTreeMap::new(),
            given: 0,
            turned,
        }
    }

    pub fn begins(&mut self) -> Result<(TalkerId, Live)> {
        let mouth = Arc::default();
        let shows_lips = Arc::default();

        let (listening, live) = Listening::new(Arc::clone(&mouth), Arc::clone(&shows_lips))?;

        self.given += 1;

        let id = TalkerId(self.given);

        self.known.insert(id, Known { mouth, shows_lips });
        self.tells.send(Told::Begins(id, Box::new(listening))).ok();

        Ok((id, live))
    }

    pub fn says(&self, id: TalkerId, packed: Packed) {
        self.tells.send(Told::Said(id, packed)).ok();
    }

    pub fn is_over(&mut self, id: TalkerId) {
        self.known.remove(&id);
        self.tells.send(Told::IsOver(id)).ok();
    }

    pub fn mouth_of(&self, id: TalkerId) -> Mouth {
        self.known
            .get(&id)
            .map_or(Mouth::REST, |known| *known.mouth.lock())
    }

    pub fn shows_lips_of(&self, id: TalkerId, shows: bool) {
        if let Some(known) = self.known.get(&id) {
            known.shows_lips.store(shows, Ordering::Relaxed);
        }
    }

    pub fn turns(&mut self, passed: Duration) {
        if let Turned::ByHand(told, heeding) = &mut self.turned {
            for told in told.try_iter() {
                heeding.takes(told);
            }

            heeding.turns(passed);
        }
    }
}
