use std::num::NonZeroU32;

use laurus_platform::{Cursor, Decorations, Edge, Event, Extent, Framing, Scale, Size, Steer};
use rustix::time::ClockId;
use wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum, delegate_noop,
    protocol::{
        wl_buffer::WlBuffer,
        wl_compositor::WlCompositor,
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
    colour::Colour,
    frame::Frame,
    pointers::Pointers,
    screens::Screens,
    seats::{SeatName, Seats},
};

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
    pub frame: Option<Frame>,
    pub is_active: bool,
    pub viewport: Option<WpViewport>,
    pub scaling: Scaling,
    pub suggested: Suggested,
    pub fills_the_screen: bool,
    pub framing: Framing,
    pub extent: Extent,
    pub extent_apart_from_the_screen: Extent,
    pub scale: Scale,
    pub announced: Option<(Size, Scale)>,
    pub configured: bool,
    pub blank: Option<WlBuffer>,
    pub seen_by: Option<ClockId>,
    pub points_with: Cursor,
    pub pointers: Pointers,
    pub colour: Colour,
    pub seats: Seats,
    pub screens: Screens,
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
        self.seats.repeat(&mut self.events);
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

    pub fn steer(&mut self, steer: Steer) {
        if let Some(name) = self.seats.last_pressed {
            self.is_steered_by(name, steer);
        } else {
            self.is_steered(steer);
        }
    }

    fn is_steered(&self, steer: Steer) {
        match steer {
            Steer::Minimize => self.toplevel.set_minimized(),
            Steer::Maximize => self.toplevel.set_maximized(),
            Steer::Restore => self.toplevel.unset_maximized(),
            Steer::Move | Steer::Resize(_) => {}
        }
    }

    pub fn is_steered_by(&mut self, name: SeatName, steer: Steer) {
        let by = self
            .seats
            .known(name)
            .and_then(|seated| Some((&seated.seat, seated.pressed?)));

        match (steer, by) {
            (Steer::Move, Some((seat, serial))) => self.toplevel._move(seat, serial),

            (Steer::Resize(edge), Some((seat, serial))) => {
                self.toplevel.resize(seat, serial, resize_edge_of(edge));
            }

            _ => return self.is_steered(steer),
        }

        self.lets_the_buttons_go(name);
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

        if self.fills_the_screen != fills_the_screen {
            self.screens.wants_to_fill = fills_the_screen;
        }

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
