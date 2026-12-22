use std::{
    mem,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, Builder, JoinHandle},
    time::Duration,
};

use accesskit::{ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, TreeUpdate};
use accesskit_unix::Adapter;
use laurus_core::{Asking, ReadId, Reading};
use laurus_platform::Trees;
use parking_lot::{Condvar, Mutex};

use crate::{
    error::{Error, Result},
    grafting::{Grafting, Turn},
    told::{asked_by, tree_of},
};

const TELLS_A_READER: &str = "laurus-reader";
const BETWEEN_TELLINGS: Duration = Duration::from_millis(50);
const MOST_ASKED_BETWEEN_FRAMES: usize = 64;

#[derive(Clone)]
enum Telling {
    Reading(Arc<Reading>),
    Trees(Arc<Trees>),
}

#[derive(Default)]
struct ToTell {
    telling: Option<Telling>,
    is_due: bool,
    has_the_keyboard: Option<bool>,
    is_over: bool,
}

#[derive(Default)]
struct Between {
    is_listening: AtomicBool,
    begins_anew: AtomicBool,
    to_tell: Mutex<ToTell>,
    wakes: Condvar,
    asked: Mutex<Vec<ActionRequest>>,
}

struct Handles(Arc<Between>);

pub struct Reader {
    between: Arc<Between>,
    thread: Option<JoinHandle<()>>,
}

impl Between {
    fn changes(&self, what: impl FnOnce(&mut ToTell)) {
        what(&mut self.to_tell.lock());
        self.wakes.notify_one();
    }

    fn tells(&self, telling: Telling) {
        self.changes(|to_tell| {
            to_tell.telling = Some(telling);
            to_tell.is_due = true;
        });
    }
}

impl ActivationHandler for Handles {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.is_listening.store(true, Ordering::Release);
        self.0.begins_anew.store(true, Ordering::Release);
        self.0.changes(|to_tell| to_tell.is_due = true);

        None
    }
}

impl DeactivationHandler for Handles {
    fn deactivate_accessibility(&mut self) {
        self.0.is_listening.store(false, Ordering::Release);
        self.0.changes(|to_tell| to_tell.telling = None);
        self.0.asked.lock().clear();
    }
}

impl ActionHandler for Handles {
    fn do_action(&mut self, request: ActionRequest) {
        let mut asked = self.0.asked.lock();

        if asked.len() < MOST_ASKED_BETWEEN_FRAMES {
            asked.push(request);
        }
    }
}

fn tells_in_turn(adapter: &mut Adapter, between: &Between, grafting: &mut Grafting, trees: &Trees) {
    let mut next = Some(Turn::default());

    while let Some(turn) = next.take() {
        adapter.update_if_active(|| {
            let begins_anew = between.begins_anew.swap(false, Ordering::AcqRel);

            if begins_anew {
                grafting.begins_anew();
            }

            let turn = if begins_anew { Turn::default() } else { turn };
            let (told, after) = grafting.tells(trees, turn);

            next = after;
            told
        });
    }
}

fn tells(between: &Arc<Between>) {
    let handles = || Handles(between.clone());
    let mut adapter = Adapter::new(handles(), handles(), handles());
    let mut stood_on: Option<ReadId> = None;
    let mut grafting = Grafting::default();

    loop {
        let (telling, has_the_keyboard) = {
            let mut to_tell = between.to_tell.lock();

            between.wakes.wait_while(&mut to_tell, |to_tell| {
                let is_told_all = !to_tell.is_due || to_tell.telling.is_none();

                is_told_all && to_tell.has_the_keyboard.is_none() && !to_tell.is_over
            });

            if to_tell.is_over {
                return;
            }

            let telling = to_tell.telling.clone().filter(|_| to_tell.is_due);

            if telling.is_some() {
                to_tell.is_due = false;
            }

            (telling, to_tell.has_the_keyboard.take())
        };

        if let Some(has) = has_the_keyboard {
            adapter.update_window_focus_state(has);
        }

        match telling {
            Some(Telling::Reading(reading)) => {
                adapter.update_if_active(|| tree_of(&reading, stood_on));
                stood_on = reading.stands_on;
            }

            Some(Telling::Trees(trees)) => {
                tells_in_turn(&mut adapter, between, &mut grafting, &trees);
            }

            None => {}
        }

        thread::sleep(BETWEEN_TELLINGS);
    }
}

impl Reader {
    pub fn open() -> Result<Self> {
        let between = Arc::new(Between::default());
        let thread = Builder::new()
            .name(TELLS_A_READER.to_owned())
            .spawn({
                let between = between.clone();

                move || tells(&between)
            })
            .map_err(|source| Error::NoThread { source })?;

        Ok(Self {
            between,
            thread: Some(thread),
        })
    }
}

impl laurus_platform::Reader for Reader {
    fn is_listening(&self) -> bool {
        self.between.is_listening.load(Ordering::Acquire)
    }

    fn reads(&mut self, reading: Reading) {
        self.between.tells(Telling::Reading(Arc::new(reading)));
    }

    fn reads_trees(&mut self, trees: Trees) {
        self.between.tells(Telling::Trees(Arc::new(trees)));
    }

    fn has_the_keyboard(&mut self, has: bool) {
        self.between
            .changes(|to_tell| to_tell.has_the_keyboard = Some(has));
    }

    fn take_what_is_asked(&mut self) -> Vec<Asking> {
        self.take_what_is_asked_of_the_tree()
            .into_iter()
            .filter_map(asked_by)
            .collect()
    }

    fn take_what_is_asked_of_the_tree(&mut self) -> Vec<ActionRequest> {
        mem::take(&mut self.between.asked.lock())
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.between.changes(|to_tell| to_tell.is_over = true);

        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}
