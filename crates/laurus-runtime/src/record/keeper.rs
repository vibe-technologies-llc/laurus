use std::{
    path::PathBuf,
    sync::Arc,
    thread::{self, Builder},
    time::{Duration, Instant},
};

use laurus_asset::write_whole;
use parking_lot::{Condvar, Mutex};

use super::{Contents, text_of};
use crate::error::{Error, Result};

const WRITES_RECORDS: &str = "laurus-record";
const RESTS_FOR: Duration = Duration::from_secs(1);

#[derive(Debug, Default)]
struct Desk {
    unwritten: Option<Arc<Contents>>,
    is_manned: bool,
    is_hurried: bool,
}

#[derive(Debug)]
struct Room {
    path: PathBuf,
    desk: Mutex<Desk>,
    changed: Condvar,
}

#[derive(Debug)]
pub struct Keeper {
    room: Arc<Room>,
}

struct Manned<'a>(&'a Room);

impl Drop for Manned<'_> {
    fn drop(&mut self) {
        if thread::panicking() {
            self.0.desk.lock().is_manned = false;
            self.0.changed.notify_all();
        }
    }
}

impl Room {
    fn writes(&self, contents: &Contents) -> Result<()> {
        write_whole(&self.path, &[text_of(contents).as_bytes()])
            .map_err(|source| Error::Asset { source })
    }

    fn next(&self) -> Option<Arc<Contents>> {
        let mut desk = self.desk.lock();

        let next = desk.unwritten.take();

        desk.is_manned = next.is_some();
        self.changed.notify_all();

        next
    }

    fn could_not(&self, contents: Arc<Contents>) {
        let mut desk = self.desk.lock();

        desk.unwritten.get_or_insert(contents);
        desk.is_manned = false;
        self.changed.notify_all();
    }

    fn rests(&self) {
        let until = Instant::now() + RESTS_FOR;
        let mut desk = self.desk.lock();

        while !desk.is_hurried && !self.changed.wait_until(&mut desk, until).timed_out() {}
    }

    fn writes_what_comes(&self) {
        let _manned = Manned(self);

        while let Some(contents) = self.next() {
            if let Err(error) = self.writes(&contents) {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "what the game recorded is not written yet"
                );
                self.could_not(contents);

                return;
            }

            self.rests();
        }
    }
}

impl Keeper {
    pub fn at(path: PathBuf) -> Self {
        Self {
            room: Arc::new(Room {
                path,
                desk: Mutex::default(),
                changed: Condvar::new(),
            }),
        }
    }

    pub fn takes(&self, contents: Arc<Contents>) {
        let mut desk = self.room.desk.lock();

        desk.unwritten = Some(contents);

        if desk.is_manned {
            return;
        }

        desk.is_manned = true;
        drop(desk);

        let room = Arc::clone(&self.room);
        let writes = Builder::new()
            .name(WRITES_RECORDS.to_owned())
            .spawn(move || room.writes_what_comes());

        if let Err(error) = writes {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "what the game records is written as it ends"
            );
            self.room.desk.lock().is_manned = false;
        }
    }

    pub fn waits_until_written(&self) {
        let mut desk = self.room.desk.lock();

        desk.is_hurried = true;
        self.room.changed.notify_all();

        while desk.is_manned {
            self.room.changed.wait(&mut desk);
        }

        desk.is_hurried = false;

        if let Some(contents) = desk.unwritten.take() {
            drop(desk);

            if let Err(error) = self.room.writes(&contents) {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "what the game recorded could not be written"
                );
                self.room.could_not(contents);
            }
        }
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        self.waits_until_written();
    }
}
