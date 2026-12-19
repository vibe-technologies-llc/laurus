use std::{
    fs::File,
    io::{self, ErrorKind, Read, Write},
    os::fd::{AsFd, BorrowedFd, OwnedFd},
    sync::Arc,
    time::{Duration, Instant},
};

use rustix::io::ioctl_fionbio;
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, delegate_noop, event_created_child,
    protocol::{
        wl_data_device::{self, WlDataDevice},
        wl_data_device_manager::WlDataDeviceManager,
        wl_data_offer::{self, WlDataOffer},
        wl_data_source::{self, WlDataSource},
        wl_seat::WlSeat,
    },
};

use crate::state::State;

const TEXT: [&str; 5] = [
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
    "TEXT",
    "STRING",
];
const MOST_BYTES_PASTED: usize = 16 << 20;
const BYTES_A_READ: usize = 64 << 10;
const MOST_READS_A_PUMP: usize = 64;
const MOST_ASKING_AT_ONCE: usize = 16;
const MOST_OFFERS: usize = 64;
const LONGEST_TRANSFER: Duration = Duration::from_secs(5);

struct Offered {
    offer: WlDataOffer,
    text: Option<usize>,
}

struct Incoming {
    from: File,
    read: Vec<u8>,
    until: Instant,
}

struct Outgoing {
    into: File,
    text: Arc<str>,
    written: usize,
    until: Instant,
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
    dragged: Option<WlDataOffer>,
    incoming: Option<Incoming>,
    outgoing: Vec<Outgoing>,
    pasted: Option<String>,
}

enum Went {
    Whole,
    Further,
    Nowhere,
}

impl Incoming {
    fn goes_on(&mut self) -> Went {
        let mut bytes = vec![0; BYTES_A_READ];

        for _ in 0..MOST_READS_A_PUMP {
            match self.from.read(&mut bytes) {
                Ok(0) => return Went::Whole,

                Ok(read) if self.read.len() + read <= MOST_BYTES_PASTED => {
                    self.read.extend_from_slice(&bytes[..read]);
                }

                Ok(_) => return Went::Nowhere,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) if error.kind() == ErrorKind::WouldBlock => return Went::Further,
                Err(_) => return Went::Nowhere,
            }
        }

        Went::Further
    }
}

impl Outgoing {
    fn goes_on(&mut self) -> Went {
        loop {
            let left = &self.text.as_bytes()[self.written..];

            if left.is_empty() {
                return Went::Whole;
            }

            match self.into.write(left) {
                Ok(0) => return Went::Nowhere,
                Ok(written) => self.written += written,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) if error.kind() == ErrorKind::WouldBlock => return Went::Further,
                Err(_) => return Went::Nowhere,
            }
        }
    }
}

fn never_waiting(end: OwnedFd) -> io::Result<File> {
    ioctl_fionbio(&end, true)?;

    Ok(File::from(end))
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
        let (from, into) = io::pipe()?;
        let from = never_waiting(from.into())?;

        offer.receive(kind.to_owned(), into.as_fd());

        Ok(Some(Incoming {
            from,
            read: Vec::new(),
            until: Instant::now() + LONGEST_TRANSFER,
        }))
    }

    pub const fn take_what_was_pasted(&mut self) -> Option<String> {
        self.pasted.take()
    }

    pub fn goes_on(&mut self) {
        let now = Instant::now();

        self.outgoing
            .retain_mut(|one| now < one.until && matches!(one.goes_on(), Went::Further));

        let Some(mut incoming) = self.incoming.take() else {
            return;
        };

        match incoming.goes_on() {
            Went::Whole => {
                self.pasted = Some(String::from_utf8_lossy(&incoming.read).into_owned());
            }

            Went::Further if now < incoming.until => self.incoming = Some(incoming),
            Went::Further | Went::Nowhere => tracing::warn!("what was copied elsewhere never came"),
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

        match event {
            wl_data_device::Event::DataOffer { id } => {
                if clipboard.offers.len() < MOST_OFFERS {
                    clipboard.offers.push(Offered {
                        offer: id,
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

            wl_data_device::Event::Enter { id, .. } => {
                let before = std::mem::replace(&mut clipboard.dragged, id);

                clipboard.lets_go_of(before);
            }

            wl_data_device::Event::Leave => {
                let before = clipboard.dragged.take();

                clipboard.lets_go_of(before);
            }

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
        let wl_data_offer::Event::Offer { mime_type } = event else {
            return;
        };
        let Some(kind) = TEXT.iter().position(|kind| *kind == mime_type) else {
            return;
        };

        if let Some(offered) = state
            .clipboard
            .offers
            .iter_mut()
            .find(|one| one.offer.id() == offer.id())
        {
            offered.text = Some(offered.text.map_or(kind, |had| had.min(kind)));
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
                    && let Ok(into) = never_waiting(fd)
                {
                    clipboard.outgoing.push(Outgoing {
                        into,
                        text,
                        written: 0,
                        until: Instant::now() + LONGEST_TRANSFER,
                    });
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
