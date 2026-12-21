use std::sync::{Arc, atomic::Ordering};

use gix::progress::tree::{Item, Root};

#[derive(Clone)]
pub struct Progress(Arc<Root>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub name: String,
    pub done: usize,
    pub of: Option<usize>,
}

impl Default for Progress {
    fn default() -> Self {
        Self(Root::new())
    }
}

impl Progress {
    pub fn steps(&self) -> Vec<Step> {
        let mut tasks = Vec::new();

        self.0.sorted_snapshot(&mut tasks);

        tasks
            .into_iter()
            .filter_map(|(_, task)| {
                let value = task.progress?;

                Some(Step {
                    name: task.name,
                    done: value.step.load(Ordering::Relaxed),
                    of: value.done_at,
                })
            })
            .collect()
    }

    pub(crate) fn step(&self, name: &str) -> Item {
        self.0.add_child(name)
    }
}
