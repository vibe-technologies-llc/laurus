use std::{num::NonZeroU32, time::Instant};

use laurus_platform::{
    Cursor, Decorations, Edge, Event, Extent, Framing, Press, Scale, Scroll, Size, Steer,
};
use rustix::time::ClockId;
use wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum, delegate_noop,
    globals::GlobalListContents,
    protocol::{
        wl_buffer::WlBuffer,
        wl_compositor::WlCompositor,
        wl_keyboard::{self, KeyState, KeymapFormat, WlKeyboard},
        wl_pointer::{self, Axis, ButtonState, WlPointer},
        wl_registry::WlRegistry,
        wl_seat::{self, Capability, WlSeat},
        wl_surface::{self, WlSurface},
    },
};
use wayland_protocols::{
    wp::{
        content_type::v1::client::{
            wp_content_type_manager_v1::WpContentTypeManagerV1, wp_content_type_v1::WpContentTypeV1,
        },
        cursor_shape::v1::client::{
            wp_cursor_shape_device_v1::WpCursorShapeDeviceV1,
            wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
        },
        fractional_scale::v1::client::{
            wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
            wp_fractional_scale_v1::{self, WpFractionalScaleV1},
        },
        single_pixel_buffer::v1::client::wp_single_pixel_buffer_manager_v1::WpSinglePixelBufferManagerV1,
        viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
    },
    xdg::{
        decoration::zv1::client::{
            zxdg_decoration_manager_v1::ZxdgDecorationManagerV1,
            zxdg_toplevel_decoration_v1::{self, Mode, ZxdgToplevelDecorationV1},
        },
        shell::client::{
            xdg_surface::{self, XdgSurface},
            xdg_toplevel::{self, ResizeEdge, XdgToplevel},
            xdg_wm_base::{self, XdgWmBase},
        },
    },
};

use crate::{
    clipboard::Clipboard,
    colour::Colour,
    composing::Composing,
    dragging::Dragging,
    frame::{Frame, Stroke},
    held::Holding,
    keys::{button_of, key_at},
    pens::Pens,
    typing::Typing,
};

const PARTS_OF_A_NOTCH: f64 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scaling {
    Fractional,
    WholeThroughTheViewport,
    WholeThroughTheBuffer,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Suggested {
    pub extent: Option<Extent>,
    pub fills_the_screen: bool,
    pub is_maximized: bool,
    pub is_tiled: bool,
    pub is_active: bool,
    pub decorations: Option<Decorations>,
    pub offers: Option<Offers>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offers {
    pub minimizing: bool,
    pub maximizing: bool,
}

pub struct State {
    pub events: Vec<Event>,
    pub queue: QueueHandle<Self>,
    pub surface: WlSurface,
    pub shell_surface: XdgSurface,
    pub toplevel: XdgToplevel,
    pub seat: WlSeat,
    pub frame: Option<Frame>,
    pub is_active: bool,
    pub viewport: Option<WpViewport>,
    pub scaling: Scaling,
    pub suggested: Suggested,
    pub fills_the_screen: bool,
    pub framing: Framing,
    pub pressed: Option<u32>,
    pub held: Vec<u32>,
    pub extent: Extent,
    pub extent_apart_from_the_screen: Extent,
    pub scale: Scale,
    pub announced: Option<(Size, Scale)>,
    pub configured: bool,
    pub blank: Option<WlBuffer>,
    pub seen_by: Option<ClockId>,
    pub cursor_shapes: Option<WpCursorShapeManagerV1>,
    pub keyboard: Option<WlKeyboard>,
    pub pointer: Option<WlPointer>,
    pub cursor: Option<WpCursorShapeDeviceV1>,
    pub points_with: Cursor,
    pub typing: Typing,
    pub holding: Holding,
    pub scroll: Scroll,
    pub colour: Colour,
    pub clipboard: Clipboard,
    pub dragging: Dragging,
    pub composing: Composing,
    pub pens: Pens,
}

impl State {
    pub fn size(&self) -> Size {
        self.extent.in_pixels(self.scale)
    }

    pub fn paint_blank(&self) {
        let Some(blank) = &self.blank else {
            return;
        };

        self.surface.attach(Some(blank), 0, 0);
        self.surface.damage_buffer(0, 0, 1, 1);
        self.surface.commit();
    }

    pub fn repeat(&mut self) {
        self.typing.repeat(Instant::now(), &mut self.events);
    }

    fn announce(&mut self) {
        let now = (self.size(), self.scale);

        if self.configured && self.announced != Some(now) {
            self.announced = Some(now);
            self.events.push(Event::Resized {
                size: now.0,
                scale: now.1,
            });
        }
    }

    fn rescale(&mut self, scale: Scale) {
        self.scale = scale;
        self.follow_the_frame();
        self.announce();
    }

    pub fn lets_the_buttons_go(&mut self) {
        for code in self.held.drain(..) {
            self.events.push(Event::PointerButton {
                button: button_of(code),
                press: Press::Released,
            });
        }
    }

    pub fn a_button_is_struck(&mut self, code: u32, press: Press, serial: Option<u32>, time: u32) {
        self.held.retain(|held| *held != code);

        if serial.is_some() {
            self.clipboard.serial = serial;
        }

        if serial.is_some() && press == Press::Pressed {
            self.pressed = serial;
        }

        let stroke = Stroke {
            button: button_of(code),
            press,
            time,
        };

        if self.strikes_the_frame(stroke) {
            return;
        }

        if press == Press::Pressed {
            self.held.push(code);
        }

        self.events.push(Event::PointerButton {
            button: button_of(code),
            press,
        });
    }

    pub fn steer(&mut self, steer: Steer) {
        match steer {
            Steer::Minimize => self.toplevel.set_minimized(),
            Steer::Maximize => self.toplevel.set_maximized(),
            Steer::Restore => self.toplevel.unset_maximized(),

            Steer::Move => {
                if let Some(serial) = self.pressed {
                    self.toplevel._move(&self.seat, serial);
                    self.lets_the_buttons_go();
                }
            }

            Steer::Resize(edge) => {
                if let Some(serial) = self.pressed {
                    self.toplevel
                        .resize(&self.seat, serial, resize_edge_of(edge));
                    self.lets_the_buttons_go();
                }
            }
        }
    }

    const fn decorations_of(&self, mode: Mode) -> Option<Decorations> {
        match mode {
            Mode::ServerSide => Some(Decorations::ByTheCompositor),

            Mode::ClientSide => Some(if self.frame.is_some() {
                Decorations::ByTheBackend
            } else {
                Decorations::ByTheWindow
            }),

            _ => None,
        }
    }

    fn settle(&mut self) {
        let Suggested {
            extent,
            fills_the_screen,
            is_maximized,
            is_tiled,
            is_active,
            decorations,
            offers,
        } = self.suggested;

        self.framing.is_maximized = is_maximized;
        self.framing.is_tiled = is_tiled;
        self.is_active = is_active;

        if let Some(decorations) = decorations {
            self.framing.decorations = decorations;
        }

        if let Some(Offers {
            minimizing,
            maximizing,
        }) = offers
        {
            self.framing.can_be_minimized = minimizing;
            self.framing.can_be_maximized = maximizing;
        }

        if !self.fills_the_screen && fills_the_screen {
            self.extent_apart_from_the_screen = self.extent;
        }

        let unsaid = if self.fills_the_screen && !fills_the_screen {
            self.extent_apart_from_the_screen
        } else {
            self.extent
        };

        self.fills_the_screen = fills_the_screen;
        self.extent = extent.map_or(unsaid, |whole| self.within_the_frame(whole));
        self.suggested.extent = None;

        if let Some(viewport) = &self.viewport {
            viewport.set_destination(points(self.extent.width), points(self.extent.height));
        }

        self.configured = true;
        self.follow_the_frame();
        self.announce();
        self.paint_blank();
    }
}

pub fn points(side: NonZeroU32) -> i32 {
    i32::try_from(side.get()).unwrap_or(i32::MAX)
}

fn side(points: i32) -> Option<NonZeroU32> {
    u32::try_from(points).ok().and_then(NonZeroU32::new)
}

fn words(array: &[u8]) -> impl Iterator<Item = u32> {
    let (words, _) = array.as_chunks();

    words.iter().map(|word| u32::from_ne_bytes(*word))
}

fn says(states: &[u8], wanted: &[xdg_toplevel::State]) -> bool {
    words(states).any(|state| wanted.iter().any(|wanted| u32::from(*wanted) == state))
}

fn offers_of(capabilities: &[u8]) -> Offers {
    let offers = |wanted: xdg_toplevel::WmCapabilities| {
        words(capabilities).any(|capability| capability == u32::from(wanted))
    };

    Offers {
        minimizing: offers(xdg_toplevel::WmCapabilities::Minimize),
        maximizing: offers(xdg_toplevel::WmCapabilities::Maximize),
    }
}

const fn resize_edge_of(edge: Edge) -> ResizeEdge {
    match edge {
        Edge::Top => ResizeEdge::Top,
        Edge::Bottom => ResizeEdge::Bottom,
        Edge::Left => ResizeEdge::Left,
        Edge::Right => ResizeEdge::Right,
        Edge::TopLeft => ResizeEdge::TopLeft,
        Edge::TopRight => ResizeEdge::TopRight,
        Edge::BottomLeft => ResizeEdge::BottomLeft,
        Edge::BottomRight => ResizeEdge::BottomRight,
    }
}

fn press_of(pressed: bool) -> Press {
    if pressed {
        Press::Pressed
    } else {
        Press::Released
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as wayland_client::Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<XdgWmBase, ()> for State {
    fn event(
        _: &mut Self,
        shell: &XdgWmBase,
        event: xdg_wm_base::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            shell.pong(serial);
        }
    }
}

impl Dispatch<XdgSurface, ()> for State {
    fn event(
        state: &mut Self,
        shell_surface: &XdgSurface,
        event: xdg_surface::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            shell_surface.ack_configure(serial);
            state.settle();
        }
    }
}

impl Dispatch<XdgToplevel, ()> for State {
    fn event(
        state: &mut Self,
        _: &XdgToplevel,
        event: xdg_toplevel::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure {
                width,
                height,
                states,
            } => {
                use xdg_toplevel::State::{
                    Activated, Fullscreen, Maximized, TiledBottom, TiledLeft, TiledRight, TiledTop,
                };

                state.suggested = Suggested {
                    extent: side(width)
                        .zip(side(height))
                        .map(|(width, height)| Extent::new(width, height)),
                    fills_the_screen: says(&states, &[Fullscreen]),
                    is_maximized: says(&states, &[Maximized]),
                    is_tiled: says(&states, &[TiledLeft, TiledRight, TiledTop, TiledBottom]),
                    is_active: says(&states, &[Activated]),
                    ..state.suggested
                };
            }

            xdg_toplevel::Event::WmCapabilities { capabilities } => {
                state.suggested.offers = Some(offers_of(&capabilities));
            }

            xdg_toplevel::Event::Close => state.events.push(Event::CloseRequested),
            _ => {}
        }
    }
}

impl Dispatch<WlSurface, ()> for State {
    fn event(
        state: &mut Self,
        surface: &WlSurface,
        event: wl_surface::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let wl_surface::Event::PreferredBufferScale { factor } = event else {
            return;
        };
        let Some(whole) = side(factor) else {
            return;
        };

        match state.scaling {
            Scaling::Fractional => {}
            Scaling::WholeThroughTheViewport => state.rescale(Scale::whole(whole)),

            Scaling::WholeThroughTheBuffer => {
                surface.set_buffer_scale(factor);
                state.rescale(Scale::whole(whole));
            }
        }
    }
}

impl Dispatch<WpFractionalScaleV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event
            && let Some(parts) = NonZeroU32::new(scale)
        {
            state.rescale(Scale::of_parts(parts));
        }
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        else {
            return;
        };

        match (capabilities.contains(Capability::Keyboard), &state.keyboard) {
            (true, None) => state.keyboard = Some(seat.get_keyboard(queue, ())),

            (false, Some(keyboard)) => {
                keyboard.release();
                state.keyboard = None;
            }

            _ => {}
        }

        match (capabilities.contains(Capability::Pointer), &state.pointer) {
            (true, None) => {
                let pointer = seat.get_pointer(queue, ());

                state.cursor = state
                    .cursor_shapes
                    .as_ref()
                    .map(|shapes| shapes.get_pointer(&pointer, queue, ()));
                state.pointer = Some(pointer);
            }

            (false, Some(pointer)) => {
                state.holding.let_go();

                if let Some(cursor) = state.cursor.take() {
                    cursor.destroy();
                }

                pointer.release();
                state.pointer = None;
            }

            _ => {}
        }
    }
}

impl Dispatch<WlKeyboard, ()> for State {
    fn event(
        state: &mut Self,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Enter { serial, .. } => {
                state.clipboard.serial = Some(serial);
                state.events.push(Event::Focused(true));
            }

            wl_keyboard::Event::Leave { .. } => {
                state.let_the_pointer_go();
                state.typing.let_go(&mut state.events);
                state.events.push(Event::Focused(false));
            }

            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(pressed @ (KeyState::Pressed | KeyState::Released)),
                serial,
                ..
            } => {
                state.clipboard.serial = Some(serial);

                let press = press_of(pressed == KeyState::Pressed);

                state.events.push(Event::Key {
                    key: key_at(key),
                    press,
                });
                state.typing.press(key, press, &mut state.events);
            }

            wl_keyboard::Event::Keymap {
                format: WEnum::Value(KeymapFormat::XkbV1),
                fd,
                size,
            } => state.typing.lay_out(fd, size),

            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => state.typing.modify(
                [mods_depressed, mods_latched, mods_locked],
                group,
                &mut state.events,
            ),

            wl_keyboard::Event::RepeatInfo { rate, delay } => state.typing.repeats(rate, delay),
            _ => {}
        }
    }
}

impl Dispatch<WlPointer, ()> for State {
    fn event(
        state: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                serial,
                surface,
                surface_x,
                surface_y,
            } => {
                state.holding.entered = Some(serial);

                if let Some(part) = state.part_pointed_at(&surface) {
                    state.moves_over_the_frame(part, [surface_x, surface_y]);
                    state.show_the_cursor();

                    return;
                }

                state.show_the_cursor();

                state.events.push(Event::PointerEntered {
                    at: state.scale.position_in_pixels(surface_x, surface_y),
                });
            }

            wl_pointer::Event::Leave { .. } => {
                state.holding.entered = None;

                if !state.leaves_the_frame() {
                    state.lets_the_buttons_go();
                    state.events.push(Event::PointerLeft);
                }
            }

            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                if !state.goes_on_over_the_frame([surface_x, surface_y]) {
                    state.events.push(Event::PointerMoved {
                        to: state.scale.position_in_pixels(surface_x, surface_y),
                    });
                }
            }

            wl_pointer::Event::Button {
                button,
                state: WEnum::Value(pressed),
                serial,
                time,
            } => {
                let press = press_of(pressed == ButtonState::Pressed);

                state.a_button_is_struck(button, press, Some(serial), time);
            }

            wl_pointer::Event::Axis {
                axis: WEnum::Value(axis),
                value,
                ..
            } => {
                let pixels = value * state.scale.factor();

                match axis {
                    Axis::HorizontalScroll => state.scroll.pixels_right += pixels,
                    Axis::VerticalScroll => state.scroll.pixels_down += pixels,
                    _ => {}
                }
            }

            wl_pointer::Event::AxisValue120 {
                axis: WEnum::Value(axis),
                value120,
            } => {
                let notches = f64::from(value120) / PARTS_OF_A_NOTCH;

                match axis {
                    Axis::HorizontalScroll => state.scroll.notches_right += notches,
                    Axis::VerticalScroll => state.scroll.notches_down += notches,
                    _ => {}
                }
            }

            wl_pointer::Event::Frame => {
                let scroll = std::mem::take(&mut state.scroll);

                if !scroll.is_nothing() && !state.is_over_the_frame() {
                    state.events.push(Event::Scrolled(scroll));
                }
            }

            _ => {}
        }
    }
}

impl Dispatch<ZxdgToplevelDecorationV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZxdgToplevelDecorationV1,
        event: zxdg_toplevel_decoration_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zxdg_toplevel_decoration_v1::Event::Configure {
            mode: WEnum::Value(mode),
        } = event
        {
            state.suggested.decorations = state.decorations_of(mode);
        }
    }
}

delegate_noop!(State: WlCompositor);
delegate_noop!(State: WpContentTypeManagerV1);
delegate_noop!(State: WpContentTypeV1);
delegate_noop!(State: WpViewporter);
delegate_noop!(State: WpViewport);
delegate_noop!(State: WpFractionalScaleManagerV1);
delegate_noop!(State: WpSinglePixelBufferManagerV1);
delegate_noop!(State: WpCursorShapeManagerV1);
delegate_noop!(State: WpCursorShapeDeviceV1);
delegate_noop!(State: ZxdgDecorationManagerV1);
delegate_noop!(State: ignore WlBuffer);
