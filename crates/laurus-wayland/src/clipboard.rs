use std::{
    io,
    os::fd::{AsFd, BorrowedFd, OwnedFd},
    sync::Arc,
    time::Instant,
};

use laurus_platform::Board;
use wayland_client::{
    Connection, Dispatch, Proxy as _, QueueHandle, WEnum, delegate_noop, event_created_child,
    protocol::{
        wl_data_device::{self, WlDataDevice},
        wl_data_device_manager::WlDataDeviceManager,
        wl_data_offer::{self, WlDataOffer},
        wl_data_source::{self, WlDataSource},
        wl_seat::WlSeat,
    },
};
use wayland_protocols::wp::primary_selection::zv1::client::{
    zwp_primary_selection_device_manager_v1::ZwpPrimarySelectionDeviceManagerV1,
    zwp_primary_selection_device_v1::{self, ZwpPrimarySelectionDeviceV1},
    zwp_primary_selection_offer_v1::{self, ZwpPrimarySelectionOfferV1},
    zwp_primary_selection_source_v1::{self, ZwpPrimarySelectionSourceV1},
};

use crate::{
    pipes::{Incoming, Outgoing, Went},
    seats::{Owner, SeatName},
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
const A_PICTURE: &str = "image/png";
const MOST_BYTES_PASTED: usize = 16 << 20;
const MOST_BYTES_OF_A_PICTURE_PASTED: usize = 64 << 20;
const MOST_ASKING_AT_ONCE: usize = 16;
const MOST_OFFERS: usize = 64;

pub trait Sharing {
    type Offer: PartialEq;
    type Source: PartialEq;

    fn source(&self, queue: &QueueHandle<State>) -> Self::Source;

    fn selects(&self, source: &Self::Source, serial: u32);

    fn forgets(source: &Self::Source);

    fn receives(offer: &Self::Offer, kind: &str, into: BorrowedFd<'_>);

    fn forgets_offer(offer: &Self::Offer);

    fn goes_back(&self);
}

pub struct Data {
    manager: WlDataDeviceManager,
    device: WlDataDevice,
    name: SeatName,
}

pub struct Selection {
    manager: ZwpPrimarySelectionDeviceManagerV1,
    device: ZwpPrimarySelectionDeviceV1,
    name: SeatName,
}

pub struct Offered<Offer = WlDataOffer> {
    pub offer: Offer,
    pub lists_files: bool,
    holds_a_picture: bool,
    text: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Holds {
    Text,
    APicture,
}

struct Copied<Source> {
    source: Option<Source>,
    text: Arc<str>,
}

pub struct Shelf<How: Sharing> {
    via: Option<How>,
    copied: Option<Copied<How::Source>>,
    offers: Vec<Offered<How::Offer>>,
    selected: Option<How::Offer>,
    incoming: Option<(Holds, Incoming)>,
    outgoing: Vec<Outgoing>,
    pasted: Option<String>,
    picture_pasted: Option<Vec<u8>>,
}

pub struct Clipboard {
    pub serial: Option<u32>,
    pub data: Shelf<Data>,
    pub primary: Shelf<Selection>,
}

impl Sharing for Data {
    type Offer = WlDataOffer;
    type Source = WlDataSource;

    fn source(&self, queue: &QueueHandle<State>) -> WlDataSource {
        let source = self.manager.create_data_source(queue, self.name);

        for kind in TEXT {
            source.offer(kind.to_owned());
        }

        source
    }

    fn selects(&self, source: &WlDataSource, serial: u32) {
        self.device.set_selection(Some(source), serial);
    }

    fn forgets(source: &WlDataSource) {
        source.destroy();
    }

    fn receives(offer: &WlDataOffer, kind: &str, into: BorrowedFd<'_>) {
        offer.receive(kind.to_owned(), into);
    }

    fn forgets_offer(offer: &WlDataOffer) {
        offer.destroy();
    }

    fn goes_back(&self) {
        if self.device.version() >= wl_data_device::REQ_RELEASE_SINCE {
            self.device.release();
        }
    }
}

impl Sharing for Selection {
    type Offer = ZwpPrimarySelectionOfferV1;
    type Source = ZwpPrimarySelectionSourceV1;

    fn source(&self, queue: &QueueHandle<State>) -> ZwpPrimarySelectionSourceV1 {
        let source = self.manager.create_source(queue, self.name);

        for kind in TEXT {
            source.offer(kind.to_owned());
        }

        source
    }

    fn selects(&self, source: &ZwpPrimarySelectionSourceV1, serial: u32) {
        self.device.set_selection(Some(source), serial);
    }

    fn forgets(source: &ZwpPrimarySelectionSourceV1) {
        source.destroy();
    }

    fn receives(offer: &ZwpPrimarySelectionOfferV1, kind: &str, into: BorrowedFd<'_>) {
        offer.receive(kind.to_owned(), into);
    }

    fn forgets_offer(offer: &ZwpPrimarySelectionOfferV1) {
        offer.destroy();
    }

    fn goes_back(&self) {
        self.device.destroy();
    }
}

impl<Offer> Offered<Offer> {
    const fn of(offer: Offer) -> Self {
        Self {
            offer,
            lists_files: false,
            holds_a_picture: false,
            text: None,
        }
    }

    fn hears_of(&mut self, kind: &str) {
        self.lists_files |= kind == LISTED_AS;
        self.holds_a_picture |= kind == A_PICTURE;

        if let Some(kind) = TEXT.iter().position(|text| *text == kind) {
            self.text = Some(self.text.map_or(kind, |had| had.min(kind)));
        }
    }
}

impl<How: Sharing> Shelf<How> {
    fn at(via: Option<How>) -> Self {
        Self {
            via,
            copied: None,
            offers: Vec::new(),
            selected: None,
            incoming: None,
            outgoing: Vec::new(),
            pasted: None,
            picture_pasted: None,
        }
    }

    fn goes_back(self) {
        for offered in &self.offers {
            How::forgets_offer(&offered.offer);
        }

        if let Some(source) = self.copied.and_then(|copied| copied.source) {
            How::forgets(&source);
        }

        if let Some(via) = self.via {
            via.goes_back();
        }
    }

    fn copy(&mut self, text: &str, serial: Option<u32>, queue: &QueueHandle<State>) {
        let source = self.via.as_ref().zip(serial).map(|(via, serial)| {
            let source = via.source(queue);

            via.selects(&source, serial);

            source
        });

        let before = self.copied.replace(Copied {
            source,
            text: text.into(),
        });

        if let Some(source) = before.and_then(|before| before.source) {
            How::forgets(&source);
        }
    }

    fn ask_to_paste(&mut self) {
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

    fn begun(&self) -> io::Result<Option<(Holds, Incoming)>> {
        let asked_for = self.selected.as_ref().and_then(|selected| {
            let offered = self.offers.iter().find(|one| one.offer == *selected)?;
            let (holds, kind, most) = match offered.text {
                Some(text) => (Holds::Text, TEXT[text], MOST_BYTES_PASTED),

                None if offered.holds_a_picture => {
                    (Holds::APicture, A_PICTURE, MOST_BYTES_OF_A_PICTURE_PASTED)
                }

                None => return None,
            };

            Some((selected, holds, kind, most))
        });
        let Some((offer, holds, kind, most)) = asked_for else {
            return Ok(None);
        };

        let incoming = Incoming::begun_by(most, |into| {
            How::receives(offer, kind, into);
        })?;

        Ok(Some((holds, incoming)))
    }

    pub const fn take_the_picture_pasted(&mut self) -> Option<Vec<u8>> {
        self.picture_pasted.take()
    }

    const fn take_what_was_pasted(&mut self) -> Option<String> {
        self.pasted.take()
    }

    fn goes_on(&mut self, now: Instant) {
        self.outgoing
            .retain_mut(|one| matches!(one.goes_on(now), Went::Further));

        let Some((holds, mut incoming)) = self.incoming.take() else {
            return;
        };

        match (incoming.goes_on(now), holds) {
            (Went::Whole, Holds::Text) => {
                self.pasted = Some(String::from_utf8_lossy(&incoming.read).into_owned());
            }

            (Went::Whole, Holds::APicture) => self.picture_pasted = Some(incoming.read),
            (Went::Further, _) => self.incoming = Some((holds, incoming)),
            (Went::Nowhere, _) => tracing::warn!("what was copied elsewhere never came"),
        }
    }

    fn gives_up_at(&self) -> impl Iterator<Item = Instant> {
        self.incoming
            .iter()
            .map(|(_, incoming)| incoming.until)
            .chain(self.outgoing.iter().map(|outgoing| outgoing.until))
    }

    fn reads_from(&self) -> Option<BorrowedFd<'_>> {
        self.incoming
            .as_ref()
            .map(|(_, incoming)| incoming.from.as_fd())
    }

    fn writes_into(&self) -> impl Iterator<Item = BorrowedFd<'_>> {
        self.outgoing.iter().map(|outgoing| outgoing.into.as_fd())
    }

    fn is_offered(&mut self, offer: How::Offer) {
        if self.offers.len() < MOST_OFFERS {
            self.offers.push(Offered::of(offer));
        } else {
            How::forgets_offer(&offer);
        }
    }

    fn is_selected(&mut self, offer: Option<How::Offer>) {
        let before = std::mem::replace(&mut self.selected, offer);

        if before != self.selected {
            self.lets_go_of(before);
        }
    }

    fn hears_of(&mut self, offer: &How::Offer, kind: &str) {
        if let Some(offered) = self.offers.iter_mut().find(|one| one.offer == *offer) {
            offered.hears_of(kind);
        }
    }

    fn is_asked_by(&mut self, source: &How::Source, fd: OwnedFd) {
        let text = self
            .copied
            .as_ref()
            .filter(|copied| copied.source.as_ref() == Some(source))
            .map(|copied| copied.text.clone());

        if let Some(text) = text
            && self.outgoing.len() < MOST_ASKING_AT_ONCE
            && let Ok(outgoing) = Outgoing::begun(fd, text)
        {
            self.outgoing.push(outgoing);
        }
    }

    fn is_cancelled(&mut self, source: &How::Source) {
        if self
            .copied
            .as_ref()
            .is_some_and(|copied| copied.source.as_ref() == Some(source))
        {
            self.copied = None;
            How::forgets(source);
        }
    }

    fn lets_go_of(&mut self, offer: Option<How::Offer>) {
        let Some(offer) = offer else {
            return;
        };

        self.offers.retain(|one| one.offer != offer);
        How::forgets_offer(&offer);
    }
}

impl Shelf<Data> {
    fn hands_over(&mut self, offer: &WlDataOffer) -> Option<Offered> {
        let at = self.offers.iter().position(|one| one.offer == *offer)?;

        Some(self.offers.swap_remove(at))
    }
}

impl Clipboard {
    pub fn at(
        (name, seat): (SeatName, &WlSeat),
        data: Option<&WlDataDeviceManager>,
        primary: Option<&ZwpPrimarySelectionDeviceManagerV1>,
        queue: &QueueHandle<State>,
    ) -> Self {
        let data = data.map(|manager| Data {
            device: manager.get_data_device(seat, queue, name),
            manager: manager.clone(),
            name,
        });
        let primary = primary.map(|manager| Selection {
            device: manager.get_device(seat, queue, name),
            manager: manager.clone(),
            name,
        });

        Self {
            serial: None,
            data: Shelf::at(data),
            primary: Shelf::at(primary),
        }
    }

    pub fn goes_back(self) {
        self.data.goes_back();
        self.primary.goes_back();
    }

    pub fn copy(&mut self, board: Board, text: &str, queue: &QueueHandle<State>) {
        match board {
            Board::Clipboard => self.data.copy(text, self.serial, queue),
            Board::Primary => self.primary.copy(text, self.serial, queue),
        }
    }

    pub fn ask_to_paste(&mut self, board: Board) {
        match board {
            Board::Clipboard => self.data.ask_to_paste(),
            Board::Primary => self.primary.ask_to_paste(),
        }
    }

    pub const fn take_what_was_pasted(&mut self, board: Board) -> Option<String> {
        match board {
            Board::Clipboard => self.data.take_what_was_pasted(),
            Board::Primary => self.primary.take_what_was_pasted(),
        }
    }

    pub fn goes_on(&mut self) {
        let now = Instant::now();

        self.data.goes_on(now);
        self.primary.goes_on(now);
    }

    pub fn gives_up_at(&self) -> Option<Instant> {
        self.data
            .gives_up_at()
            .chain(self.primary.gives_up_at())
            .min()
    }

    pub fn reads_from(&self) -> impl Iterator<Item = BorrowedFd<'_>> {
        self.data
            .reads_from()
            .into_iter()
            .chain(self.primary.reads_from())
    }

    pub fn writes_into(&self) -> impl Iterator<Item = BorrowedFd<'_>> {
        self.data.writes_into().chain(self.primary.writes_into())
    }
}

impl Dispatch<WlDataDevice, SeatName> for State {
    event_created_child!(State, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, Owner::default()),
    ]);

    fn event(
        state: &mut Self,
        _: &WlDataDevice,
        event: wl_data_device::Event,
        name: &SeatName,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(seated) = state.seats.known(*name) else {
            return;
        };
        let shelf = &mut seated.clipboard.data;
        let at = |x, y| state.scale.position_in_pixels(x, y);

        match event {
            wl_data_device::Event::DataOffer { id } => {
                Owner::is_told(&id, *name);
                shelf.is_offered(id);
            }

            wl_data_device::Event::Selection { id } => shelf.is_selected(id),

            wl_data_device::Event::Enter {
                id,
                serial,
                surface,
                x,
                y,
            } => {
                let mut carried = id.and_then(|offer| shelf.hands_over(&offer));

                if let Some(carried) = carried.as_mut().filter(|_| surface != state.surface) {
                    carried.lists_files = false;
                }

                seated
                    .dragging
                    .enters(carried, serial, at(x, y), &mut state.events);
            }

            wl_data_device::Event::Motion { x, y, .. } => {
                seated.dragging.moves(at(x, y), &mut state.events);
            }

            wl_data_device::Event::Leave => seated.dragging.leaves(&mut state.events),
            wl_data_device::Event::Drop => seated.dragging.drops(&mut state.events),
            _ => {}
        }
    }
}

impl Dispatch<WlDataOffer, Owner> for State {
    fn event(
        state: &mut Self,
        offer: &WlDataOffer,
        event: wl_data_offer::Event,
        owner: &Owner,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(seated) = owner.name().and_then(|name| state.seats.known(name)) else {
            return;
        };

        match event {
            wl_data_offer::Event::Offer { mime_type } => {
                seated.clipboard.data.hears_of(offer, &mime_type);
            }

            wl_data_offer::Event::Action {
                dnd_action: WEnum::Value(action),
            } => seated.dragging.is_to(offer, action),

            _ => {}
        }
    }
}

impl Dispatch<WlDataSource, SeatName> for State {
    fn event(
        state: &mut Self,
        source: &WlDataSource,
        event: wl_data_source::Event,
        name: &SeatName,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(seated) = state.seats.known(*name) else {
            return;
        };
        let shelf = &mut seated.clipboard.data;

        match event {
            wl_data_source::Event::Send { fd, .. } => shelf.is_asked_by(source, fd),
            wl_data_source::Event::Cancelled => shelf.is_cancelled(source),
            _ => {}
        }
    }
}

impl Dispatch<ZwpPrimarySelectionDeviceV1, SeatName> for State {
    event_created_child!(State, ZwpPrimarySelectionDeviceV1, [
        zwp_primary_selection_device_v1::EVT_DATA_OFFER_OPCODE => (ZwpPrimarySelectionOfferV1, Owner::default()),
    ]);

    fn event(
        state: &mut Self,
        _: &ZwpPrimarySelectionDeviceV1,
        event: zwp_primary_selection_device_v1::Event,
        name: &SeatName,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(seated) = state.seats.known(*name) else {
            return;
        };
        let shelf = &mut seated.clipboard.primary;

        match event {
            zwp_primary_selection_device_v1::Event::DataOffer { offer } => {
                Owner::is_told(&offer, *name);
                shelf.is_offered(offer);
            }

            zwp_primary_selection_device_v1::Event::Selection { id } => shelf.is_selected(id),
            _ => {}
        }
    }
}

impl Dispatch<ZwpPrimarySelectionOfferV1, Owner> for State {
    fn event(
        state: &mut Self,
        offer: &ZwpPrimarySelectionOfferV1,
        event: zwp_primary_selection_offer_v1::Event,
        owner: &Owner,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(seated) = owner.name().and_then(|name| state.seats.known(name)) else {
            return;
        };

        if let zwp_primary_selection_offer_v1::Event::Offer { mime_type } = event {
            seated.clipboard.primary.hears_of(offer, &mime_type);
        }
    }
}

impl Dispatch<ZwpPrimarySelectionSourceV1, SeatName> for State {
    fn event(
        state: &mut Self,
        source: &ZwpPrimarySelectionSourceV1,
        event: zwp_primary_selection_source_v1::Event,
        name: &SeatName,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(seated) = state.seats.known(*name) else {
            return;
        };
        let shelf = &mut seated.clipboard.primary;

        match event {
            zwp_primary_selection_source_v1::Event::Send { fd, .. } => {
                shelf.is_asked_by(source, fd);
            }

            zwp_primary_selection_source_v1::Event::Cancelled => shelf.is_cancelled(source),
            _ => {}
        }
    }
}

delegate_noop!(State: WlDataDeviceManager);
delegate_noop!(State: ZwpPrimarySelectionDeviceManagerV1);
