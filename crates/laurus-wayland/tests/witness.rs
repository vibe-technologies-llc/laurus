use std::{
    fs::File,
    io::Write as _,
    ops::RangeInclusive,
    os::{fd::OwnedFd, unix::net::UnixStream},
    thread,
    time::{Duration, Instant},
};

use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop, event_created_child,
    globals::{GlobalList, GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer::WlBuffer,
        wl_compositor::WlCompositor,
        wl_data_device::{self, WlDataDevice},
        wl_data_device_manager::{DndAction, WlDataDeviceManager},
        wl_data_offer::{self, WlDataOffer},
        wl_data_source::{self, WlDataSource},
        wl_keyboard::{self, WlKeyboard},
        wl_pointer::{self, WlPointer},
        wl_registry::{self, WlRegistry},
        wl_seat::{self, WlSeat},
        wl_surface::WlSurface,
    },
};
use wayland_protocols::{
    ext::idle_notify::v1::client::{
        ext_idle_notification_v1::{self, ExtIdleNotificationV1},
        ext_idle_notifier_v1::ExtIdleNotifierV1,
    },
    wp::{
        single_pixel_buffer::v1::client::wp_single_pixel_buffer_manager_v1::WpSinglePixelBufferManagerV1,
        viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
    },
    xdg::{
        activation::v1::client::{
            xdg_activation_token_v1::{self, XdgActivationTokenV1},
            xdg_activation_v1::XdgActivationV1,
        },
        shell::client::{
            xdg_surface::{self, XdgSurface},
            xdg_toplevel::XdgToplevel,
            xdg_wm_base::{self, XdgWmBase},
        },
    },
};
use wayland_protocols_plasma::fake_input::client::org_kde_kwin_fake_input::OrgKdeKwinFakeInput;

const ANSWERS_WITHIN: Duration = Duration::from_secs(10);
const LOOKED_AGAIN_AFTER: Duration = Duration::from_millis(5);
const SIDE: i32 = 200;
const ONLY_VERSION: RangeInclusive<u32> = 1..=1;
const THAT_FINISHES_A_DRAG: RangeInclusive<u32> = 3..=3;
const THAT_PUTS_THE_POINTER_SOMEWHERE: RangeInclusive<u32> = 3..=4;
const LEFT_BUTTON: u32 = 0x110;

#[derive(Default)]
struct Seen {
    is_configured: bool,
    focused_by: Option<u32>,
    token: Option<String>,
    is_idle: bool,
    pressed_by: Option<u32>,
    carries: Vec<u8>,
    tells_once_let_go: bool,
    asked_by: Vec<OwnedFd>,
    ends: Option<CarryEnds>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarryEnds {
    Copied,
    Refused,
}

pub struct Witness {
    globals: GlobalList,
    queue: EventQueue<Seen>,
    seat: WlSeat,
    seen: Seen,
}

pub struct Launcher {
    witness: Witness,
    surface: WlSurface,
}

pub struct Hand {
    witness: Witness,
    pointer: OrgKdeKwinFakeInput,
}

pub struct Carrier {
    launcher: Launcher,
    hand: OrgKdeKwinFakeInput,
    manager: WlDataDeviceManager,
    device: WlDataDevice,
}

impl Witness {
    pub fn of(compositor: UnixStream) -> Self {
        let connection = Connection::from_socket(compositor).expect("a connection");
        let (globals, queue) = registry_queue_init(&connection).expect("the globals");

        let seat: WlSeat = globals.bind(&queue.handle(), 1..=1, ()).expect("a seat");

        seat.get_keyboard(&queue.handle(), ());

        Self {
            globals,
            queue,
            seat,
            seen: Seen::default(),
        }
    }

    fn bound<I: Proxy + 'static>(&self) -> I
    where
        Seen: Dispatch<I, ()>,
    {
        self.bound_at(ONLY_VERSION)
    }

    fn bound_at<I: Proxy + 'static>(&self, versions: RangeInclusive<u32>) -> I
    where
        Seen: Dispatch<I, ()>,
    {
        self.globals
            .bind(&self.queue.handle(), versions, ())
            .expect("a protocol the compositor offers")
    }

    fn takes_the_pointer(&self) -> OrgKdeKwinFakeInput {
        let pointer: OrgKdeKwinFakeInput = self.bound_at(THAT_PUTS_THE_POINTER_SOMEWHERE);

        pointer.authenticate(
            "laurus".to_owned(),
            "a test of its own compositor".to_owned(),
        );

        pointer
    }

    fn waits_for(&mut self, within: Duration, seen: impl Fn(&Seen) -> bool) -> bool {
        let began = Instant::now();

        while !seen(&self.seen) {
            if began.elapsed() > within {
                return false;
            }

            self.queue
                .roundtrip(&mut self.seen)
                .expect("a living connection");
            std::thread::sleep(LOOKED_AGAIN_AFTER);
        }

        true
    }

    pub fn sees_the_session_idle(&mut self, after: Duration, within: Duration) -> bool {
        let notifier: ExtIdleNotifierV1 = self.bound();
        let after = u32::try_from(after.as_millis()).expect("a short while");

        self.seen.is_idle = false;

        let notification =
            notifier.get_idle_notification(after, &self.seat, &self.queue.handle(), ());
        let is_idle = self.waits_for(within, |seen| seen.is_idle);

        notification.destroy();

        is_idle
    }
}

impl Launcher {
    pub fn of(compositor: UnixStream) -> Self {
        let mut witness = Witness::of(compositor);

        let queue = witness.queue.handle();

        let surface = witness.bound::<WlCompositor>().create_surface(&queue, ());
        let shell_surface = witness
            .bound::<XdgWmBase>()
            .get_xdg_surface(&surface, &queue, ());

        shell_surface.get_toplevel(&queue, ());
        surface.commit();

        assert!(witness.waits_for(ANSWERS_WITHIN, |seen| seen.is_configured));

        let pixel = witness
            .bound::<WpSinglePixelBufferManagerV1>()
            .create_u32_rgba_buffer(0, 0, 0, u32::MAX, &queue, ());

        witness
            .bound::<WpViewporter>()
            .get_viewport(&surface, &queue, ())
            .set_destination(SIDE, SIDE);
        surface.attach(Some(&pixel), 0, 0);
        surface.commit();

        Self { witness, surface }
    }

    pub fn has_the_focus(&mut self, within: Duration) -> bool {
        self.witness
            .waits_for(within, |seen| seen.focused_by.is_some())
    }

    pub fn hands_over_a_token(&mut self) -> String {
        let focused_by = self.witness.seen.focused_by.expect("the focus");
        let asked: XdgActivationTokenV1 = self
            .witness
            .bound::<XdgActivationV1>()
            .get_activation_token(&self.witness.queue.handle(), ());

        asked.set_serial(focused_by, &self.witness.seat);
        asked.set_surface(&self.surface);
        asked.commit();

        assert!(
            self.witness
                .waits_for(ANSWERS_WITHIN, |seen| seen.token.is_some())
        );

        self.witness.seen.token.take().expect("a token")
    }
}

impl Hand {
    pub fn of(compositor: UnixStream) -> Self {
        let witness = Witness::of(compositor);

        Self {
            pointer: witness.takes_the_pointer(),
            witness,
        }
    }

    pub fn points_at(&mut self, [x, y]: [f64; 2]) {
        self.pointer.pointer_motion_absolute(x, y);
        self.goes_on();
    }

    pub fn presses(&mut self) {
        self.pointer.button(LEFT_BUTTON, 1);
        self.goes_on();
    }

    pub fn lets_go(&mut self) {
        self.pointer.button(LEFT_BUTTON, 0);
        self.goes_on();
    }

    fn goes_on(&mut self) {
        self.witness
            .queue
            .roundtrip(&mut self.witness.seen)
            .expect("a living connection");
    }
}

impl Carrier {
    pub fn of(compositor: UnixStream) -> Self {
        let mut launcher = Launcher::of(compositor);

        assert!(launcher.has_the_focus(ANSWERS_WITHIN));

        let witness = &launcher.witness;
        let queue = witness.queue.handle();

        let hand = witness.takes_the_pointer();
        let manager: WlDataDeviceManager = witness.bound_at(THAT_FINISHES_A_DRAG);
        let device = manager.get_data_device(&witness.seat, &queue, ());

        witness.seat.get_pointer(&queue, ());
        Self {
            launcher,
            hand,
            manager,
            device,
        }
    }

    pub fn copies(&mut self, kinds: &[&str], carries: &[u8]) {
        let witness = &mut self.launcher.witness;
        let focused_by = witness.seen.focused_by.expect("the focus");
        let source = self.manager.create_data_source(&witness.queue.handle(), ());

        for kind in kinds {
            source.offer((*kind).to_owned());
        }

        witness.seen.carries = carries.to_vec();
        self.device.set_selection(Some(&source), focused_by);
        self.goes_on();
    }

    pub fn picks_up(&mut self, at: [f64; 2], kinds: &[&str], carries: &[u8]) {
        let Self {
            launcher,
            hand,
            manager,
            device,
        } = self;
        let witness = &mut launcher.witness;

        witness.seen.pressed_by = None;
        witness.seen.ends = None;
        witness.seen.carries = carries.to_vec();
        hand.pointer_motion_absolute(at[0], at[1]);
        hand.button(LEFT_BUTTON, 1);

        assert!(witness.waits_for(ANSWERS_WITHIN, |seen| seen.pressed_by.is_some()));

        let source = manager.create_data_source(&witness.queue.handle(), ());
        let pressed_by = witness.seen.pressed_by.expect("a press");

        for kind in kinds {
            source.offer((*kind).to_owned());
        }

        source.set_actions(DndAction::Copy | DndAction::Move);
        device.start_drag(Some(&source), &launcher.surface, None, pressed_by);
        self.goes_on();
    }

    pub fn carries_to(&mut self, at: [f64; 2]) {
        self.hand.pointer_motion_absolute(at[0], at[1]);
        self.goes_on();
    }

    pub const fn tells_once_let_go(&mut self) {
        self.launcher.witness.seen.tells_once_let_go = true;
    }

    pub fn lets_go(&mut self) {
        self.hand.button(LEFT_BUTTON, 0);
        self.goes_on();

        let seen = &mut self.launcher.witness.seen;

        seen.tells_once_let_go = false;

        for asked_by in std::mem::take(&mut seen.asked_by) {
            seen.tells(asked_by);
        }
    }

    pub fn goes_on(&mut self) {
        let witness = &mut self.launcher.witness;

        witness
            .queue
            .roundtrip(&mut witness.seen)
            .expect("a living connection");
    }

    pub const fn ends(&self) -> Option<CarryEnds> {
        self.launcher.witness.seen.ends
    }
}

impl Seen {
    fn tells(&self, asked_by: OwnedFd) {
        let carries = self.carries.clone();

        thread::spawn(move || File::from(asked_by).write_all(&carries).ok());
    }
}

impl Dispatch<WlPointer, ()> for Seen {
    fn event(
        seen: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_pointer::Event::Button { serial, .. } = event {
            seen.pressed_by = Some(serial);
        }
    }
}

impl Dispatch<WlDataSource, ()> for Seen {
    fn event(
        seen: &mut Self,
        _: &WlDataSource,
        event: wl_data_source::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_source::Event::Send { fd, .. } => {
                if seen.tells_once_let_go {
                    seen.asked_by.push(fd);
                } else {
                    seen.tells(fd);
                }
            }

            wl_data_source::Event::DndFinished => seen.ends = Some(CarryEnds::Copied),
            wl_data_source::Event::Cancelled => seen.ends = Some(CarryEnds::Refused),
            _ => {}
        }
    }
}

impl Dispatch<WlDataDevice, ()> for Seen {
    event_created_child!(Seen, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, ()),
    ]);

    fn event(
        _: &mut Self,
        _: &WlDataDevice,
        _: wl_data_device::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlDataOffer, ()> for Seen {
    fn event(
        _: &mut Self,
        _: &WlDataOffer,
        _: wl_data_offer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Seen {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<XdgWmBase, ()> for Seen {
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

impl Dispatch<XdgSurface, ()> for Seen {
    fn event(
        seen: &mut Self,
        shell_surface: &XdgSurface,
        event: xdg_surface::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            shell_surface.ack_configure(serial);
            seen.is_configured = true;
        }
    }
}

impl Dispatch<WlKeyboard, ()> for Seen {
    fn event(
        seen: &mut Self,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Enter { serial, .. } => seen.focused_by = Some(serial),
            wl_keyboard::Event::Leave { .. } => seen.focused_by = None,
            _ => {}
        }
    }
}

impl Dispatch<XdgActivationTokenV1, ()> for Seen {
    fn event(
        seen: &mut Self,
        _: &XdgActivationTokenV1,
        event: xdg_activation_token_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_activation_token_v1::Event::Done { token } = event {
            seen.token = Some(token);
        }
    }
}

impl Dispatch<ExtIdleNotificationV1, ()> for Seen {
    fn event(
        seen: &mut Self,
        _: &ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        seen.is_idle = matches!(event, ext_idle_notification_v1::Event::Idled);
    }
}

impl Dispatch<WlSeat, ()> for Seen {
    fn event(
        _: &mut Self,
        _: &WlSeat,
        _: wl_seat::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Seen: WlCompositor);
delegate_noop!(Seen: WpSinglePixelBufferManagerV1);
delegate_noop!(Seen: WpViewporter);
delegate_noop!(Seen: WpViewport);
delegate_noop!(Seen: ExtIdleNotifierV1);
delegate_noop!(Seen: XdgActivationV1);
delegate_noop!(Seen: ignore XdgToplevel);
delegate_noop!(Seen: ignore WlSurface);
delegate_noop!(Seen: ignore WlBuffer);
delegate_noop!(Seen: WlDataDeviceManager);
delegate_noop!(Seen: OrgKdeKwinFakeInput);
