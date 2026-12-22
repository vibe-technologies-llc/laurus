use laurus_platform::{Cursor, Event};
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    protocol::{wl_pointer::WlPointer, wl_surface::WlSurface},
};
use wayland_protocols::wp::{
    cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape,
    pointer_constraints::zv1::client::{
        zwp_locked_pointer_v1::{self, ZwpLockedPointerV1},
        zwp_pointer_constraints_v1::{Lifetime, ZwpPointerConstraintsV1},
    },
    relative_pointer::zv1::client::{
        zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1,
        zwp_relative_pointer_v1::{self, ZwpRelativePointerV1},
    },
};

use crate::{frame::Frame, state::State};

pub struct Protocols {
    pub constraints: ZwpPointerConstraintsV1,
    pub pushes: ZwpRelativePointerManagerV1,
}

struct Lock {
    locked: ZwpLockedPointerV1,
    pushed: ZwpRelativePointerV1,
    is_active: bool,
}

#[derive(Default)]
pub struct Holding {
    pub protocols: Option<Protocols>,
    pub entered: Option<u32>,
    lock: Option<Lock>,
}

impl Holding {
    pub const fn is_held(&self) -> bool {
        matches!(
            self.lock,
            Some(Lock {
                is_active: true,
                ..
            })
        )
    }

    pub fn hold(&mut self, surface: &WlSurface, pointer: &WlPointer, queue: &QueueHandle<State>) {
        let Some(Protocols {
            constraints,
            pushes,
        }) = &self.protocols
        else {
            return;
        };

        if self.lock.is_none() {
            self.lock = Some(Lock {
                locked: constraints.lock_pointer(
                    surface,
                    pointer,
                    None,
                    Lifetime::Oneshot,
                    queue,
                    (),
                ),
                pushed: pushes.get_relative_pointer(pointer, queue, ()),
                is_active: false,
            });
        }
    }

    pub fn let_go(&mut self) -> bool {
        let Some(lock) = self.lock.take() else {
            return false;
        };

        lock.locked.destroy();
        lock.pushed.destroy();
        lock.is_active
    }

    fn becomes_active(&mut self) -> bool {
        self.lock.as_mut().is_some_and(|lock| {
            lock.is_active = true;

            true
        })
    }
}

impl State {
    pub fn hide_the_cursor(&self) {
        if let (Some(pointer), Some(serial)) = (&self.pointer, self.holding.entered) {
            pointer.set_cursor(serial, None, 0, 0);
        }

        self.pens.hide();
    }

    pub fn show_the_cursor(&self) {
        let over_the_frame = self.frame.as_ref().and_then(Frame::cursor);
        let shape = shape_of(over_the_frame.unwrap_or(self.points_with));

        if let (Some(cursor), Some(serial)) = (&self.cursor, self.holding.entered) {
            cursor.set_shape(serial, shape);
        }

        self.pens.show(shape);
    }

    pub fn point_with(&mut self, cursor: Cursor) {
        if self.points_with == cursor {
            return;
        }

        self.points_with = cursor;

        if !self.holding.is_held() {
            self.show_the_cursor();
        }
    }

    pub fn let_the_pointer_go(&mut self) {
        if self.holding.let_go() {
            self.show_the_cursor();
            self.events.push(Event::PointerHeld(false));
        }
    }
}

const fn shape_of(cursor: Cursor) -> Shape {
    match cursor {
        Cursor::Arrow => Shape::Default,
        Cursor::Hand => Shape::Pointer,
        Cursor::Text => Shape::Text,
        Cursor::Crosshair => Shape::Crosshair,
        Cursor::Wait => Shape::Wait,
        Cursor::Grab => Shape::Grab,
        Cursor::Grabbing => Shape::Grabbing,
        Cursor::Move => Shape::Move,
        Cursor::NotAllowed => Shape::NotAllowed,
        Cursor::ResizeAcross => Shape::EwResize,
        Cursor::ResizeDown => Shape::NsResize,
        Cursor::ResizeDownRight => Shape::NwseResize,
        Cursor::ResizeDownLeft => Shape::NeswResize,
    }
}

impl Dispatch<ZwpLockedPointerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwpLockedPointerV1,
        event: zwp_locked_pointer_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_locked_pointer_v1::Event::Locked => {
                if state.holding.becomes_active() {
                    state.hide_the_cursor();
                    state.events.push(Event::PointerHeld(true));
                }
            }

            zwp_locked_pointer_v1::Event::Unlocked => state.let_the_pointer_go(),
            _ => {}
        }
    }
}

impl Dispatch<ZwpRelativePointerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwpRelativePointerV1,
        event: zwp_relative_pointer_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwp_relative_pointer_v1::Event::RelativeMotion { dx, dy, .. } = event
            && state.holding.is_held()
        {
            state.events.push(Event::PointerPushed {
                by: state.scale.position_in_pixels(dx, dy),
            });
        }
    }
}

delegate_noop!(State: ZwpPointerConstraintsV1);
delegate_noop!(State: ZwpRelativePointerManagerV1);
