use std::{
    mem,
    os::fd::{AsFd as _, BorrowedFd},
    path::PathBuf,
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

enum List {
    Unasked,
    Coming(Incoming),
    Read(Vec<PathBuf>),
}

struct Carried {
    offer: WlDataOffer,
    entered_by: u32,
    lists_files: bool,
    is_taken: bool,
    at: Position,
    list: List,
}

#[derive(Default)]
pub struct Dragging {
    over: Option<Carried>,
    dropped: Option<Carried>,
}

impl Carried {
    fn is_welcome(&self) {
        let kind = self.lists_files.then(|| LISTED_AS.to_owned());

        self.offer.accept(self.entered_by, kind);

        if self.offer.version() >= wl_data_offer::REQ_SET_ACTIONS_SINCE {
            let action = if self.lists_files {
                DndAction::Copy
            } else {
                DndAction::empty()
            };

            self.offer.set_actions(action, action);
        }
    }

    fn asks_for_the_list(&mut self) -> bool {
        match Incoming::begun(&self.offer, LISTED_AS, MOST_BYTES_OF_A_LIST) {
            Ok(incoming) => {
                self.list = List::Coming(incoming);

                true
            }

            Err(error) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "what is carried over the window could not be asked for"
                );

                false
            }
        }
    }

    fn hears_the_list(&mut self) -> Option<Went> {
        let List::Coming(incoming) = &mut self.list else {
            return None;
        };
        let went = incoming.goes_on(Instant::now());

        match went {
            Went::Further => {}
            Went::Nowhere => self.list = List::Unasked,
            Went::Whole => self.list = List::Read(files_in(&incoming.read)),
        }

        Some(went)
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

        let mut carried = Carried {
            offer,
            entered_by: serial,
            lists_files,
            is_taken: false,
            at,
            list: List::Unasked,
        };

        carried.is_welcome();

        if carried.lists_files {
            carried.asks_for_the_list();
        }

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

    pub fn is_over(&mut self, events: &mut Vec<Event>) {
        self.leaves(events);

        if self.dropped.take().is_some() {
            events.push(Event::FilesGone);
        }
    }

    pub fn is_to(&mut self, offer: &WlDataOffer, action: DndAction) {
        if let Some(carried) = self
            .over
            .iter_mut()
            .chain(&mut self.dropped)
            .find(|carried| carried.offer == *offer)
        {
            carried.is_taken = !action.is_empty();
        }
    }

    pub fn drops(&mut self, events: &mut Vec<Event>) {
        let Some(mut carried) = self.over.take().filter(|carried| carried.lists_files) else {
            return;
        };

        let is_listed = match &mut carried.list {
            List::Unasked => carried.asks_for_the_list(),
            List::Read(_) => true,

            List::Coming(incoming) => {
                incoming.waits_anew();

                true
            }
        };

        if is_listed {
            self.dropped = Some(carried);
            self.lands(events);
        } else {
            events.push(Event::FilesGone);
        }
    }

    fn lands(&mut self, events: &mut Vec<Event>) {
        let Some(mut carried) = self
            .dropped
            .take_if(|dropped| matches!(dropped.list, List::Read(_)))
        else {
            return;
        };
        let List::Read(files) = mem::replace(&mut carried.list, List::Unasked) else {
            return;
        };

        carried.is_finished();
        events.push(if files.is_empty() {
            Event::FilesGone
        } else {
            Event::FilesDropped {
                at: carried.at,
                files,
            }
        });
    }

    pub fn goes_on(&mut self, events: &mut Vec<Event>) {
        if let Some(over) = &mut self.over
            && over.hears_the_list() == Some(Went::Whole)
            && let List::Read(files) = &over.list
        {
            if files.is_empty() {
                over.lists_files = false;
                over.is_welcome();
                events.push(Event::FilesGone);
            } else {
                events.push(Event::FilesNamed {
                    files: files.clone(),
                });
            }
        }

        let has_gone_nowhere = self
            .dropped
            .as_mut()
            .is_some_and(|dropped| dropped.hears_the_list() == Some(Went::Nowhere));

        if has_gone_nowhere {
            tracing::warn!("what was dropped never came");
            self.dropped = None;
            events.push(Event::FilesGone);
        }

        self.lands(events);
    }

    fn coming(&self) -> impl Iterator<Item = &Incoming> {
        self.over
            .iter()
            .chain(&self.dropped)
            .filter_map(|carried| match &carried.list {
                List::Coming(incoming) => Some(incoming),
                List::Unasked | List::Read(_) => None,
            })
    }

    pub fn gives_up_at(&self) -> Option<Instant> {
        self.coming().map(|incoming| incoming.until).min()
    }

    pub fn reads_from(&self) -> impl Iterator<Item = BorrowedFd<'_>> {
        self.coming().map(|incoming| incoming.from.as_fd())
    }
}
