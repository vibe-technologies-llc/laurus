use std::{
    mem,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use laurus_vk::Kept;

use crate::eye::Eye;

#[derive(Default)]
pub struct Strides {
    pub(crate) strode: Kept,
    pub(crate) neared: Kept,
}

#[derive(Default)]
pub struct Strip {
    pub(crate) played: Eye,
    pub(crate) still: Eye,
    has_begun: bool,
    stopped_by: Arc<AtomicBool>,
}

impl Strip {
    pub fn new() -> Self {
        let mut strip = Self::default();

        strip.played.keeps_its_strides();

        strip
    }

    pub const fn cuts(&mut self) {
        self.played.jumps();
        self.still.jumps();
    }

    #[must_use]
    pub fn stopped_by(mut self, asks: Arc<AtomicBool>) -> Self {
        self.stopped_by = asks;

        self
    }

    pub(crate) fn is_to_stop(&self) -> impl Fn() -> bool + use<> {
        let asks = Arc::clone(&self.stopped_by);

        move || asks.load(Ordering::Relaxed)
    }

    pub(crate) const fn begins(&mut self) -> bool {
        !mem::replace(&mut self.has_begun, true)
    }

    pub(crate) const fn lends_what_was_played(&mut self) {
        mem::swap(&mut self.played.metered, &mut self.still.metered);
        mem::swap(&mut self.played.strides, &mut self.still.strides);
    }
}
