use std::{os::fd::AsFd, sync::Arc};

use laurus_platform::PointerPicture;
use wayland_client::{
    Connection, Dispatch, QueueHandle,
    protocol::{
        wl_compositor::WlCompositor,
        wl_pointer::WlPointer,
        wl_shm::{Format, WlShm},
        wl_surface::{self, WlSurface},
    },
};
use wayland_protocols::wp::{
    tablet::zv2::client::zwp_tablet_tool_v2::ZwpTabletToolV2,
    viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
};

use crate::{
    frame::Lent,
    memory::{BYTES_OF_A_PIXEL, NotShared, Shared, shared},
    state::State,
};

pub struct Drawing {
    pub compositor: WlCompositor,
    pub memory: WlShm,
    pub viewporter: WpViewporter,
}

pub struct OfAPointer;

pub enum Pointed<'a> {
    Mouse(&'a WlPointer),
    Pen(&'a ZwpTabletToolV2),
}

pub struct DrawnPointer {
    surface: WlSurface,
    viewport: WpViewport,
}

pub struct Pointers {
    drawing: Option<Drawing>,
    picture: Option<Arc<PointerPicture>>,
}

impl Pointed<'_> {
    fn shows(&self, serial: u32, surface: &WlSurface, [across, down]: [i32; 2]) {
        match self {
            Self::Mouse(pointer) => pointer.set_cursor(serial, Some(surface), across, down),
            Self::Pen(tool) => tool.set_cursor(serial, Some(surface), across, down),
        }
    }
}

impl DrawnPointer {
    fn through(drawing: &Drawing, queue: &QueueHandle<State>) -> Self {
        let surface = drawing.compositor.create_surface(queue, OfAPointer);

        Self {
            viewport: drawing.viewporter.get_viewport(&surface, queue, ()),
            surface,
        }
    }

    pub fn goes_back(self) {
        self.viewport.destroy();
        self.surface.destroy();
    }

    fn shows(
        &self,
        picture: &PointerPicture,
        (pointed, serial): (Pointed<'_>, u32),
        (drawing, queue): (&Drawing, &QueueHandle<State>),
    ) -> Result<(), NotShared> {
        let Shared { file, bytes } = shared(picture.covered().iter())?;
        let size = picture.size();

        let [wide, high] = [size.width, size.height].map(u32::cast_signed);
        let [points_across, points_down] = picture.points().map(u32::cast_signed);
        let hot = picture.hot().map(u32::cast_signed);

        let pool = drawing.memory.create_pool(file.as_fd(), bytes, queue, ());
        let buffer = pool.create_buffer(
            0,
            wide,
            high,
            wide * BYTES_OF_A_PIXEL,
            Format::Argb8888,
            queue,
            Lent,
        );

        pool.destroy();
        pointed.shows(serial, &self.surface, hot);
        self.viewport.set_destination(points_across, points_down);
        self.surface.attach(Some(&buffer), 0, 0);
        self.surface.damage_buffer(0, 0, wide, high);
        self.surface.commit();

        Ok(())
    }
}

impl Pointers {
    pub const fn through(drawing: Option<Drawing>) -> Self {
        Self {
            drawing,
            picture: None,
        }
    }

    pub fn are_drawn_as(&mut self, picture: Option<Arc<PointerPicture>>) -> bool {
        let is_the_same = match (&self.picture, &picture) {
            (Some(before), Some(now)) => Arc::ptr_eq(before, now),
            (before, now) => before.is_none() && now.is_none(),
        };

        self.picture = picture;

        !is_the_same
    }

    pub fn draws(
        &self,
        drawn: &mut Option<DrawnPointer>,
        pointed: (Pointed<'_>, u32),
        queue: &QueueHandle<State>,
    ) -> bool {
        let Some((drawing, picture)) = self.drawing.as_ref().zip(self.picture.as_ref()) else {
            return false;
        };

        let drawn = drawn.get_or_insert_with(|| DrawnPointer::through(drawing, queue));

        drawn
            .shows(picture, pointed, (drawing, queue))
            .inspect_err(|error| {
                tracing::warn!(
                    error = error as &dyn std::error::Error,
                    "the pointer is not drawn by the picture that was asked for"
                );
            })
            .is_ok()
    }
}

impl Dispatch<WlSurface, OfAPointer> for State {
    fn event(
        _: &mut Self,
        _: &WlSurface,
        _: wl_surface::Event,
        _: &OfAPointer,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
