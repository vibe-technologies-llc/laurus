use std::{
    fmt::Write as _,
    os::unix::ffi::OsStrExt as _,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    thread::Builder,
    time::Duration,
};

use tracing::Level;
use zbus::blocking::connection::Builder as Bus;

use crate::{
    bench::Bench,
    dragging::Refused,
    error::{Error, Result},
    log::Messages,
    panels::files::places_of,
};

const MANAGER: &str = "org.freedesktop.FileManager1";
const MANAGER_AT: &str = "/org/freedesktop/FileManager1";
const SHOWS: &str = "ShowItems";
const WAITS: Duration = Duration::from_secs(5);
const OPENER: &str = "xdg-open";

#[derive(Clone)]
pub struct Desktop(Arc<dyn Fn(PathBuf, Messages) + Send + Sync>);

impl Default for Desktop {
    fn default() -> Self {
        Self::of(shows_off_the_frame)
    }
}

impl Desktop {
    pub fn of(shows: impl Fn(PathBuf, Messages) + Send + Sync + 'static) -> Self {
        Self(Arc::new(shows))
    }

    pub fn shows(&self, path: PathBuf, messages: Messages) {
        (self.0)(path, messages);
    }
}

pub fn uri_of(path: &Path) -> String {
    let mut uri = "file://".to_owned();

    for &byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            let _ = write!(uri, "%{byte:02X}");
        }
    }

    uri
}

fn folder_to_open(path: &Path) -> &Path {
    if path.is_dir() {
        path
    } else {
        path.parent().unwrap_or(path)
    }
}

fn asks_the_file_manager(uri: &str) -> zbus::Result<()> {
    let bus = Bus::session()?.method_timeout(WAITS).build()?;

    bus.call_method(
        Some(MANAGER),
        MANAGER_AT,
        Some(MANAGER),
        SHOWS,
        &(vec![uri], ""),
    )?;

    Ok(())
}

fn opens_the_folder(folder: &Path) -> Result<()> {
    let status = Command::new(OPENER)
        .arg(uri_of(folder))
        .status()
        .map_err(|source| Error::StartingTheOpener { source })?;

    if status.success() {
        Ok(())
    } else {
        Err(Error::NotOpened {
            path: folder.to_owned(),
            status,
        })
    }
}

pub fn shows(
    path: &Path,
    by_bus: impl FnOnce(&str) -> zbus::Result<()>,
    by_opening: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    match by_bus(&uri_of(path)) {
        Ok(()) => Ok(()),

        Err(error) => {
            tracing::debug!(
                error = &error as &dyn std::error::Error,
                "no file manager answered, so the folder is opened"
            );

            by_opening(folder_to_open(path))
        }
    }
}

fn shows_off_the_frame(path: PathBuf, messages: Messages) {
    let told = messages.clone();
    let begun = Builder::new()
        .name("showing-a-file".to_owned())
        .spawn(move || {
            if let Err(error) = shows(&path, asks_the_file_manager, opens_the_folder) {
                told.complain(&error);
            }
        });

    if let Err(source) = begun {
        messages.complain(&Error::StartingAThread { source });
    }
}

impl Bench {
    pub fn shows_in_the_files(&mut self, file: &str) {
        let there = places_of(self, file.trim_end_matches('/')).find(|path| path.exists());

        match there {
            Some(path) => self.desktop.shows(path, self.messages.clone()),

            None => self.messages.say(
                Level::WARN,
                Refused::IsNotAFileThere(file.to_owned()).to_string(),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, path::Path};

    use super::{shows, uri_of};

    #[test]
    fn a_path_is_told_as_a_file_uri_with_what_is_no_plain_letter_escaped() {
        let uri = uri_of(Path::new("/home/a b/50%#?é.png"));

        assert_eq!(uri, "file:///home/a%20b/50%25%23%3F%C3%A9.png");
    }

    #[test]
    fn a_folder_is_opened_where_no_file_manager_answers_and_not_where_one_does() {
        let opened = RefCell::new(Vec::new());
        let asked = RefCell::new(Vec::new());
        let opens = |folder: &Path| {
            opened.borrow_mut().push(folder.to_owned());
            Ok(())
        };

        shows(
            Path::new("/tmp/a.png"),
            |uri| {
                asked.borrow_mut().push(uri.to_owned());
                Ok(())
            },
            opens,
        )
        .expect("shown");

        assert_eq!(*asked.borrow(), ["file:///tmp/a.png"]);
        assert!(opened.borrow().is_empty());

        shows(
            Path::new("/tmp/nowhere/a.png"),
            |_| Err(zbus::Error::Unsupported),
            opens,
        )
        .expect("opened");

        assert_eq!(*opened.borrow(), [Path::new("/tmp/nowhere")]);
    }
}
