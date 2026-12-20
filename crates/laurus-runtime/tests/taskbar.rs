use std::{
    ops::RangeInclusive,
    os::unix::net::UnixStream,
    thread,
    time::{Duration, Instant},
};

use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::wl_registry::{self, WlRegistry},
};
use wayland_protocols_plasma::plasma_window_management::client::{
    org_kde_plasma_window::OrgKdePlasmaWindow,
    org_kde_plasma_window_management::{self, OrgKdePlasmaWindowManagement, State},
};

const ANSWERS_WITHIN: Duration = Duration::from_secs(10);
const LOOKED_AGAIN_AFTER: Duration = Duration::from_millis(5);
const THAT_NAMES_ITS_WINDOWS: RangeInclusive<u32> = 13..=16;

#[derive(Default)]
struct Listed(Vec<String>);

pub struct Taskbar {
    windows: OrgKdePlasmaWindowManagement,
    queue: EventQueue<Listed>,
    listed: Listed,
}

impl Taskbar {
    pub fn of(compositor: UnixStream) -> Self {
        let connection = Connection::from_socket(compositor).expect("a connection");
        let (globals, queue) = registry_queue_init(&connection).expect("the globals");

        let windows = globals
            .bind(&queue.handle(), THAT_NAMES_ITS_WINDOWS, ())
            .expect("a compositor that lets its windows be managed");

        Self {
            windows,
            queue,
            listed: Listed::default(),
        }
    }

    fn goes_on(&mut self) {
        self.queue
            .roundtrip(&mut self.listed)
            .expect("a living connection");
    }

    fn the_only_window(&mut self) -> OrgKdePlasmaWindow {
        let began = Instant::now();

        while self.listed.0.is_empty() {
            assert!(began.elapsed() < ANSWERS_WITHIN, "no window was listed");

            self.goes_on();
            thread::sleep(LOOKED_AGAIN_AFTER);
        }

        let [only] = &self.listed.0[..] else {
            panic!("{} windows", self.listed.0.len());
        };

        self.windows
            .get_window_by_uuid(only.clone(), &self.queue.handle(), ())
    }

    pub fn fills_the_screen_with_the_window(&mut self) {
        let fullscreen = State::Fullscreen.into();

        self.the_only_window().set_state(fullscreen, fullscreen);
        self.goes_on();
    }

    pub fn closes_the_window(&mut self) {
        self.the_only_window().close();
        self.goes_on();
    }
}

impl Dispatch<OrgKdePlasmaWindowManagement, ()> for Listed {
    fn event(
        listed: &mut Self,
        _: &OrgKdePlasmaWindowManagement,
        event: org_kde_plasma_window_management::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let org_kde_plasma_window_management::Event::WindowWithUuid { uuid, .. } = event {
            listed.0.push(uuid);
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Listed {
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

delegate_noop!(Listed: ignore OrgKdePlasmaWindow);
