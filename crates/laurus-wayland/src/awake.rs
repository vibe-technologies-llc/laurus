use wayland_client::{QueueHandle, delegate_noop, protocol::wl_surface::WlSurface};
use wayland_protocols::wp::idle_inhibit::zv1::client::{
    zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1, zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1,
};

use crate::state::State;

pub struct Awake {
    manager: Option<ZwpIdleInhibitManagerV1>,
    inhibitor: Option<ZwpIdleInhibitorV1>,
}

impl Awake {
    pub const fn through(manager: Option<ZwpIdleInhibitManagerV1>) -> Self {
        Self {
            manager,
            inhibitor: None,
        }
    }

    pub const fn can_be_kept(&self) -> bool {
        self.manager.is_some()
    }

    pub fn keep(&mut self, lit: bool, surface: &WlSurface, queue: &QueueHandle<State>) {
        if lit == self.inhibitor.is_some() {
            return;
        }

        if let Some(inhibitor) = self.inhibitor.take() {
            inhibitor.destroy();
        } else if let Some(manager) = &self.manager {
            self.inhibitor = Some(manager.create_inhibitor(surface, queue, ()));
        }
    }
}

delegate_noop!(State: ZwpIdleInhibitManagerV1);
delegate_noop!(State: ZwpIdleInhibitorV1);
