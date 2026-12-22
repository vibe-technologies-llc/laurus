use std::os::fd::AsFd;

use laurus_platform::Icon;
use wayland_client::{
    QueueHandle, delegate_noop,
    protocol::wl_shm::{Format, WlShm},
};
use wayland_protocols::xdg::{
    shell::client::xdg_toplevel::XdgToplevel,
    toplevel_icon::v1::client::{
        xdg_toplevel_icon_manager_v1::XdgToplevelIconManagerV1,
        xdg_toplevel_icon_v1::XdgToplevelIconV1,
    },
};

use crate::{
    memory::{BYTES_OF_A_PIXEL, Shared, shared},
    state::State,
};

const UNSCALED: i32 = 1;

pub fn shown(
    icons: &[Icon],
    toplevel: &XdgToplevel,
    manager: &XdgToplevelIconManagerV1,
    memory: &WlShm,
    queue: &QueueHandle<State>,
) {
    let Shared { file, bytes } = match shared(icons.iter().flat_map(Icon::covered)) {
        Ok(shared) => shared,

        Err(error) => {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the window has no icon of its own"
            );

            return;
        }
    };

    let pool = memory.create_pool(file.as_fd(), bytes, queue, ());
    let icon = manager.create_icon(queue, ());

    let mut begins = 0;
    let mut buffers = Vec::new();

    for picture in icons {
        let side = picture.side().cast_signed();
        let across = side * BYTES_OF_A_PIXEL;

        let buffer = pool.create_buffer(begins, side, side, across, Format::Argb8888, queue, ());

        icon.add_buffer(&buffer, UNSCALED);
        buffers.push(buffer);
        begins += across * side;
    }

    manager.set_icon(toplevel, Some(&icon));
    icon.destroy();

    for buffer in buffers {
        buffer.destroy();
    }

    pool.destroy();
}

delegate_noop!(State: ignore XdgToplevelIconManagerV1);
delegate_noop!(State: XdgToplevelIconV1);
