use std::{
    any::Any,
    collections::VecDeque,
    mem,
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    path::PathBuf,
    sync::Arc,
    thread::Builder,
};

use bevy_ecs::entity::Entity;
use laurus_scene::Id;
use parking_lot::{Condvar, Mutex, MutexGuard};

use super::taking::Taken;
use crate::error::Result;

const WRITES_SAVES: &str = "laurus-save";
const MOST_WAITING: usize = 8;

pub struct Order {
    pub slot: Id,
    pub path: PathBuf,
    pub by: Vec<Entity>,
    pub taken: Taken,
}

pub struct Went {
    pub slot: Id,
    pub by: Vec<Entity>,
    pub how: Result<()>,
}

#[derive(Default)]
struct Desk {
    waiting: VecDeque<Order>,
    written: Option<(Id, Vec<Entity>)>,
    is_manned: bool,
    went: Vec<Went>,
    broke: Option<Box<dyn Any + Send>>,
}

#[derive(Default)]
struct Room {
    desk: Mutex<Desk>,
    changed: Condvar,
}

#[derive(Default)]
pub struct Scribe {
    room: Arc<Room>,
}

impl Desk {
    fn is_at(&self, slot: &Id) -> bool {
        self.written.as_ref().is_some_and(|(of, _)| of == slot)
            || self.waiting.iter().any(|order| order.slot == *slot)
    }

    fn puts_last(&mut self, mut order: Order) {
        let before = self
            .waiting
            .iter()
            .position(|waiting| waiting.slot == order.slot);

        if let Some(before) = before.and_then(|before| self.waiting.remove(before)) {
            order.by.extend(before.by);
            order.by.sort_unstable();
            order.by.dedup();
        }

        self.waiting.push_back(order);
    }
}

impl Room {
    fn wait_while(&self, waits: impl Fn(&Desk) -> bool) -> MutexGuard<'_, Desk> {
        let mut desk = self.desk.lock();

        while desk.is_manned && waits(&desk) {
            self.changed.wait(&mut desk);
        }

        desk
    }

    fn next(&self) -> Option<Order> {
        let mut desk = self.desk.lock();

        let next = desk.waiting.pop_front();

        desk.is_manned = next.is_some();
        desk.written = next
            .as_ref()
            .map(|order| (order.slot.clone(), order.by.clone()));
        drop(desk);
        self.changed.notify_all();

        next
    }

    fn is_written(&self, how: std::thread::Result<Result<()>>) {
        let mut desk = self.desk.lock();

        let Some((slot, by)) = desk.written.take() else {
            return;
        };

        match how {
            Ok(how) => desk.went.push(Went { slot, by, how }),
            Err(broke) => desk.broke = Some(broke),
        }
    }

    fn write_all(&self) {
        while let Some(Order { path, taken, .. }) = self.next() {
            let how = catch_unwind(AssertUnwindSafe(|| taken.written_to(&path)));

            self.is_written(how);
        }
    }
}

impl Scribe {
    pub fn takes(&self, order: Order) {
        let mut desk = self
            .room
            .wait_while(|desk| desk.waiting.len() >= MOST_WAITING && !desk.is_at(&order.slot));

        desk.puts_last(order);

        if mem::replace(&mut desk.is_manned, true) {
            return;
        }

        drop(desk);

        let room = Arc::clone(&self.room);
        let writes = Builder::new()
            .name(WRITES_SAVES.to_owned())
            .spawn(move || room.write_all());

        if let Err(error) = writes {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "a save is written while the frame waits"
            );
            self.room.write_all();
        }
    }

    pub fn waits_for(&self, slot: &Id) {
        drop(self.room.wait_while(|desk| desk.is_at(slot)));
    }

    pub fn waits_for_all(&self) {
        drop(self.room.wait_while(|_| true));
    }

    pub fn tells_nobody(&self) {
        let mut desk = self.room.desk.lock();

        let desk = &mut *desk;

        desk.waiting
            .iter_mut()
            .map(|order| &mut order.by)
            .chain(desk.written.as_mut().map(|(_, by)| by))
            .chain(desk.went.iter_mut().map(|went| &mut went.by))
            .for_each(Vec::clear);
    }

    pub fn take_how_it_went(&self) -> Vec<Went> {
        let mut desk = self.room.desk.lock();

        if let Some(broke) = desk.broke.take() {
            drop(desk);
            resume_unwind(broke);
        }

        mem::take(&mut desk.went)
    }
}

impl Drop for Scribe {
    fn drop(&mut self) {
        self.waits_for_all();
    }
}
