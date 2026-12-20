use std::{
    io,
    os::fd::{AsFd, BorrowedFd},
    sync::Arc,
    time::Instant,
};

use wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum, delegate_noop, event_created_child,
    protocol::{
        wl_data_device::{self, WlDataDevice},
        wl_data_device_manager::WlDataDeviceManager,
        wl_data_offer::{self, WlDataOffer},
        wl_data_source::{self, WlDataSource},
        wl_seat::WlSeat,
    },
};

use crate::{
    pipes::{Incoming, Outgoing, Went},
    state::State,
    uris::LISTED_AS,
};

const TEXT: [&str; 5] = [
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
    "TEXT",
    "STRING",
];
const MOST_BYTES_PASTED: usize = 16 << 20;
const MOST_ASKING_AT_ONCE: usize = 16;
const MOST_OFFERS: usize = 64;

pub struct Offered {
    pub offer: WlDataOffer,
    pub lists_files: bool,
    text: Option<usize>,
}

struct Copied {
    source: Option<WlDataSource>,
    text: Arc<str>,
}

#[derive(Default)]
pub struct Clipboard {
    manager: Option<WlDataDeviceManager>,
    device: Option<WlDataDevice>,
    pub serial: Option<u32>,
    copied: Option<Copied>,
    offers: Vec<Offered>,
    selected: Option<WlDataOffer>,
    incoming: Option<Incoming>,
    outgoing: Vec<Outgoing>,
    pasted: Option<String>,
}

impl Offered {
    fn hears_of(&mut self, kind: &str) {
        self.lists_files |= kind == LISTED_AS;

        if let Some(kind) = TEXT.iter().position(|text| *text == kind) {
            self.text = Some(self.text.map_or(kind, |had| had.min(kind)));
        }
    }
}

impl Clipboard {
    pub fn at(
        seat: &WlSeat,
        manager: Option<WlDataDeviceManager>,
        queue: &QueueHandle<State>,
    ) -> Self {
        Self {
            device: manager
                .as_ref()
                .map(|manager| manager.get_data_device(seat, queue, ())),
            manager,
            ..Self::default()
        }
    }

    pub const fn is_shared(&self) -> bool {
        self.device.is_some()
    }

    pub fn copy(&mut self, text: &str, queue: &QueueHandle<State>) {
        let shared = self.manager.as_ref().zip(self.device.as_ref());
        let source = shared.zip(self.serial).map(|((manager, device), serial)| {
            let source = manager.create_data_source(queue, ());

            for kind in TEXT {
                source.offer(kind.to_owned());
            }

            device.set_selection(Some(&source), serial);

            source
        });

        let before = self.copied.replace(Copied {
            source,
            text: text.into(),
        });

        if let Some(source) = before.and_then(|before| before.source) {
            source.destroy();
        }
    }

    pub fn ask_to_paste(&mut self) {
        self.incoming = None;

        if let Some(copied) = &self.copied {
            self.pasted = Some(copied.text.to_string());

            return;
        }

        self.incoming = self.begun().unwrap_or_else(|error| {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "what was copied elsewhere could not be asked for"
            );

            None
        });
    }

    fn begun(&self) -> io::Result<Option<Incoming>> {
        let text = self.selected.as_ref().and_then(|selected| {
            let offered = self.offers.iter().find(|one| one.offer == *selected)?;

            Some((selected, TEXT[offered.text?]))
        });
        let Some((offer, kind)) = text else {
            return Ok(None);
        };

        Incoming::begun(offer, kind, MOST_BYTES_PASTED).map(Some)
    }

    pub const fn take_what_was_pasted(&mut self) -> Option<String> {
        self.pasted.take()
    }

    pub fn goes_on(&mut self) {
        let now = Instant::now();

        self.outgoing
            .retain_mut(|one| matches!(one.goes_on(now), Went::Further));

        let Some(mut incoming) = self.incoming.take() else {
            return;
        };

        match incoming.goes_on(now) {
            Went::Whole => {
                self.pasted = Some(String::from_utf8_lossy(&incoming.read).into_owned());
            }

            Went::Further => self.incoming = Some(incoming),
            Went::Nowhere => tracing::warn!("what was copied elsewhere never came"),
        }
    }

    pub fn gives_up_at(&self) -> Option<Instant> {
        self.incoming
            .iter()
            .map(|incoming| incoming.until)
            .chain(self.outgoing.iter().map(|outgoing| outgoing.until))
            .min()
    }

    pub fn reads_from(&self) -> Option<BorrowedFd<'_>> {
        self.incoming.as_ref().map(|incoming| incoming.from.as_fd())
    }

    pub fn writes_into(&self) -> impl Iterator<Item = BorrowedFd<'_>> {
        self.outgoing.iter().map(|outgoing| outgoing.into.as_fd())
    }

    fn hands_over(&mut self, offer: &WlDataOffer) -> Option<Offered> {
        let at = self.offers.iter().position(|one| one.offer == *offer)?;

        Some(self.offers.swap_remove(at))
    }

    fn lets_go_of(&mut self, offer: Option<WlDataOffer>) {
        let Some(offer) = offer else {
            return;
        };

        self.offers.retain(|one| one.offer != offer);
        offer.destroy();
    }
}

impl Dispatch<WlDataDevice, ()> for State {
    event_created_child!(State, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, ()),
    ]);

    fn event(
        state: &mut Self,
        _: &WlDataDevice,
        event: wl_data_device::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let clipboard = &mut state.clipboard;
        let at = |x, y| state.scale.position_in_pixels(x, y);

        match event {
            wl_data_device::Event::DataOffer { id } => {
                if clipboard.offers.len() < MOST_OFFERS {
                    clipboard.offers.push(Offered {
                        offer: id,
                        lists_files: false,
                        text: None,
                    });
                } else {
                    id.destroy();
                }
            }

            wl_data_device::Event::Selection { id } => {
                let before = std::mem::replace(&mut clipboard.selected, id);

                if before != clipboard.selected {
                    clipboard.lets_go_of(before);
                }
            }

            wl_data_device::Event::Enter {
                id, serial, x, y, ..
            } => {
                let carried = id.and_then(|offer| clipboard.hands_over(&offer));

                state
                    .dragging
                    .enters(carried, serial, at(x, y), &mut state.events);
            }

            wl_data_device::Event::Motion { x, y, .. } => {
                state.dragging.moves(at(x, y), &mut state.events);
            }

            wl_data_device::Event::Leave => state.dragging.leaves(&mut state.events),
            wl_data_device::Event::Drop => state.dragging.drops(&mut state.events),
            _ => {}
        }
    }
}

impl Dispatch<WlDataOffer, ()> for State {
    fn event(
        state: &mut Self,
        offer: &WlDataOffer,
        event: wl_data_offer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_offer::Event::Offer { mime_type } => {
                let offered = state.clipboard.offers.iter_mut();

                if let Some(offered) = offered.into_iter().find(|one| one.offer == *offer) {
                    offered.hears_of(&mime_type);
                }
            }

            wl_data_offer::Event::Action {
                dnd_action: WEnum::Value(action),
            } => state.dragging.is_to(offer, action),

            _ => {}
        }
    }
}

impl Dispatch<WlDataSource, ()> for State {
    fn event(
        state: &mut Self,
        source: &WlDataSource,
        event: wl_data_source::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let clipboard = &mut state.clipboard;

        match event {
            wl_data_source::Event::Send { fd, .. } => {
                let text = clipboard
                    .copied
                    .as_ref()
                    .filter(|copied| copied.source.as_ref() == Some(source))
                    .map(|copied| copied.text.clone());

                if let Some(text) = text
                    && clipboard.outgoing.len() < MOST_ASKING_AT_ONCE
                    && let Ok(outgoing) = Outgoing::begun(fd, text)
                {
                    clipboard.outgoing.push(outgoing);
                }
            }

            wl_data_source::Event::Cancelled
                if clipboard
                    .copied
                    .as_ref()
                    .is_some_and(|copied| copied.source.as_ref() == Some(source)) =>
            {
                clipboard.copied = None;
                source.destroy();
            }

            _ => {}
        }
    }
}

delegate_noop!(State: WlDataDeviceManager);
