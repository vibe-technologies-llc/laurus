use std::{
    ffi::OsString,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

use laurus_asset::write_whole;
use toml::{Table, Value};

use super::{CHANGES, MOST_BYTES_OF_A_SAVE, SCENE};
use crate::error::{Error, Result};

pub(super) const BEFORE: &str = "before";
const NEXT: &str = "next";

fn beside(save: &Path, as_what: &str) -> PathBuf {
    let mut name = OsString::from(save);

    name.push(".");
    name.push(as_what);

    PathBuf::from(name)
}

pub(crate) fn before(save: &Path) -> PathBuf {
    beside(save, BEFORE)
}

pub(super) fn next(save: &Path) -> PathBuf {
    beside(save, NEXT)
}

fn is_whole(save: &Path) -> bool {
    let is_small_enough =
        fs::metadata(save).is_ok_and(|metadata| metadata.len() <= MOST_BYTES_OF_A_SAVE);

    is_small_enough
        && fs::read_to_string(save)
            .ok()
            .and_then(|text| text.parse::<Table>().ok())
            .is_some_and(|table| {
                table.get(SCENE).is_some_and(Value::is_str)
                    && table.get(CHANGES).is_some_and(Value::is_table)
            })
}

fn synced_folder_of(save: &Path) -> io::Result<()> {
    let folder = save
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or(Path::new("."));

    File::open(folder)?.sync_all()
}

pub(super) fn written_over(save: &Path, bytes: &[u8]) -> Result<()> {
    let next = next(save);
    let kept = |source| Error::KeepingTheSaveBefore {
        path: save.to_owned(),
        source,
    };

    write_whole(&next, &[bytes]).map_err(|source| Error::Asset { source })?;

    let moved = if is_whole(save) {
        fs::rename(save, before(save))
    } else {
        Ok(())
    }
    .and_then(|()| fs::rename(&next, save));

    if moved.is_err() {
        fs::remove_file(&next).ok();
    }

    moved.and_then(|()| synced_folder_of(save)).map_err(kept)
}
