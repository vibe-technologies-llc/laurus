use std::sync::LazyLock;

use laurus_core::waiting;
use rayon::{ThreadPool, ThreadPoolBuilder};

pub static SOON: Hands = Hands::new(|| taken_on("laurus-soon"));
pub static IN_ITS_TIME: Hands = Hands::new(|| taken_on("laurus-in-its-time"));

pub struct Hands(LazyLock<Option<ThreadPool>>);

fn taken_on(name: &'static str) -> Option<ThreadPool> {
    ThreadPoolBuilder::new()
        .thread_name(move |hand| format!("{name}-{hand}"))
        .build()
        .inspect_err(|error| {
            tracing::warn!(
                error = error as &dyn std::error::Error,
                "what is brought in is worked on by the hands every frame needs"
            );
        })
        .ok()
}

impl Hands {
    const fn new(taken_on: fn() -> Option<ThreadPool>) -> Self {
        Self(LazyLock::new(taken_on))
    }

    pub fn do_it<T: Send>(&self, work: impl FnOnce() -> T + Send) -> T {
        match &*self.0 {
            Some(hands) => {
                let _waits = waiting("wait for the hands");

                hands.install(work)
            }

            None => work(),
        }
    }
}
