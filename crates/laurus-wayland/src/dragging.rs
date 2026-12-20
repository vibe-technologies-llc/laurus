use std::{
    os::fd::{AsFd as _, BorrowedFd},
    time::Instant,
};

use laurus_platform::{Event, Position};
use wayland_client::{
    Proxy as _,
    protocol::{
        wl_data_device_manager::DndAction,
        wl_data_offer::{self, WlDataOffer},
    },
};

use crate::{
    clipboard::Offered,
    pipes::{Incoming, Went},
    uris::{LISTED_AS, files_in},
};

const MOST_BYTES_OF_A_LIST: usize = 1 << 20;

struct Carried {
    offer: WlDataOffer,
    lists_files: bool,
    is_taken: bool,
    at: Position,
}

struct Dropped {
    carried: Carried,
    incoming: Incoming,
}

#[derive(Default)]
pub struct Dragging {
    over: Option<Carried>,
    dropped: Option<Dropped>,
}

impl Carried {
    fn is_welcome(&self, serial: u32) {
        let kind = self.lists_files.then(|| LISTED_AS.to_owned());

        self.offer.accept(serial, kind);

        if self.lists_files && self.offer.version() >= wl_data_offer::REQ_SET_ACTIONS_SINCE {
            self.offer.set_actions(DndAction::Copy, DndAction::Copy);
        }
    }

    fn is_finished(&self) {
        if self.is_taken && self.offer.version() >= wl_data_offer::REQ_FINISH_SINCE {
            self.offer.finish();
        }
    }
}

impl Drop for Carried {
    fn drop(&mut self) {
        self.offer.destroy();
    }
}

impl Dragging {
    pub fn enters(
        &mut self,
        offered: Option<Offered>,
        serial: u32,
        at: Position,
        events: &mut Vec<Event>,
    ) {
        self.leaves(events);

        let Some(Offered {
            offer, lists_files, ..
        }) = offered
        else {
            return;
        };

        let carried = Carried {
            offer,
            lists_files,
            is_taken: false,
            at,
        };

        carried.is_welcome(serial);
        self.over = Some(carried);
        self.moves(at, events);
    }

    pub fn moves(&mut self, to: Position, events: &mut Vec<Event>) {
        if let Some(carried) = &mut self.over
            && carried.lists_files
        {
            carried.at = to;
            events.push(Event::FilesOver { at: to });
        }
    }

    pub fn leaves(&mut self, events: &mut Vec<Event>) {
        if self.over.take().is_some_and(|carried| carried.lists_files) {
            events.push(Event::FilesGone);
        }
    }

    pub fn is_to(&mut self, offer: &WlDataOffer, action: DndAction) {
        let dropped = self.dropped.iter_mut().map(|dropped| &mut dropped.carried);

        if let Some(carried) = self
            .over
            .iter_mut()
            .chain(dropped)
            .find(|carried| carried.offer == *offer)
        {
            carried.is_taken = !action.is_empty();
        }
    }

    pub fn drops(&mut self, events: &mut Vec<Event>) {
        let Some(carried) = self.over.take().filter(|carried| carried.lists_files) else {
            return;
        };

        match Incoming::begun(&carried.offer, LISTED_AS, MOST_BYTES_OF_A_LIST) {
            Ok(incoming) => self.dropped = Some(Dropped { carried, incoming }),

            Err(error) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "what was dropped could not be asked for"
                );
                events.push(Event::FilesGone);
            }
        }
    }

    pub fn goes_on(&mut self, events: &mut Vec<Event>) {
        let Some(mut dropped) = self.dropped.take() else {
            return;
        };

        match dropped.incoming.goes_on(Instant::now()) {
            Went::Further => self.dropped = Some(dropped),

            Went::Nowhere => {
                tracing::warn!("what was dropped never came");
                events.push(Event::FilesGone);
            }

            Went::Whole => {
                let files = files_in(&dropped.incoming.read);

                dropped.carried.is_finished();
                events.push(if files.is_empty() {
                    Event::FilesGone
                } else {
                    Event::FilesDropped {
                        at: dropped.carried.at,
                        files,
                    }
                });
            }
        }
    }

    pub fn gives_up_at(&self) -> Option<Instant> {
        self.dropped.as_ref().map(|dropped| dropped.incoming.until)
    }

    pub fn reads_from(&self) -> Option<BorrowedFd<'_>> {
        self.dropped
            .as_ref()
            .map(|dropped| dropped.incoming.from.as_fd())
    }
}
