use std::{
    any::Any,
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs, io, mem,
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    path::{Path, PathBuf},
    sync::Arc,
    thread::Builder,
};

use bevy_ecs::entity::Entity;
use laurus_asset::write_whole;
use laurus_core::span;
use laurus_render::{Likeness, LikenessId};
use laurus_scene::Id;
use parking_lot::{Condvar, Mutex, MutexGuard};

use super::taking::Taken;
use crate::{
    capture::as_png,
    error::{Error, Result},
};

const WRITES_SAVES: &str = "laurus-save";
const MOST_WAITING: usize = 8;

pub struct Order {
    pub slot: Id,
    pub path: PathBuf,
    pub picture: PathBuf,
    pub likeness: Option<LikenessId>,
    pub by: Vec<Entity>,
    pub taken: Taken,
}

pub struct Went {
    pub slot: Id,
    pub by: Vec<Entity>,
    pub how: Result<()>,
}

struct Writing {
    slot: Id,
    by: Vec<Entity>,
    is_there: bool,
}

#[derive(Default)]
struct Desk {
    waiting: VecDeque<Order>,
    writing: Option<Writing>,
    coming: BTreeSet<LikenessId>,
    landed: BTreeMap<LikenessId, Arc<Likeness>>,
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
    fn waits_at(&self, slot: &Id) -> bool {
        self.waiting.iter().any(|order| order.slot == *slot)
    }

    fn is_at(&self, slot: &Id) -> bool {
        self.waits_at(slot)
            || self
                .writing
                .as_ref()
                .is_some_and(|writing| writing.slot == *slot)
    }

    fn lacks(&self, slot: &Id) -> bool {
        self.waits_at(slot)
            || self
                .writing
                .as_ref()
                .is_some_and(|writing| writing.slot == *slot && !writing.is_there)
    }

    fn has_no_room_for(&self, slot: &Id) -> bool {
        self.waiting.len() >= MOST_WAITING && !self.waits_at(slot)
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

        self.coming.extend(
            order
                .likeness
                .filter(|likeness| !self.landed.contains_key(likeness)),
        );
        self.waiting.push_back(order);
    }

    fn lets_go_of_likenesses_of_nothing(&mut self) {
        let Self {
            waiting,
            coming,
            landed,
            ..
        } = self;
        let is_of_one = |id: &LikenessId| waiting.iter().any(|order| order.likeness == Some(*id));

        coming.retain(is_of_one);
        landed.retain(|id, _| is_of_one(id));
    }
}

fn is_pictured(picture: &Path, likeness: Option<&Likeness>) -> Result<()> {
    if let Some(likeness) = likeness {
        let bytes = as_png(&likeness.pixels(), likeness.size, false)?;

        return write_whole(picture, &[&bytes]).map_err(|source| Error::Asset { source });
    }

    match fs::remove_file(picture) {
        Err(source) if source.kind() != io::ErrorKind::NotFound => Err(Error::TakingAPictureAway {
            path: picture.to_owned(),
            source,
        }),

        _ => Ok(()),
    }
}

fn pictures(picture: &Path, likeness: Option<&Likeness>) {
    if let Err(error) = is_pictured(picture, likeness) {
        tracing::warn!(
            error = &error as &dyn std::error::Error,
            "a save has no picture of its own"
        );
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

    fn gives_up_likenesses(&self) {
        self.desk.lock().coming.clear();
        self.changed.notify_all();
    }

    fn next(&self) -> Option<Order> {
        let mut desk = self.desk.lock();

        desk.lets_go_of_likenesses_of_nothing();

        let next = desk.waiting.pop_front();

        desk.is_manned = next.is_some();
        desk.writing = next.as_ref().map(|order| Writing {
            slot: order.slot.clone(),
            by: order.by.clone(),
            is_there: false,
        });
        drop(desk);
        self.changed.notify_all();

        next
    }

    fn once_landed(&self, likeness: LikenessId) -> Option<Arc<Likeness>> {
        let desk = self.wait_while(|desk| desk.coming.contains(&likeness));

        desk.landed.get(&likeness).cloned()
    }

    fn writes(&self, order: Order) -> Result<()> {
        order.taken.written_to(&order.path)?;
        pictures(&order.picture, None);

        if let Some(writing) = &mut self.desk.lock().writing {
            writing.is_there = true;
        }

        self.changed.notify_all();

        if let Some(likeness) = order.likeness.and_then(|id| self.once_landed(id)) {
            pictures(&order.picture, Some(&likeness));
        }

        Ok(())
    }

    fn write_all(&self) {
        while let Some(order) = self.next() {
            let _writes = span("write a save");
            let how = catch_unwind(AssertUnwindSafe(|| self.writes(order)));
            let mut desk = self.desk.lock();

            match (desk.writing.take(), how) {
                (Some(Writing { slot, by, .. }), Ok(how)) => desk.went.push(Went { slot, by, how }),
                (_, Err(broke)) => desk.broke = Some(broke),
                (None, Ok(_)) => {}
            }
        }
    }
}

impl Scribe {
    pub fn takes(&self, order: Order) {
        if self.room.desk.lock().has_no_room_for(&order.slot) {
            self.room.gives_up_likenesses();
        }

        let mut desk = self
            .room
            .wait_while(|desk| desk.has_no_room_for(&order.slot));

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
            self.room.gives_up_likenesses();
            self.room.write_all();
        }
    }

    pub fn is_shown(&self, likeness: Likeness) {
        let mut desk = self.room.desk.lock();

        if desk.coming.remove(&likeness.id) {
            desk.landed.insert(likeness.id, Arc::new(likeness));
            drop(desk);
            self.room.changed.notify_all();
        }
    }

    pub fn waits_until_there(&self, slot: &Id) {
        drop(self.room.wait_while(|desk| desk.lacks(slot)));
    }

    pub fn waits_until_done_with(&self, slot: &Id) {
        if self.room.desk.lock().is_at(slot) {
            self.room.gives_up_likenesses();
        }

        drop(self.room.wait_while(|desk| desk.is_at(slot)));
    }

    pub fn waits_for_all(&self) {
        self.room.gives_up_likenesses();

        drop(self.room.wait_while(|_| true));
    }

    pub fn tells_nobody(&self) {
        let mut desk = self.room.desk.lock();

        let desk = &mut *desk;

        desk.waiting
            .iter_mut()
            .map(|order| &mut order.by)
            .chain(desk.writing.as_mut().map(|writing| &mut writing.by))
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
