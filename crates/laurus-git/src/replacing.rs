use std::{
    fs::{self, File, OpenOptions, Permissions},
    io::{self, ErrorKind, Write as _},
    path::{Path, PathBuf},
};

use crate::error::{Error, Result};

const LOCKED_BESIDE: &str = ".lock";
const REPLACED_FROM_BESIDE: &str = ".laurus-git";

pub(crate) struct Beside {
    path: PathBuf,
    onto: PathBuf,
    file: File,
    is_placed: bool,
}

impl Beside {
    fn made(onto: &Path, suffix: &str, permissions: Option<Permissions>) -> io::Result<Self> {
        let path = suffixed(onto, suffix);
        let mut options = OpenOptions::new();

        options.write(true).create_new(true);

        if let Some(permissions) = &permissions {
            is_never_wider_than(&mut options, permissions);
        }

        let beside = Self {
            file: options.open(&path)?,
            path,
            onto: onto.to_owned(),
            is_placed: false,
        };

        if let Some(permissions) = permissions {
            beside.file.set_permissions(permissions)?;
        }

        Ok(beside)
    }

    pub fn holding_the_lock_of(file: &Path) -> Result<Self> {
        Self::made(file, LOCKED_BESIDE, permissions_of(file)?).map_err(|source| {
            if source.kind() == ErrorKind::AlreadyExists {
                return Error::Locked {
                    path: suffixed(file, LOCKED_BESIDE),
                };
            }

            unwritten(file)(source)
        })
    }

    pub fn takes_the_place_with(mut self, bytes: &[u8]) -> Result<()> {
        self.file
            .write_all(bytes)
            .and_then(|()| self.file.sync_all())
            .and_then(|()| fs::rename(&self.path, &self.onto))
            .map_err(unwritten(&self.onto))?;
        self.is_placed = true;

        Ok(())
    }
}

impl Drop for Beside {
    fn drop(&mut self) {
        if !self.is_placed {
            fs::remove_file(&self.path).ok();
        }
    }
}

pub(crate) fn written_with_the_mode_of(like: &Path, path: &Path, bytes: &[u8]) -> Result<()> {
    let permissions = permissions_of(like)?;

    fs::remove_file(suffixed(path, REPLACED_FROM_BESIDE)).ok();

    Beside::made(path, REPLACED_FROM_BESIDE, permissions)
        .map_err(unwritten(path))?
        .takes_the_place_with(bytes)
}

pub(crate) fn linked_to(path: &Path) -> Result<PathBuf> {
    fs::canonicalize(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })
}

fn permissions_of(path: &Path) -> Result<Option<Permissions>> {
    match fs::metadata(path) {
        Ok(metadata) => Ok(Some(metadata.permissions())),
        Err(source) if source.kind() == ErrorKind::NotFound => Ok(None),
        Err(source) => Err(Error::Read {
            path: path.to_owned(),
            source,
        }),
    }
}

fn suffixed(path: &Path, suffix: &str) -> PathBuf {
    let mut suffixed = path.as_os_str().to_owned();

    suffixed.push(suffix);

    suffixed.into()
}

fn unwritten(path: &Path) -> impl Fn(io::Error) -> Error {
    let path = path.to_owned();

    move |source| Error::Write {
        path: path.clone(),
        source,
    }
}

#[cfg(unix)]
fn is_never_wider_than(options: &mut OpenOptions, permissions: &Permissions) {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    options.mode(permissions.mode());
}

#[cfg(not(unix))]
fn is_never_wider_than(_: &mut OpenOptions, _: &Permissions) {}
