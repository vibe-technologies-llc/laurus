use std::sync::LazyLock;

use rayon::{ThreadPool, ThreadPoolBuilder};

pub static SOON: Hands = Hands::new();
pub static IN_ITS_TIME: Hands = Hands::new();

pub struct Hands(LazyLock<Option<ThreadPool>>);

fn taken_on() -> Option<ThreadPool> {
    ThreadPoolBuilder::new()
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
    const fn new() -> Self {
        Self(LazyLock::new(taken_on))
    }

    pub fn do_it<T: Send>(&self, work: impl FnOnce() -> T + Send) -> T {
        match &*self.0 {
            Some(hands) => hands.install(work),
            None => work(),
        }
    }
}
