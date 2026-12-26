use std::{mem, sync::OnceLock, time::Instant};

use laurus_platform::{Board, Caps, Event, Key, Modifiers, Press, Scale, Scroll, Writing};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
    globals::GlobalListContents,
    protocol::{
        wl_data_device_manager::WlDataDeviceManager,
        wl_keyboard::{self, KeyState, KeymapFormat, WlKeyboard},
        wl_pointer::{self, Axis, ButtonState, WlPointer},
        wl_registry::{self, WlRegistry},
        wl_seat::{self, Capability, WlSeat},
        wl_surface::WlSurface,
    },
};
use wayland_protocols::wp::{
    cursor_shape::v1::client::{
        wp_cursor_shape_device_v1::WpCursorShapeDeviceV1,
        wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
    },
    primary_selection::zv1::client::zwp_primary_selection_device_manager_v1::ZwpPrimarySelectionDeviceManagerV1,
    tablet::zv2::client::zwp_tablet_manager_v2::ZwpTabletManagerV2,
    text_input::zv3::client::zwp_text_input_manager_v3::ZwpTextInputManagerV3,
};

use crate::{
    clipboard::Clipboard,
    composing::Composing,
    dragging::Dragging,
    frame::{Hand, Stroke},
    held::{Lock, Protocols},
    keys::{button_of, code_of, key_at},
    pens::Pens,
    pointers::DrawnPointer,
    state::State,
    typing::Typing,
};

const OLDEST_UNDERSTOOD: u32 = 5;
const NEWEST_UNDERSTOOD: u32 = 8;
const MOST_SEATS: usize = 32;
const MOST_KEYS_HELD: usize = 256;
const PARTS_OF_A_NOTCH: f64 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeatName(pub u32);

#[derive(Debug, Default)]
pub struct Owner(OnceLock<SeatName>);

pub struct Through {
    pub shapes: Option<WpCursorShapeManagerV1>,
    pub holding: Option<Protocols>,
    pub data: Option<WlDataDeviceManager>,
    pub primary: Option<ZwpPrimarySelectionDeviceManagerV1>,
    pub writing: Option<ZwpTextInputManagerV3>,
    pub tablets: Option<ZwpTabletManagerV2>,
}

pub struct Seated {
    pub name: SeatName,
    pub seat: WlSeat,
    pub cursor: Option<WpCursorShapeDeviceV1>,
    pub drawn_pointer: Option<DrawnPointer>,
    pub pointer: Option<WlPointer>,
    pub entered: Option<u32>,
    pub lock: Option<Lock>,
    pub pressed: Option<u32>,
    pub hand: Hand,
    pub clipboard: Clipboard,
    pub dragging: Dragging,
    pub composing: Composing,
    pub pens: Pens,
    keyboard: Option<WlKeyboard>,
    has_the_keyboard: bool,
    keys: Vec<u32>,
    typing: Typing,
    is_over_the_window: bool,
    buttons: Vec<u32>,
    scroll: Scroll,
}

pub struct Seats {
    pub through: Through,
    pub seated: Vec<Seated>,
    last_heard: Option<SeatName>,
    pub last_pressed: Option<SeatName>,
    modifiers: Modifiers,
}

impl Owner {
    pub fn name(&self) -> Option<SeatName> {
        self.0.get().copied()
    }

    pub fn is_told<I: Proxy + 'static>(owned: &I, name: SeatName) {
        if let Some(Self(owner)) = owned.data::<Self>() {
            owner.set(name).ok();
        }
    }
}

fn press_of(pressed: bool) -> Press {
    if pressed {
        Press::Pressed
    } else {
        Press::Released
    }
}

const fn either(one: Modifiers, other: Modifiers) -> Modifiers {
    Modifiers {
        shift: one.shift || other.shift,
        control: one.control || other.control,
        alt: one.alt || other.alt,
        logo: one.logo || other.logo,
    }
}

impl Seated {
    fn at(name: SeatName, seat: WlSeat, through: &Through, queue: &QueueHandle<State>) -> Self {
        Self {
            name,
            cursor: None,
            drawn_pointer: None,
            pointer: None,
            entered: None,
            lock: None,
            pressed: None,
            hand: Hand::default(),
            clipboard: Clipboard::at(
                (name, &seat),
                through.data.as_ref(),
                through.primary.as_ref(),
                queue,
            ),
            dragging: Dragging::default(),
            composing: Composing::at((name, &seat), through.writing.as_ref(), queue),
            pens: Pens::at((name, &seat), through.tablets.as_ref(), queue),
            keyboard: None,
            has_the_keyboard: false,
            keys: Vec::new(),
            typing: Typing::default(),
            is_over_the_window: false,
            buttons: Vec::new(),
            scroll: Scroll::default(),
            seat,
        }
    }

    const fn points_at_the_window(&self) -> bool {
        self.is_over_the_window || self.pens.is_over_the_window()
    }

    fn goes_back(self) {
        self.composing.goes_back();
        self.clipboard.goes_back();
        self.pens.goes_back();
        self.seat.release();
    }
}

impl Seats {
    pub fn through(through: Through) -> Self {
        Self {
            through,
            seated: Vec::new(),
            last_heard: None,
            last_pressed: None,
            modifiers: Modifiers::default(),
        }
    }

    pub const fn are_empty(&self) -> bool {
        self.seated.is_empty()
    }

    pub fn comes(
        &mut self,
        registry: &WlRegistry,
        (interface, name, version): (&str, u32, u32),
        queue: &QueueHandle<State>,
    ) {
        let is_one = interface == WlSeat::interface().name && version >= OLDEST_UNDERSTOOD;

        if !is_one || self.seated.len() >= MOST_SEATS {
            return;
        }

        let called = SeatName(name);
        let seat = registry.bind(name, version.min(NEWEST_UNDERSTOOD), queue, called);

        self.seated
            .push(Seated::at(called, seat, &self.through, queue));
    }

    pub fn known(&mut self, name: SeatName) -> Option<&mut Seated> {
        self.seated.iter_mut().find(|seated| seated.name == name)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Seated> {
        self.seated.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Seated> {
        self.seated.iter_mut()
    }

    fn last_heard_first(&self) -> impl Iterator<Item = &Seated> {
        let is_the_last = |seated: &&Seated| Some(seated.name) == self.last_heard;

        self.seated.iter().find(is_the_last).into_iter().chain(
            self.seated
                .iter()
                .filter(move |seated| !is_the_last(seated)),
        )
    }

    fn last_to_be_heard(&mut self) -> Option<&mut Seated> {
        let name = self.last_heard_first().next()?.name;

        self.known(name)
    }

    fn hears(&mut self, name: SeatName, serial: u32) {
        if let Some(seated) = self.known(name) {
            seated.clipboard.serial = Some(serial);
            self.last_heard = Some(name);
        }
    }

    fn others(&self, name: SeatName) -> impl Iterator<Item = &Seated> {
        self.seated.iter().filter(move |seated| seated.name != name)
    }

    fn another_holds_the_key(&self, name: SeatName, code: u32) -> bool {
        self.others(name).any(|other| other.keys.contains(&code))
    }

    fn another_holds_the_button(&self, name: SeatName, code: u32) -> bool {
        self.others(name).any(|other| other.buttons.contains(&code))
    }

    fn have_the_keyboard(&self) -> bool {
        self.seated.iter().any(|seated| seated.has_the_keyboard)
    }

    pub fn point_at_the_window(&self) -> bool {
        self.seated.iter().any(Seated::points_at_the_window)
    }

    pub fn copy(&mut self, board: Board, text: &str, queue: &QueueHandle<State>) {
        if let Some(seated) = self.last_to_be_heard() {
            seated.clipboard.copy(board, text, queue);
        }
    }

    pub fn ask_to_paste(&mut self, board: Board) {
        if let Some(seated) = self.last_to_be_heard() {
            seated.clipboard.ask_to_paste(board);
        }
    }

    pub fn take_what_was_pasted(&mut self, board: Board) -> Option<String> {
        self.seated
            .iter_mut()
            .find_map(|seated| seated.clipboard.take_what_was_pasted(board))
    }

    pub fn take_the_picture_pasted(&mut self) -> Option<Vec<u8>> {
        self.seated
            .iter_mut()
            .find_map(|seated| seated.clipboard.data.take_the_picture_pasted())
    }

    pub fn take_text(&mut self, writing: Option<&Writing>, scale: Scale) {
        for seated in &mut self.seated {
            seated.composing.takes_text(writing, scale);
        }
    }

    pub fn typed_by(&self, key: Key) -> Option<char> {
        let code = code_of(key)?;

        self.last_heard_first()
            .find_map(|seated| seated.typing.typed_by(code))
    }

    pub fn caps(&self) -> Caps {
        self.last_heard_first()
            .map(|seated| seated.typing.caps())
            .find(|caps| !caps.are_unknown())
            .cloned()
            .unwrap_or_default()
    }

    pub fn repeat(&mut self, events: &mut Vec<Event>) {
        let now = Instant::now();

        for seated in &mut self.seated {
            seated.typing.repeat(now, events);
        }
    }

    pub fn go_on(&mut self, events: &mut Vec<Event>) {
        for seated in &mut self.seated {
            seated.clipboard.goes_on();
            seated.dragging.goes_on(events);
        }
    }

    pub fn wait_no_later_than(&self) -> Option<Instant> {
        self.seated
            .iter()
            .flat_map(|seated| {
                [
                    seated.typing.repeats_at(),
                    seated.clipboard.gives_up_at(),
                    seated.dragging.gives_up_at(),
                ]
            })
            .flatten()
            .min()
    }
}

impl State {
    fn says_what_modifies(&mut self) {
        let held = self
            .seats
            .iter()
            .map(|seated| seated.typing.modifiers())
            .fold(Modifiers::default(), either);

        if mem::replace(&mut self.seats.modifiers, held) != held {
            self.events.push(Event::Modified(held));
        }
    }

    fn the_keyboard_comes(&mut self, name: SeatName) {
        let was_there = self.seats.have_the_keyboard();

        if let Some(seated) = self.seats.known(name) {
            seated.has_the_keyboard = true;

            if !was_there {
                self.events.push(Event::Focused(true));
            }
        }
    }

    fn the_keyboard_leaves(&mut self, name: SeatName) {
        self.lets_the_pointer_go(name);

        let Some(seated) = self.seats.known(name) else {
            return;
        };

        let had_it = mem::take(&mut seated.has_the_keyboard);
        let keys = mem::take(&mut seated.keys);

        seated.typing.let_go();
        self.says_what_modifies();

        if !had_it {
            return;
        }

        if !self.seats.have_the_keyboard() {
            self.events.push(Event::Focused(false));

            return;
        }

        for code in keys {
            if !self.seats.another_holds_the_key(name, code) {
                self.events.push(Event::Key {
                    key: key_at(code),
                    press: Press::Released,
                });
            }
        }
    }

    fn a_key_is_struck(&mut self, name: SeatName, code: u32, press: Press) {
        let is_held_by_another = self.seats.another_holds_the_key(name, code);
        let Some(seated) = self.seats.known(name) else {
            return;
        };

        seated.keys.retain(|held| *held != code);

        if press == Press::Pressed && seated.keys.len() < MOST_KEYS_HELD {
            seated.keys.push(code);
        }

        if !is_held_by_another {
            self.events.push(Event::Key {
                key: key_at(code),
                press,
            });
        }

        seated.typing.press(code, press, &mut self.events);
    }

    pub fn lets_the_buttons_go(&mut self, name: SeatName) {
        let Some(seated) = self.seats.known(name) else {
            return;
        };

        for code in mem::take(&mut seated.buttons) {
            if !self.seats.another_holds_the_button(name, code) {
                self.events.push(Event::PointerButton {
                    button: button_of(code),
                    press: Press::Released,
                });
            }
        }
    }

    pub fn a_button_is_struck(
        &mut self,
        name: SeatName,
        (code, press): (u32, Press),
        serial: Option<u32>,
        time: u32,
    ) {
        if let Some(serial) = serial {
            self.seats.hears(name, serial);
        }

        let Some(seated) = self.seats.known(name) else {
            return;
        };

        seated.buttons.retain(|held| *held != code);

        if serial.is_some() && press == Press::Pressed {
            seated.pressed = serial;
            self.seats.last_pressed = Some(name);
        }

        let button = button_of(code);
        let stroke = Stroke {
            button,
            press,
            time,
        };

        if self.strikes_the_frame(name, stroke) {
            return;
        }

        let is_held_by_another = self.seats.another_holds_the_button(name, code);

        if press == Press::Pressed
            && let Some(seated) = self.seats.known(name)
        {
            seated.buttons.push(code);
        }

        if !is_held_by_another {
            self.events.push(Event::PointerButton { button, press });
        }
    }

    pub fn is_pointed_away_from(&mut self, name: SeatName) {
        self.lets_the_buttons_go(name);

        if !self.seats.point_at_the_window() {
            self.events.push(Event::PointerLeft);
        }
    }

    fn the_pointer_enters(
        &mut self,
        name: SeatName,
        (serial, surface): (u32, &WlSurface),
        at: [f64; 2],
    ) {
        let part = self.part_pointed_at(surface);
        let Some(seated) = self.seats.known(name) else {
            return;
        };

        seated.entered = Some(serial);
        seated.is_over_the_window = part.is_none();

        if let Some(part) = part {
            self.moves_over_the_frame(name, part, at);
            self.show_the_cursor(name);

            return;
        }

        self.show_the_cursor(name);
        self.events.push(Event::PointerEntered {
            at: self.scale.position_in_pixels(at[0], at[1]),
        });
    }

    fn the_pointer_leaves(&mut self, name: SeatName) {
        let Some(seated) = self.seats.known(name) else {
            return;
        };

        if seated.entered.take().is_none() {
            return;
        }

        seated.is_over_the_window = false;

        if !self.leaves_the_frame(name) {
            self.is_pointed_away_from(name);
        }
    }

    fn the_pointer_moves(&mut self, name: SeatName, at: [f64; 2]) {
        if !self.goes_on_over_the_frame(name, at) {
            self.events.push(Event::PointerMoved {
                to: self.scale.position_in_pixels(at[0], at[1]),
            });
        }
    }

    fn the_keyboard_is_gone(&mut self, name: SeatName) {
        self.the_keyboard_leaves(name);

        if let Some(keyboard) = self
            .seats
            .known(name)
            .and_then(|seated| seated.keyboard.take())
        {
            keyboard.release();
        }
    }

    fn the_pointer_is_gone(&mut self, name: SeatName) {
        self.the_pointer_leaves(name);
        self.lets_the_pointer_go(name);

        let Some(seated) = self.seats.known(name) else {
            return;
        };

        if let Some(cursor) = seated.cursor.take() {
            cursor.destroy();
        }

        if let Some(drawn) = seated.drawn_pointer.take() {
            drawn.goes_back();
        }

        if let Some(pointer) = seated.pointer.take() {
            pointer.release();
        }
    }

    fn a_seat_goes(&mut self, name: SeatName) {
        self.the_tool_leaves(name);
        self.the_pointer_is_gone(name);
        self.the_keyboard_is_gone(name);

        let Some(at) = self.seats.iter().position(|seated| seated.name == name) else {
            return;
        };
        let mut gone = self.seats.seated.remove(at);

        gone.pens.lets_every_pad_go(&mut self.events);
        gone.composing.is_left(&mut self.events);
        gone.dragging.is_over(&mut self.events);
        gone.goes_back();
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        state: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => {
                state
                    .seats
                    .comes(registry, (&interface, name, version), queue);
                state.an_output_comes(registry, (&interface, name, version), queue);
            }

            wl_registry::Event::GlobalRemove { name } => {
                state.a_seat_goes(SeatName(name));
                state.an_output_goes(name);
            }

            _ => {}
        }
    }
}

impl Dispatch<WlSeat, SeatName> for State {
    fn event(
        state: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        name: &SeatName,
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        else {
            return;
        };

        let types = capabilities.contains(Capability::Keyboard);
        let points = capabilities.contains(Capability::Pointer);

        if !types {
            state.the_keyboard_is_gone(*name);
        }

        if !points {
            state.the_pointer_is_gone(*name);
        }

        let Seats {
            through, seated, ..
        } = &mut state.seats;
        let Some(seated) = seated.iter_mut().find(|seated| seated.name == *name) else {
            return;
        };

        if types && seated.keyboard.is_none() {
            seated.keyboard = Some(seat.get_keyboard(queue, *name));
        }

        if points && seated.pointer.is_none() {
            let pointer = seat.get_pointer(queue, *name);

            seated.cursor = through
                .shapes
                .as_ref()
                .map(|shapes| shapes.get_pointer(&pointer, queue, ()));
            seated.pointer = Some(pointer);
        }
    }
}

impl Dispatch<WlKeyboard, SeatName> for State {
    fn event(
        state: &mut Self,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        name: &SeatName,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Enter { serial, .. } => {
                state.seats.hears(*name, serial);
                state.the_keyboard_comes(*name);
            }

            wl_keyboard::Event::Leave { .. } => state.the_keyboard_leaves(*name),

            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(pressed @ (KeyState::Pressed | KeyState::Released)),
                serial,
                ..
            } => {
                state.seats.hears(*name, serial);
                state.a_key_is_struck(*name, key, press_of(pressed == KeyState::Pressed));
            }

            wl_keyboard::Event::Keymap {
                format: WEnum::Value(KeymapFormat::XkbV1),
                fd,
                size,
            } => {
                if let Some(seated) = state.seats.known(*name) {
                    seated.typing.lay_out(fd, size);
                }
            }

            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => {
                if let Some(seated) = state.seats.known(*name) {
                    seated
                        .typing
                        .modify([mods_depressed, mods_latched, mods_locked], group);
                }

                state.says_what_modifies();
            }

            wl_keyboard::Event::RepeatInfo { rate, delay } => {
                if let Some(seated) = state.seats.known(*name) {
                    seated.typing.repeats(rate, delay);
                }
            }

            _ => {}
        }
    }
}

impl Dispatch<WlPointer, SeatName> for State {
    fn event(
        state: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        name: &SeatName,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let factor = state.scale.factor();
        let Some(Seated { scroll, hand, .. }) = state.seats.known(*name) else {
            return;
        };

        match event {
            wl_pointer::Event::Enter {
                serial,
                surface,
                surface_x,
                surface_y,
            } => state.the_pointer_enters(*name, (serial, &surface), [surface_x, surface_y]),

            wl_pointer::Event::Leave { .. } => state.the_pointer_leaves(*name),

            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => state.the_pointer_moves(*name, [surface_x, surface_y]),

            wl_pointer::Event::Button {
                button,
                state: WEnum::Value(pressed),
                serial,
                time,
            } => {
                let press = press_of(pressed == ButtonState::Pressed);

                state.a_button_is_struck(*name, (button, press), Some(serial), time);
            }

            wl_pointer::Event::Axis {
                axis: WEnum::Value(axis),
                value,
                ..
            } => {
                let pixels = value * factor;

                match axis {
                    Axis::HorizontalScroll => scroll.pixels_right += pixels,
                    Axis::VerticalScroll => scroll.pixels_down += pixels,
                    _ => {}
                }
            }

            wl_pointer::Event::AxisValue120 {
                axis: WEnum::Value(axis),
                value120,
            } => {
                let notches = f64::from(value120) / PARTS_OF_A_NOTCH;

                match axis {
                    Axis::HorizontalScroll => scroll.notches_right += notches,
                    Axis::VerticalScroll => scroll.notches_down += notches,
                    _ => {}
                }
            }

            wl_pointer::Event::Frame => {
                let scroll = mem::take(scroll);

                if !scroll.is_nothing() && !hand.is_over_the_frame() {
                    state.events.push(Event::Scrolled(scroll));
                }
            }

            _ => {}
        }
    }
}
