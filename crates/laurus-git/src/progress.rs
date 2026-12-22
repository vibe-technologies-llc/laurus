use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use gix::progress::tree::{Item, Root};

use crate::error::{Error, Result};

#[derive(Clone)]
pub struct Progress {
    going: Arc<Root>,
    stopped: Arc<AtomicBool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub name: String,
    pub done: usize,
    pub of: Option<usize>,
    pub is_of_bytes: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Carrying {
    Fetching,
    Sending,
}

impl Carrying {
    const ALL: [Self; 2] = [Self::Fetching, Self::Sending];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Fetching => "Fetching large files",
            Self::Sending => "Sending large files",
        }
    }
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            going: Root::new(),
            stopped: Arc::default(),
        }
    }
}

impl Progress {
    pub fn steps(&self) -> Vec<Step> {
        let mut tasks = Vec::new();

        self.going.sorted_snapshot(&mut tasks);

        tasks
            .into_iter()
            .filter_map(|(_, task)| {
                let value = task.progress?;

                Some(Step {
                    is_of_bytes: Carrying::ALL.iter().any(|step| step.name() == task.name),
                    name: task.name,
                    done: value.step.load(Ordering::Relaxed),
                    of: value.done_at,
                })
            })
            .collect()
    }

    pub fn stops(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    pub fn starts_over(&self) {
        self.stopped.store(false, Ordering::Relaxed);
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }

    pub(crate) fn stopping(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.stopped)
    }

    pub(crate) fn unless_stopped(&self) -> Result<()> {
        if self.is_stopped() {
            Err(Error::Stopped)
        } else {
            Ok(())
        }
    }

    pub(crate) fn step(&self, name: &str) -> Item {
        self.going.add_child(name)
    }
}
