use std::{
    fs::File,
    io::{self, Write},
    os::fd::AsFd,
};

use laurus_platform::Icon;
use rustix::fs::{MemfdFlags, memfd_create};
use wayland_client::{
    QueueHandle, delegate_noop,
    protocol::{
        wl_shm::{Format, WlShm},
        wl_shm_pool::WlShmPool,
    },
};
use wayland_protocols::xdg::{
    shell::client::xdg_toplevel::XdgToplevel,
    toplevel_icon::v1::client::{
        xdg_toplevel_icon_manager_v1::XdgToplevelIconManagerV1,
        xdg_toplevel_icon_v1::XdgToplevelIconV1,
    },
};

use crate::state::State;

const BYTES_OF_A_PIXEL: i32 = 4;
const UNSCALED: i32 = 1;
const SHARED_AS: &str = "laurus-icon";

#[derive(Debug, thiserror::Error)]
enum NotShared {
    #[error("its pictures take {bytes} bytes together, which is more than a pool holds")]
    TooLarge { bytes: usize },
    #[error("the memory to share it through could not be written")]
    Writing {
        #[source]
        source: io::Error,
    },
}

struct Shared {
    file: File,
    bytes: i32,
}

fn as_shared(icons: &[Icon]) -> Vec<u8> {
    icons
        .iter()
        .flat_map(Icon::covered)
        .flat_map(|[red, green, blue, alpha]| [*blue, *green, *red, *alpha])
        .collect()
}

fn shared(icons: &[Icon]) -> Result<Shared, NotShared> {
    let pixels = as_shared(icons);
    let bytes = i32::try_from(pixels.len()).map_err(|_| NotShared::TooLarge {
        bytes: pixels.len(),
    })?;

    let mut file = memfd_create(SHARED_AS, MemfdFlags::CLOEXEC)
        .map(File::from)
        .map_err(|source| NotShared::Writing {
            source: source.into(),
        })?;

    file.write_all(&pixels)
        .map_err(|source| NotShared::Writing { source })?;

    Ok(Shared { file, bytes })
}

pub fn shown(
    icons: &[Icon],
    toplevel: &XdgToplevel,
    manager: &XdgToplevelIconManagerV1,
    memory: &WlShm,
    queue: &QueueHandle<State>,
) {
    let Shared { file, bytes } = match shared(icons) {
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

delegate_noop!(State: ignore WlShm);
delegate_noop!(State: WlShmPool);
delegate_noop!(State: ignore XdgToplevelIconManagerV1);
delegate_noop!(State: XdgToplevelIconV1);

#[cfg(test)]
mod tests {
    use std::os::unix::fs::FileExt;

    use laurus_platform::Icon;

    use super::shared;

    #[test]
    fn the_pictures_of_an_icon_lie_one_after_another_with_blue_first() {
        let icons = [
            Icon::of(1, vec![[1, 2, 3, 4]]).expect("an icon"),
            Icon::of(2, vec![[5, 6, 7, 8]; 4]).expect("an icon"),
        ];
        let mut bytes = [0; 20];

        let shared = shared(&icons).expect("memory to share");

        shared.file.read_exact_at(&mut bytes, 0).expect("the bytes");

        assert_eq!(shared.bytes, 20);
        assert_eq!(bytes[..8], [3, 2, 1, 4, 7, 6, 5, 8]);
        assert!(
            bytes[4..]
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| *pixel == [7, 6, 5, 8])
        );
    }
}
