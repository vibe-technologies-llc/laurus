use std::sync::Arc;

use laurus_platform::{Cursor, Event, PointerPicture};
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

use crate::{
    pointers::{Pointed, Pointers},
    seats::{SeatName, Seated, Seats},
    state::State,
};

pub struct Protocols {
    pub constraints: ZwpPointerConstraintsV1,
    pub pushes: ZwpRelativePointerManagerV1,
}

pub struct Lock {
    locked: ZwpLockedPointerV1,
    pushed: ZwpRelativePointerV1,
    is_active: bool,
}

impl Protocols {
    fn lock(
        &self,
        surface: &WlSurface,
        (name, pointer): (SeatName, &WlPointer),
        queue: &QueueHandle<State>,
    ) -> Lock {
        Lock {
            locked: self.constraints.lock_pointer(
                surface,
                pointer,
                None,
                Lifetime::Oneshot,
                queue,
                name,
            ),
            pushed: self.pushes.get_relative_pointer(pointer, queue, name),
            is_active: false,
        }
    }
}

impl Lock {
    fn goes_back(self) {
        self.locked.destroy();
        self.pushed.destroy();
    }
}

impl Seated {
    pub fn is_held(&self) -> bool {
        self.lock.as_ref().is_some_and(|lock| lock.is_active)
    }

    fn hides_the_cursor(&self) {
        if let (Some(pointer), Some(serial)) = (&self.pointer, self.entered) {
            pointer.set_cursor(serial, None, 0, 0);
        }

        self.pens.hide();
    }

    fn shows(&mut self, cursor: Cursor, pointers: &Pointers, queue: &QueueHandle<State>) {
        let of_the_frame = self.hand.cursor();
        let shape = shape_of(of_the_frame.unwrap_or(cursor));

        self.pens
            .show(shape, of_the_frame.is_some(), pointers, queue);

        let Some(serial) = self.entered else {
            return;
        };
        let is_drawn = of_the_frame.is_none()
            && self.pointer.as_ref().is_some_and(|pointer| {
                pointers.draws(
                    &mut self.drawn_pointer,
                    (Pointed::Mouse(pointer), serial),
                    queue,
                )
            });

        if let Some(cursor) = self.cursor.as_ref().filter(|_| !is_drawn) {
            cursor.set_shape(serial, shape);
        }
    }
}

impl State {
    pub fn holds_every_pointer(&mut self) {
        let Seats {
            through, seated, ..
        } = &mut self.seats;
        let Some(protocols) = &through.holding else {
            return;
        };

        for seated in seated {
            if let Some(pointer) = seated.pointer.as_ref().filter(|_| seated.lock.is_none()) {
                seated.lock =
                    Some(protocols.lock(&self.surface, (seated.name, pointer), &self.queue));
            }
        }
    }

    pub fn show_the_cursor(&mut self, name: SeatName) {
        let shape = self.points_with;

        if let Some(seated) = self.seats.known(name) {
            if seated.is_held() {
                seated.hides_the_cursor();
            } else {
                seated.shows(shape, &self.pointers, &self.queue);
            }
        }
    }

    pub fn point_with(&mut self, cursor: Cursor) {
        if self.points_with == cursor {
            return;
        }

        self.points_with = cursor;
        self.show_every_cursor();
    }

    pub fn draw_the_pointer(&mut self, picture: Option<Arc<PointerPicture>>) {
        if self.pointers.are_drawn_as(picture) {
            self.show_every_cursor();
        }
    }

    fn show_every_cursor(&mut self) {
        for seated in &mut self.seats.seated {
            if !seated.is_held() {
                seated.shows(self.points_with, &self.pointers, &self.queue);
            }
        }
    }

    fn is_a_pointer_held(&self) -> bool {
        self.seats.iter().any(Seated::is_held)
    }

    fn the_pointer_is_held(&mut self, name: SeatName) {
        let was_held = self.is_a_pointer_held();
        let Some(seated) = self.seats.known(name) else {
            return;
        };
        let Some(lock) = &mut seated.lock else {
            return;
        };

        lock.is_active = true;
        seated.hides_the_cursor();

        if !was_held {
            self.events.push(Event::PointerHeld(true));
        }
    }

    pub fn lets_the_pointer_go(&mut self, name: SeatName) {
        let Some(lock) = self.seats.known(name).and_then(|seated| seated.lock.take()) else {
            return;
        };
        let was_active = lock.is_active;

        lock.goes_back();

        if !was_active {
            return;
        }

        self.show_the_cursor(name);

        if !self.is_a_pointer_held() {
            self.events.push(Event::PointerHeld(false));
        }
    }

    pub fn lets_every_pointer_go(&mut self) {
        let names: Vec<SeatName> = self
            .seats
            .iter()
            .filter(|seated| seated.lock.is_some())
            .map(|seated| seated.name)
            .collect();

        for name in names {
            self.lets_the_pointer_go(name);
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

impl Dispatch<ZwpLockedPointerV1, SeatName> for State {
    fn event(
        state: &mut Self,
        _: &ZwpLockedPointerV1,
        event: zwp_locked_pointer_v1::Event,
        name: &SeatName,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_locked_pointer_v1::Event::Locked => state.the_pointer_is_held(*name),
            zwp_locked_pointer_v1::Event::Unlocked => state.lets_the_pointer_go(*name),
            _ => {}
        }
    }
}

impl Dispatch<ZwpRelativePointerV1, SeatName> for State {
    fn event(
        state: &mut Self,
        _: &ZwpRelativePointerV1,
        event: zwp_relative_pointer_v1::Event,
        name: &SeatName,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwp_relative_pointer_v1::Event::RelativeMotion { dx, dy, .. } = event
            && state
                .seats
                .known(*name)
                .is_some_and(|seated| seated.is_held())
        {
            state.events.push(Event::PointerPushed {
                by: state.scale.position_in_pixels(dx, dy),
            });
        }
    }
}

delegate_noop!(State: ZwpPointerConstraintsV1);
delegate_noop!(State: ZwpRelativePointerManagerV1);
