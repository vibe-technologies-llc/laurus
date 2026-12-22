use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process,
    sync::Arc,
};

use ash::vk;
use parking_lot::Mutex;

use crate::{
    device::{self, Device},
    error::{Error, Op, Result},
};

const FOLDER: &str = "pipelines";
const ENDING: &str = "compiled";
const TITLE: [u8; 16] = *b"laurus pipes v1\n";
const BYTES_OF_A_DIGEST: usize = 32;
const MOST_BYTES: u64 = 256 << 20;
const LESS_THAN_ANY_PIPELINE_TAKES: usize = 8;
const FILLED_FROM_ANY_THREAD: vk::PipelineCacheCreateFlags = vk::PipelineCacheCreateFlags::empty();

pub struct Compiled {
    raw: vk::PipelineCache,
    path: PathBuf,
    of_this_device: String,
    bytes_kept: Mutex<usize>,
}

struct Named {
    of_this_device: String,
    whole: String,
}

impl Named {
    fn of(device: &vk::PhysicalDeviceProperties, made_of: &[u8; 32]) -> Self {
        let of_this_device = format!("{:04x}-{:04x}-", device.vendor_id, device.device_id);

        let mut digest = blake3::Hasher::new();

        digest.update(&device.driver_version.to_le_bytes());
        digest.update(&device.pipeline_cache_uuid);
        digest.update(made_of);

        Self {
            whole: format!(
                "{of_this_device}{:.16}.{ENDING}",
                digest.finalize().to_hex()
            ),
            of_this_device,
        }
    }
}

pub fn written_around(compiled: &[u8]) -> Vec<u8> {
    [&TITLE, &blake3::hash(compiled).as_bytes()[..], compiled].concat()
}

fn taken_out_of(stored: &[u8]) -> Option<&[u8]> {
    let (title, rest) = stored.split_at_checked(TITLE.len())?;
    let (digest, compiled) = rest.split_at_checked(BYTES_OF_A_DIGEST)?;

    (title == TITLE && blake3::hash(compiled).as_bytes() == digest).then_some(compiled)
}

fn was_compiled_by(device: &vk::PhysicalDeviceProperties, compiled: &[u8]) -> bool {
    let starts = [
        size_of::<vk::PipelineCacheHeaderVersionOne>() as u32,
        vk::PipelineCacheHeaderVersion::ONE.as_raw().cast_unsigned(),
        device.vendor_id,
        device.device_id,
    ]
    .map(u32::to_le_bytes)
    .concat();

    compiled
        .strip_prefix(&starts[..])
        .is_some_and(|rest| rest.starts_with(&device.pipeline_cache_uuid))
}

fn read(path: &Path) -> io::Result<Vec<u8>> {
    let mut stored = Vec::new();

    File::open(path)?
        .take(MOST_BYTES + 1)
        .read_to_end(&mut stored)?;

    Ok(stored)
}

pub fn fitting(path: &Path, device: &vk::PhysicalDeviceProperties) -> Vec<u8> {
    let stored = match read(path) {
        Ok(stored) => stored,

        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                tracing::warn!(
                    path = %path.display(),
                    error = &error as &dyn std::error::Error,
                    "compiled pipelines could not be read and are compiled again"
                );
            }

            return Vec::new();
        }
    };

    let fits = (stored.len() as u64 <= MOST_BYTES)
        .then(|| taken_out_of(&stored))
        .flatten()
        .filter(|compiled| was_compiled_by(device, compiled));

    if fits.is_none() {
        tracing::warn!(
            path = %path.display(),
            "compiled pipelines are not what was written and are compiled again"
        );
    }

    fits.unwrap_or_default().to_vec()
}

fn write_whole(path: &Path, stored: &[u8]) -> io::Result<()> {
    let unfinished = path.with_extension(format!("{}.part", process::id()));

    let synced = || {
        let mut file = File::create(&unfinished)?;

        file.write_all(stored)?;
        file.sync_all()?;
        fs::rename(&unfinished, path)
    };

    synced().inspect_err(|_| {
        fs::remove_file(&unfinished).ok();
    })
}

impl Compiled {
    fn beside(
        device: &device::Shared,
        properties: &vk::PhysicalDeviceProperties,
        folder: &Path,
        made_of: &[u8; 32],
    ) -> Result<Self> {
        let Named {
            of_this_device,
            whole,
        } = Named::of(properties, made_of);

        let path = folder.join(FOLDER).join(whole);
        let compiled = fitting(&path, properties);
        let asked = vk::PipelineCacheCreateInfo::default()
            .flags(FILLED_FROM_ANY_THREAD)
            .initial_data(&compiled);

        Ok(Self {
            raw: unsafe { device.raw().create_pipeline_cache(&asked, None) }
                .map_err(Op::CreatingAPipelineCache.failed())?,
            path,
            of_this_device,
            bytes_kept: Mutex::new(compiled.len()),
        })
    }

    pub const fn raw(&self) -> vk::PipelineCache {
        self.raw
    }

    pub fn destroyed(self, device: &ash::Device) {
        unsafe { device.destroy_pipeline_cache(self.raw, None) };
    }

    fn kept(&self, device: &ash::Device) -> Result<()> {
        let mut bytes_kept = self.bytes_kept.lock();
        let compiled = unsafe { device.get_pipeline_cache_data(self.raw) }
            .map_err(Op::ReadingAPipelineCache.failed())?;

        if compiled.len().abs_diff(*bytes_kept) < LESS_THAN_ANY_PIPELINE_TAKES {
            return Ok(());
        }

        let keeping = |source| Error::KeepingPipelines {
            path: self.path.clone(),
            source,
        };

        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder).map_err(keeping)?;
            write_whole(&self.path, &written_around(&compiled)).map_err(keeping)?;
            self.gives_up_the_others_in(folder).map_err(keeping)?;
        }

        *bytes_kept = compiled.len();

        Ok(())
    }

    fn gives_up_the_others_in(&self, folder: &Path) -> io::Result<()> {
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();

            let is_of_this_device = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&self.of_this_device));
            let is_compiled = path.extension().is_some_and(|ending| ending == ENDING);

            if is_of_this_device && is_compiled && path != self.path {
                fs::remove_file(path)?;
            }
        }

        Ok(())
    }

    pub fn keep(&self, device: &ash::Device) {
        if let Err(error) = self.kept(device) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "compiled pipelines were not kept and are compiled again next time"
            );
        }
    }
}

impl Device {
    pub fn compile_beside(&self, folder: &Path, made_of: &[u8; 32]) -> Result<()> {
        let shared: &Arc<device::Shared> = self.shared();

        if shared.compiled().is_some() {
            return Ok(());
        }

        let compiled = Compiled::beside(shared, &shared.properties(), folder, made_of)?;

        shared.compiles_into(compiled);

        Ok(())
    }

    pub fn keep_what_is_compiled(&self) {
        let shared = self.shared();

        if let Some(compiled) = shared.compiled() {
            compiled.keep(shared.raw());
        }
    }
}

#[cfg(test)]
pub mod tests {
    use ash::vk;

    use super::{Named, TITLE, taken_out_of, was_compiled_by, written_around};

    const MADE_OF: [u8; 32] = [7; 32];

    pub fn device() -> vk::PhysicalDeviceProperties {
        vk::PhysicalDeviceProperties {
            vendor_id: 0x1002,
            device_id: 0x7550,
            driver_version: 3,
            pipeline_cache_uuid: [9; 16],
            ..Default::default()
        }
    }

    pub fn compiled_by(device: &vk::PhysicalDeviceProperties) -> Vec<u8> {
        let starts = [32, 1, device.vendor_id, device.device_id].map(u32::to_le_bytes);

        [&starts.concat(), &device.pipeline_cache_uuid[..], b"code"].concat()
    }

    #[test]
    fn what_was_written_around_pipelines_gives_them_back() {
        let compiled = compiled_by(&device());

        assert_eq!(
            taken_out_of(&written_around(&compiled)),
            Some(&compiled[..])
        );
    }

    #[test]
    fn pipelines_cut_short_changed_or_under_another_title_are_not_taken() {
        let stored = written_around(&compiled_by(&device()));

        for bytes in 0..stored.len() {
            assert_eq!(taken_out_of(&stored[..bytes]), None, "{bytes} bytes");
        }

        for at in [0, TITLE.len(), stored.len() - 1] {
            let mut changed = stored.clone();

            changed[at] ^= 1;

            assert_eq!(taken_out_of(&changed), None, "changed at {at}");
        }
    }

    #[test]
    fn pipelines_of_another_device_or_driver_are_not_taken() {
        let compiled = compiled_by(&device());
        let others = [
            vk::PhysicalDeviceProperties {
                vendor_id: 0x10de,
                ..device()
            },
            vk::PhysicalDeviceProperties {
                device_id: 1,
                ..device()
            },
            vk::PhysicalDeviceProperties {
                pipeline_cache_uuid: [8; 16],
                ..device()
            },
        ];

        assert!(was_compiled_by(&device(), &compiled));
        assert!(!was_compiled_by(&device(), &compiled[..31]));

        for other in others {
            assert!(!was_compiled_by(&other, &compiled));
        }
    }

    #[test]
    fn a_driver_and_what_it_was_made_of_each_give_another_name() {
        let named = |device: &_, made_of: &_| Named::of(device, made_of).whole;
        let newer = vk::PhysicalDeviceProperties {
            driver_version: 4,
            ..device()
        };
        let name = named(&device(), &MADE_OF);

        assert!(name.starts_with("1002-7550-"));
        assert_ne!(name, named(&newer, &MADE_OF));
        assert_ne!(name, named(&device(), &[8; 32]));
    }
}
