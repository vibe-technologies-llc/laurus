use std::{
    os::unix::net::UnixStream,
    time::{Duration, Instant},
};

use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop,
    globals::{GlobalList, GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer::WlBuffer,
        wl_compositor::WlCompositor,
        wl_keyboard::{self, WlKeyboard},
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

const ANSWERS_WITHIN: Duration = Duration::from_secs(10);
const LOOKED_AGAIN_AFTER: Duration = Duration::from_millis(5);
const SIDE: i32 = 200;

#[derive(Default)]
struct Seen {
    is_configured: bool,
    focused_by: Option<u32>,
    token: Option<String>,
    is_idle: bool,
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
        self.globals
            .bind(&self.queue.handle(), 1..=1, ())
            .expect("a protocol the compositor offers")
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
