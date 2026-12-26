use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU32, Ordering},
};

use crate::error::{Error, Result};

const MOST_TRIED: u32 = 1000;

static MADE: AtomicU32 = AtomicU32::new(0);

pub struct Scratch(PathBuf);

fn made_by_nobody_else(folder: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;

        fs::DirBuilder::new().mode(0o700).create(folder)
    }

    #[cfg(not(unix))]
    fs::create_dir(folder)
}

impl Scratch {
    pub fn made() -> Result<Self> {
        let mut tried = 0;

        loop {
            let folder = env::temp_dir().join(format!(
                "laurus-test-{}-{}",
                process::id(),
                MADE.fetch_add(1, Ordering::Relaxed)
            ));

            match made_by_nobody_else(&folder) {
                Ok(()) => return Ok(Self(folder)),

                Err(error)
                    if error.kind() == io::ErrorKind::AlreadyExists && tried < MOST_TRIED =>
                {
                    tried += 1;
                }

                Err(source) => {
                    return Err(Error::NoScratch { folder, source });
                }
            }
        }
    }

    pub fn folder(&self) -> &Path {
        &self.0
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                folder = %self.0.display(),
                "what was written only in passing is left where it is"
            );
        }
    }
}
