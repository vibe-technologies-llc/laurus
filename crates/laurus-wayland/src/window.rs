use std::{
    any::Any, ffi::OsStr, ops::RangeInclusive, os::unix::net::UnixStream, sync::Arc, time::Instant,
};

use laurus_color::ImageDescription;
use laurus_platform::{
    Board, Caps, Cursor, Decorations, Event, Framing, Key, Picture, PointerPicture, Request, Scale,
    ScreenNamed, Size, Steer, Wait, Writing,
};
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    io::Errno,
};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle,
    backend::WaylandError,
    globals::{GlobalList, registry_queue_init},
    protocol::{
        wl_compositor::WlCompositor, wl_data_device_manager::WlDataDeviceManager, wl_seat::WlSeat,
        wl_subcompositor::WlSubcompositor, wl_surface::WlSurface,
    },
};
use wayland_protocols::{
    wp::{
        color_management::v1::client::wp_color_manager_v1::WpColorManagerV1,
        content_type::v1::client::{
            wp_content_type_manager_v1::WpContentTypeManagerV1, wp_content_type_v1::Type,
        },
        cursor_shape::v1::client::wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
        fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
        idle_inhibit::zv1::client::zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1,
        pointer_constraints::zv1::client::zwp_pointer_constraints_v1::ZwpPointerConstraintsV1,
        presentation_time::client::wp_presentation::WpPresentation,
        primary_selection::zv1::client::zwp_primary_selection_device_manager_v1::ZwpPrimarySelectionDeviceManagerV1,
        single_pixel_buffer::v1::client::wp_single_pixel_buffer_manager_v1::WpSinglePixelBufferManagerV1,
        tablet::zv2::client::zwp_tablet_manager_v2::ZwpTabletManagerV2,
        text_input::zv3::client::zwp_text_input_manager_v3::ZwpTextInputManagerV3,
        viewporter::client::wp_viewporter::WpViewporter,
    },
    xdg::{
        activation::v1::client::xdg_activation_v1::XdgActivationV1,
        decoration::zv1::client::{
            zxdg_decoration_manager_v1::ZxdgDecorationManagerV1, zxdg_toplevel_decoration_v1::Mode,
        },
        shell::client::{xdg_toplevel::XdgToplevel, xdg_wm_base::XdgWmBase},
        toplevel_icon::v1::client::xdg_toplevel_icon_manager_v1::XdgToplevelIconManagerV1,
    },
};

use crate::{
    activation::Token,
    awake::Awake,
    colour::Colour,
    error::{Error, Op, Result},
    frame::{Frame, Means},
    held::Protocols,
    icon,
    pointers::{Drawing, Pointers},
    screens::Screens,
    seats::{Seats, Through},
    state::{Scaling, State, Suggested, points},
};

const COMPOSITOR: RangeInclusive<u32> = 4..=6;
const SHELL: RangeInclusive<u32> = 1..=6;
const DATA_DEVICE_MANAGER: RangeInclusive<u32> = 1..=3;
const TABLET_MANAGER: RangeInclusive<u32> = 1..=1;
const TEXT_INPUT_MANAGER: RangeInclusive<u32> = 1..=1;
const ONLY_VERSION: RangeInclusive<u32> = 1..=1;
const COLOUR_MANAGER: RangeInclusive<u32> = 1..=3;
const SINGLE_PIXEL_BUFFER: &str = "wp_single_pixel_buffer_manager_v1";
const VIEWPORTER: &str = "wp_viewporter";
const SHARED_MEMORY: RangeInclusive<u32> = 1..=1;
const PRESENTATION_THAT_SAYS_WHEN_THE_REFRESH_VARIES: RangeInclusive<u32> = 1..=1;
const OPAQUE: u32 = u32::MAX;

pub struct Window {
    queue: EventQueue<State>,
    state: State,
    presentation: Option<WpPresentation>,
    next: Picture,
    single_pixels: Option<WpSinglePixelBufferManagerV1>,
    awake: Awake,
}

impl Window {
    pub fn colour_is_managed(&self) -> bool {
        self.state.colour.is_managed()
    }

    pub fn open(request: &Request) -> Result<Self> {
        let connection =
            Connection::connect_to_env().map_err(|source| Error::NoSession { source })?;

        Self::opened(&connection, request, Token::of_the_launcher())
    }

    pub fn open_over(compositor: UnixStream, request: &Request) -> Result<Self> {
        let connection =
            Connection::from_socket(compositor).map_err(|source| Error::NoSession { source })?;

        Self::opened(&connection, request, None)
    }

    pub fn open_over_as_launched(
        compositor: UnixStream,
        request: &Request,
        handed: &OsStr,
    ) -> Result<Self> {
        let connection =
            Connection::from_socket(compositor).map_err(|source| Error::NoSession { source })?;

        Self::opened(&connection, request, Token::out_of(handed))
    }

    fn opened(
        connection: &Connection,
        request: &Request,
        launched_by: Option<Token>,
    ) -> Result<Self> {
        let (globals, mut queue) =
            registry_queue_init::<State>(connection).map_err(|source| Error::Globals { source })?;
        let handle = queue.handle();

        let compositor: WlCompositor = required(&globals, &handle, COMPOSITOR)?;
        let shell: XdgWmBase = required(&globals, &handle, SHELL)?;

        let viewporter: Option<WpViewporter> = offered(&globals, &handle, ONLY_VERSION);
        let fractional: Option<WpFractionalScaleManagerV1> =
            offered(&globals, &handle, ONLY_VERSION);
        let decorations: Option<ZxdgDecorationManagerV1> = offered(&globals, &handle, ONLY_VERSION);

        let surface = compositor.create_surface(&handle, ());
        let shell_surface = shell.get_xdg_surface(&surface, &handle, ());
        let toplevel = shell_surface.get_toplevel(&handle, ());

        toplevel.set_title(without_nulls(&request.title));
        toplevel.set_app_id(without_nulls(&request.application));

        if let Some(least) = request.least {
            toplevel.set_min_size(points(least.width), points(least.height));
        }

        introduced(request, &surface, &toplevel, &globals, &handle);

        if let Some(Token(token)) = launched_by {
            match offered::<XdgActivationV1>(&globals, &handle, ONLY_VERSION) {
                Some(activation) => activation.activate(token, &surface),

                None => missing(
                    XdgActivationV1::interface().name,
                    "the window may open behind the one it was started from",
                ),
            }
        }

        let awake = Awake::through(offered(&globals, &handle, ONLY_VERSION));

        if !awake.can_be_kept() {
            missing(
                ZwpIdleInhibitManagerV1::interface().name,
                "the screen may go dark while a game is played",
            );
        }

        let frame = framed(request, &compositor, viewporter.as_ref(), &globals, &handle);
        let framing = Framing {
            decorations: decorated(
                (request.decorations, frame.is_some()),
                decorations.as_ref(),
                &toplevel,
                &handle,
            ),
            ..Framing::default()
        };

        let viewport = viewporter
            .as_ref()
            .map(|viewporter| viewporter.get_viewport(&surface, &handle, ()));
        let scaling = match (&viewport, &fractional) {
            (Some(_), Some(fractional)) => {
                fractional.get_fractional_scale(&surface, &handle, ());
                Scaling::Fractional
            }

            (Some(_), None) => {
                missing(
                    WpFractionalScaleManagerV1::interface().name,
                    "the window is drawn at whole scales only",
                );
                Scaling::WholeThroughTheViewport
            }

            (None, _) => {
                missing(VIEWPORTER, "the window is drawn at whole scales only");
                Scaling::WholeThroughTheBuffer
            }
        };

        let drawing = offered(&globals, &handle, SHARED_MEMORY)
            .zip(viewporter)
            .map(|(memory, viewporter)| Drawing {
                compositor,
                memory,
                viewporter,
            });

        let mut state = State {
            events: Vec::new(),
            queue: handle.clone(),
            surface,
            shell_surface,
            toplevel,
            frame,
            is_active: false,
            viewport,
            scaling,
            suggested: Suggested::default(),
            fills_the_screen: false,
            framing,
            extent: request.extent,
            extent_apart_from_the_screen: request.extent,
            scale: Scale::ONE,
            announced: None,
            configured: false,
            blank: None,
            seen_by: None,
            points_with: Cursor::default(),
            pointers: Pointers::through(drawing),
            colour: Colour::default(),
            seats: Seats::through(what_seats_are_heard_through(&globals, &handle)),
            screens: Screens::default(),
        };

        for global in globals.contents().clone_list() {
            let offered = (global.interface.as_str(), global.name, global.version);

            state.seats.comes(globals.registry(), offered, &handle);
            state.an_output_comes(globals.registry(), offered, &handle);
        }

        while !state.screens.is_heard_of_all() {
            waited_on(&mut queue, &mut state)?;
        }

        state.chooses_the_screen(request.screen.as_ref());

        if request.fills_the_screen {
            state.fills(true);
        }

        if state.seats.are_empty() {
            missing(
                WlSeat::interface().name,
                "nothing is typed or pointed at until one comes",
            );
        }

        let presentation = offered(
            &globals,
            &handle,
            PRESENTATION_THAT_SAYS_WHEN_THE_REFRESH_VARIES,
        );

        if presentation.is_none() {
            missing(
                WpPresentation::interface().name,
                "what moves is stepped by when a frame is begun and not by when it is seen",
            );
        }

        match offered::<WpColorManagerV1>(&globals, &handle, COLOUR_MANAGER) {
            Some(manager) => {
                while !state.colour.heard_all_that_is_accepted {
                    waited_on(&mut queue, &mut state)?;
                }

                state.colour.manage(manager, &state.surface, &handle);
            }

            None => missing(
                WpColorManagerV1::interface().name,
                "pixels are taken for sRGB, without wide gamut or HDR",
            ),
        }

        state.surface.commit();

        while !state.configured || state.colour.is_reading() {
            waited_on(&mut queue, &mut state)?;
        }

        state.colour.says_when_the_preference_changes = true;

        Ok(Self {
            queue,
            state,
            presentation,
            next: Picture(0),
            single_pixels: offered(&globals, &handle, ONLY_VERSION),
            awake,
        })
    }

    pub fn blank(&mut self) -> Result<()> {
        let Some(single_pixels) = &self.single_pixels else {
            return Err(Error::ProtocolMissing {
                protocol: SINGLE_PIXEL_BUFFER,
            });
        };

        if self.state.viewport.is_none() {
            return Err(Error::ProtocolMissing {
                protocol: VIEWPORTER,
            });
        }

        if self.state.blank.is_none() {
            self.state.blank = Some(single_pixels.create_u32_rgba_buffer(
                0,
                0,
                0,
                OPAQUE,
                &self.queue.handle(),
                (),
            ));
        }

        self.state.paint_blank();
        self.flush()
    }

    fn flush(&self) -> Result<()> {
        match self.queue.flush() {
            Err(WaylandError::Io(busy)) if busy.kind() == std::io::ErrorKind::WouldBlock => Ok(()),
            Err(source) => Err(Error::Connection {
                op: Op::Flushing,
                source,
            }),
            Ok(()) => Ok(()),
        }
    }

    fn dispatch(&mut self) -> Result<()> {
        self.queue
            .dispatch_pending(&mut self.state)
            .map(drop)
            .map_err(|source| Error::Dispatch {
                source: Box::new(source),
            })
    }

    fn read(&mut self, wait: Wait) -> Result<()> {
        let Some(reading) = self.queue.prepare_read() else {
            return Ok(());
        };

        let until = match wait {
            Wait::Not => Some(Timespec::default()),
            Wait::UpTo(longest) => Timespec::try_from(longest).ok(),
            Wait::UntilSomethingHappens => None,
        };
        let descriptor = reading.connection_fd();
        let seats = &self.state.seats;
        let mut watched = vec![PollFd::new(&descriptor, PollFlags::IN)];

        watched.extend(
            seats
                .iter()
                .flat_map(|seated| {
                    seated
                        .clipboard
                        .reads_from()
                        .chain(seated.dragging.reads_from())
                })
                .map(|end| PollFd::from_borrowed_fd(end, PollFlags::IN)),
        );
        watched.extend(
            seats
                .iter()
                .flat_map(|seated| seated.clipboard.writes_into())
                .map(|end| PollFd::from_borrowed_fd(end, PollFlags::OUT)),
        );

        let readable = match poll(&mut watched, until.as_ref()) {
            Ok(_) => !watched[0].revents().is_empty(),
            Err(Errno::INTR) => false,
            Err(source) => return Err(Error::Wait { source }),
        };

        if !readable {
            return Ok(());
        }

        match reading.read() {
            Err(WaylandError::Io(busy)) if busy.kind() == std::io::ErrorKind::WouldBlock => Ok(()),
            Err(source) => Err(Error::Connection {
                op: Op::Reading,
                source,
            }),
            Ok(_) => Ok(()),
        }
    }
}

impl laurus_platform::Window for Window {
    type Error = Error;

    fn pump(&mut self, wait: Wait, events: &mut Vec<Event>) -> Result<()> {
        self.flush()?;
        self.dispatch()?;

        self.state.repeat();

        let wait = if self.state.events.is_empty() {
            self.state
                .seats
                .wait_no_later_than()
                .map_or(wait, |at| no_later_than(wait, at))
        } else {
            Wait::Not
        };

        self.read(wait)?;
        self.dispatch()?;
        self.state.repeat();
        self.state.seats.go_on(&mut self.state.events);
        self.flush()?;

        events.append(&mut self.state.events);
        Ok(())
    }

    fn presented_through(&self) -> &dyn Any {
        &self.state.surface
    }

    fn size(&self) -> Size {
        self.state.size()
    }

    fn scale(&self) -> Scale {
        self.state.scale
    }

    fn fill_the_screen(&mut self, fills: bool) {
        self.state.fills(fills);
    }

    fn fills_the_screen(&self) -> bool {
        self.state.fills_the_screen
    }

    fn screens(&self) -> &[ScreenNamed] {
        self.state.screens.told()
    }

    fn choose_the_screen(&mut self, chosen: Option<&ScreenNamed>) {
        self.state.chooses_the_screen(chosen);
    }

    fn framing(&self) -> Framing {
        Framing {
            fills_the_screen: self.state.fills_the_screen,
            ..self.state.framing
        }
    }

    fn steer(&mut self, steer: Steer) {
        self.state.steer(steer);
    }

    fn keep_the_screen_lit(&mut self, lit: bool) {
        self.awake
            .keep(lit, &self.state.surface, &self.queue.handle());
    }

    fn preferred(&self) -> ImageDescription {
        self.state.colour.preferred
    }

    fn typed_by(&self, key: Key) -> Option<char> {
        self.state.seats.typed_by(key)
    }

    fn caps(&self) -> Caps {
        self.state.seats.caps()
    }

    fn copy(&mut self, board: Board, text: &str) {
        self.state.seats.copy(board, text, &self.queue.handle());
    }

    fn ask_to_paste(&mut self, board: Board) {
        self.state.seats.ask_to_paste(board);
    }

    fn take_what_was_pasted(&mut self, board: Board) -> Option<String> {
        self.state.seats.take_what_was_pasted(board)
    }

    fn take_the_picture_pasted(&mut self) -> Option<Vec<u8>> {
        self.state.seats.take_the_picture_pasted()
    }

    fn takes_text(&mut self, writing: Option<Writing>) {
        self.state
            .seats
            .take_text(writing.as_ref(), self.state.scale);
    }

    fn point_with(&mut self, cursor: Cursor) {
        self.state.point_with(cursor);
    }

    fn draw_the_pointer(&mut self, picture: Option<Arc<PointerPicture>>) {
        self.state.draw_the_pointer(picture);
    }

    fn hold_the_pointer(&mut self, held: bool) {
        if held {
            self.state.holds_every_pointer();
        } else {
            self.state.lets_every_pointer_go();
        }
    }

    fn ask_when_the_next_picture_is_seen(&mut self) -> Picture {
        let picture = self.next;

        self.next = Picture(picture.0 + 1);

        if let Some(presentation) = &self.presentation {
            presentation.feedback(&self.state.surface, &self.queue.handle(), picture);
        }

        picture
    }

    fn declare(&mut self, pixels: &ImageDescription) -> Result<()> {
        let Some(wire) = self.state.colour.wire_for(pixels)? else {
            return Ok(());
        };

        self.state.colour.make(&wire, &self.queue.handle());

        while self.state.colour.made.is_none() {
            waited_on(&mut self.queue, &mut self.state)?;
        }

        self.state.colour.declare_what_was_made(pixels)
    }
}

fn what_seats_are_heard_through(globals: &GlobalList, handle: &QueueHandle<State>) -> Through {
    let through = Through {
        shapes: offered(globals, handle, ONLY_VERSION),
        holding: offered(globals, handle, ONLY_VERSION)
            .zip(offered(globals, handle, ONLY_VERSION))
            .map(|(constraints, pushes)| Protocols {
                constraints,
                pushes,
            }),
        data: offered(globals, handle, DATA_DEVICE_MANAGER),
        primary: offered(globals, handle, ONLY_VERSION),
        writing: offered(globals, handle, TEXT_INPUT_MANAGER),
        tablets: offered(globals, handle, TABLET_MANAGER),
    };
    let lost = [
        (
            through.shapes.is_none(),
            WpCursorShapeManagerV1::interface().name,
            "the pointer keeps the shape it came with",
        ),
        (
            through.data.is_none(),
            WlDataDeviceManager::interface().name,
            "nothing is copied to other programs or pasted from them, and no file can be dropped",
        ),
        (
            through.primary.is_none(),
            ZwpPrimarySelectionDeviceManagerV1::interface().name,
            "what is selected is kept by the window and pasted by a middle press into it alone",
        ),
        (
            through.writing.is_none(),
            ZwpTextInputManagerV3::interface().name,
            "input methods write nothing into the window",
        ),
        (
            through.tablets.is_none(),
            ZwpTabletManagerV2::interface().name,
            "a pen is a mouse, without how hard it is pressed",
        ),
        (
            through.holding.is_none(),
            ZwpPointerConstraintsV1::interface().name,
            "the pointer stops at the edge of the screen while it looks around",
        ),
    ];

    for (_, protocol, what) in lost.into_iter().filter(|(is_missing, ..)| *is_missing) {
        missing(protocol, what);
    }

    through
}

fn framed(
    request: &Request,
    compositor: &WlCompositor,
    viewporter: Option<&WpViewporter>,
    globals: &GlobalList,
    handle: &QueueHandle<State>,
) -> Option<Frame> {
    if request.decorations == Decorations::ByTheWindow {
        return None;
    }

    let (parts, memory) =
        offered(globals, handle, ONLY_VERSION).zip(offered(globals, handle, SHARED_MEMORY))?;

    Some(Frame::of(
        Means {
            compositor: compositor.clone(),
            parts,
            memory,
            viewporter: viewporter.cloned(),
        },
        request.letters,
        request.title.clone(),
        request.least,
    ))
}

fn decorated(
    (asked, has_a_frame): (Decorations, bool),
    manager: Option<&ZxdgDecorationManagerV1>,
    toplevel: &XdgToplevel,
    handle: &QueueHandle<State>,
) -> Decorations {
    let drawn_here = if has_a_frame {
        Decorations::ByTheBackend
    } else {
        Decorations::ByTheWindow
    };

    if asked != Decorations::ByTheWindow && !has_a_frame && manager.is_none() {
        missing(
            WlSubcompositor::interface().name,
            "the window has no title bar",
        );
    }

    let Some(manager) = manager else {
        return drawn_here;
    };

    manager
        .get_toplevel_decoration(toplevel, handle, ())
        .set_mode(match asked {
            Decorations::ByTheCompositor => Mode::ServerSide,
            Decorations::ByTheBackend | Decorations::ByTheWindow => Mode::ClientSide,
        });

    if asked == Decorations::ByTheCompositor {
        asked
    } else {
        drawn_here
    }
}

fn without_nulls(text: &str) -> String {
    text.replace('\0', "")
}

fn no_later_than(wait: Wait, at: Instant) -> Wait {
    let until_then = at.saturating_duration_since(Instant::now());

    match wait {
        Wait::Not => Wait::Not,
        Wait::UpTo(longest) => Wait::UpTo(longest.min(until_then)),
        Wait::UntilSomethingHappens => Wait::UpTo(until_then),
    }
}

fn waited_on(queue: &mut EventQueue<State>, state: &mut State) -> Result<()> {
    queue
        .blocking_dispatch(state)
        .map(drop)
        .map_err(|source| Error::Dispatch {
            source: Box::new(source),
        })
}

fn required<I>(
    globals: &GlobalList,
    handle: &QueueHandle<State>,
    versions: RangeInclusive<u32>,
) -> Result<I>
where
    I: Proxy + 'static,
    State: Dispatch<I, ()>,
{
    globals
        .bind(handle, versions, ())
        .map_err(|source| Error::ProtocolRequired {
            protocol: I::interface().name,
            source,
        })
}

fn offered<I>(
    globals: &GlobalList,
    handle: &QueueHandle<State>,
    versions: RangeInclusive<u32>,
) -> Option<I>
where
    I: Proxy + 'static,
    State: Dispatch<I, ()>,
{
    globals.bind(handle, versions, ()).ok()
}

fn introduced(
    request: &Request,
    surface: &WlSurface,
    toplevel: &XdgToplevel,
    globals: &GlobalList,
    handle: &QueueHandle<State>,
) {
    if request.is_a_game {
        match offered::<WpContentTypeManagerV1>(globals, handle, ONLY_VERSION) {
            Some(contents) => contents
                .get_surface_content_type(surface, handle, ())
                .set_content_type(Type::Game),

            None => missing(
                WpContentTypeManagerV1::interface().name,
                "the display is not told that a game is shown",
            ),
        }
    }

    if !request.icon.is_empty() {
        let offered = offered::<XdgToplevelIconManagerV1>(globals, handle, ONLY_VERSION)
            .zip(offered(globals, handle, SHARED_MEMORY));

        match offered {
            Some((icons, memory)) => {
                icon::shown(&request.icon, toplevel, &icons, &memory, handle);
            }

            None => missing(
                XdgToplevelIconManagerV1::interface().name,
                "the window has no icon of its own",
            ),
        }
    }
}

fn missing(protocol: &'static str, lost: &'static str) {
    tracing::warn!(protocol, lost, "the compositor does not offer a protocol");
}
