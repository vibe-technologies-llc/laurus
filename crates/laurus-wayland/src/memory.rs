use std::{
    fs::File,
    io::{self, Write},
};

use rustix::fs::{MemfdFlags, memfd_create};
use wayland_client::{
    delegate_noop,
    protocol::{wl_shm::WlShm, wl_shm_pool::WlShmPool},
};

use crate::state::State;

pub const BYTES_OF_A_PIXEL: i32 = 4;

const SHARED_AS: &str = "laurus-pixels";

#[derive(Debug, thiserror::Error)]
pub enum NotShared {
    #[error("the pixels take {bytes} bytes together, which is more than a pool holds")]
    TooLarge { bytes: usize },
    #[error("the memory to share it through could not be written")]
    Writing {
        #[source]
        source: io::Error,
    },
}

pub struct Shared {
    pub file: File,
    pub bytes: i32,
}

pub fn shared<'a>(pixels: impl Iterator<Item = &'a [u8; 4]>) -> Result<Shared, NotShared> {
    let pixels: Vec<u8> = pixels
        .flat_map(|[red, green, blue, alpha]| [*blue, *green, *red, *alpha])
        .collect();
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

delegate_noop!(State: ignore WlShm);
delegate_noop!(State: WlShmPool);

#[cfg(test)]
mod tests {
    use std::os::unix::fs::FileExt;

    use super::shared;

    #[test]
    fn pixels_are_shared_one_after_another_with_blue_first() {
        let pixels = [[1, 2, 3, 4], [5, 6, 7, 8]];
        let mut bytes = [0; 8];

        let shared = shared(pixels.iter()).expect("memory to share");

        shared.file.read_exact_at(&mut bytes, 0).expect("the bytes");

        assert_eq!(shared.bytes, 8);
        assert_eq!(bytes, [3, 2, 1, 4, 7, 6, 5, 8]);
    }
}
