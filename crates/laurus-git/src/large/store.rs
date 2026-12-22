use std::{
    fs::{self, File},
    io::{self, ErrorKind, Read, Seek, Write},
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicUsize, Ordering},
};

use sha2::{Digest, Sha256};

use crate::{
    error::{Error, Result},
    large::pointer::{Oid, Pointer},
    moving::placed_through,
};

const FOLDER: &str = "lfs";
const OBJECTS: &str = "objects";
const UNFINISHED: &str = "tmp";
const HALF_FETCHED: &str = "incomplete";
const ENDS_A_HALF: &str = ".part";
const SPOILT: &str = "bad";
const BYTES_AT_ONCE: usize = 1 << 17;

#[derive(Clone, Debug)]
pub(crate) struct Store {
    root: PathBuf,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Left {
    TakenAway,
    ToBeGoneOnWith,
    InPlace,
}

pub(crate) struct Incoming {
    file: File,
    path: PathBuf,
    sum: Sha256,
    bytes: u64,
    left: Left,
}

fn read_of(path: &Path) -> impl Fn(io::Error) -> Error {
    move |source| Error::Read {
        path: path.to_owned(),
        source,
    }
}

fn write_of(path: &Path) -> impl Fn(io::Error) -> Error {
    move |source| Error::Write {
        path: path.to_owned(),
        source,
    }
}

pub(crate) fn summed(path: &Path) -> Result<Pointer> {
    let mut file = File::open(path).map_err(read_of(path))?;
    let mut piece = vec![0; BYTES_AT_ONCE];
    let mut sum = Sha256::new();
    let mut bytes = 0;

    loop {
        let read = file.read(&mut piece).map_err(read_of(path))?;

        if read == 0 {
            break;
        }

        sum.update(&piece[..read]);
        bytes += read as u64;
    }

    Ok(Pointer {
        oid: Oid::of(sum.finalize().into()),
        bytes,
    })
}

impl Incoming {
    pub(crate) const fn bytes(&self) -> u64 {
        self.bytes
    }

    pub(crate) fn takes(&mut self, piece: &[u8]) -> Result<()> {
        self.file.write_all(piece).map_err(write_of(&self.path))?;
        self.sum.update(piece);
        self.bytes += piece.len() as u64;

        Ok(())
    }

    pub(crate) fn starts_over(&mut self) -> Result<()> {
        self.file
            .set_len(0)
            .and_then(|()| self.file.rewind())
            .map_err(write_of(&self.path))?;
        self.sum.reset();
        self.bytes = 0;

        Ok(())
    }

    fn goes_on(&mut self, is_wanted: impl Fn() -> Result<()>) -> Result<()> {
        let mut piece = vec![0; BYTES_AT_ONCE];

        loop {
            is_wanted()?;

            let read = self.file.read(&mut piece).map_err(read_of(&self.path))?;

            if read == 0 {
                return Ok(());
            }

            self.sum.update(&piece[..read]);
            self.bytes += read as u64;
        }
    }

    pub(crate) fn lands(&mut self, store: &Store, promised: &Pointer) -> Result<()> {
        if self.bytes != promised.bytes {
            return Err(Error::AnotherLength {
                oid: promised.oid,
                promised: promised.bytes,
                came: self.bytes,
            });
        }

        if Oid::of(self.sum.finalize_reset().into()) != promised.oid {
            self.left = Left::TakenAway;

            return Err(Error::AnotherDigest { oid: promised.oid });
        }

        store.keeps(&self.file, &self.path, promised)?;
        self.left = Left::InPlace;

        Ok(())
    }
}

impl Drop for Incoming {
    fn drop(&mut self) {
        let is_taken_away = match self.left {
            Left::TakenAway => true,
            Left::ToBeGoneOnWith => self.bytes == 0,
            Left::InPlace => false,
        };

        if is_taken_away {
            fs::remove_file(&self.path).ok();
        }
    }
}

impl Store {
    pub(crate) fn of(git_folder: &Path) -> Self {
        Self {
            root: git_folder.join(FOLDER),
        }
    }

    pub(crate) fn path_of(&self, oid: &Oid) -> PathBuf {
        let name = oid.to_string();

        self.root
            .join(OBJECTS)
            .join(&name[..2])
            .join(&name[2..4])
            .join(name)
    }

    pub(crate) fn objects_folder(&self) -> PathBuf {
        self.root.join(OBJECTS)
    }

    pub(crate) fn folders_of_leftovers(&self) -> [PathBuf; 3] {
        [UNFINISHED, HALF_FETCHED, SPOILT].map(|folder| self.root.join(folder))
    }

    pub(crate) fn has(&self, pointer: &Pointer) -> bool {
        pointer.bytes == 0
            || fs::metadata(self.path_of(&pointer.oid))
                .is_ok_and(|metadata| metadata.is_file() && metadata.len() == pointer.bytes)
    }

    fn unfinished(&self) -> Result<PathBuf> {
        static BEGUN: AtomicUsize = AtomicUsize::new(0);

        let folder = self.root.join(UNFINISHED);

        fs::create_dir_all(&folder).map_err(write_of(&folder))?;

        Ok(folder.join(format!(
            "laurus-{}-{}",
            process::id(),
            BEGUN.fetch_add(1, Ordering::Relaxed)
        )))
    }

    pub(crate) fn begins(&self) -> Result<Incoming> {
        let path = self.unfinished()?;
        let file = File::create(&path).map_err(write_of(&path))?;

        Ok(Incoming {
            file,
            path,
            sum: Sha256::new(),
            bytes: 0,
            left: Left::TakenAway,
        })
    }

    pub(crate) fn goes_on_with(
        &self,
        pointer: &Pointer,
        is_wanted: impl Fn() -> Result<()>,
    ) -> Result<Incoming> {
        let folder = self.root.join(HALF_FETCHED);
        let path = folder.join(format!("{}{ENDS_A_HALF}", pointer.oid));

        fs::create_dir_all(&folder).map_err(write_of(&folder))?;

        let file = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(write_of(&path))?;

        if file.try_lock().is_err() {
            return self.begins();
        }

        let mut incoming = Incoming {
            file,
            path,
            sum: Sha256::new(),
            bytes: 0,
            left: Left::ToBeGoneOnWith,
        };

        incoming.goes_on(is_wanted)?;

        if incoming.bytes > pointer.bytes {
            incoming.starts_over()?;
        }

        Ok(incoming)
    }

    fn keeps(&self, file: &File, path: &Path, pointer: &Pointer) -> Result<()> {
        let kept = self.path_of(&pointer.oid);
        let failed = write_of(&kept);

        if let Some(folder) = kept.parent() {
            fs::create_dir_all(folder).map_err(&failed)?;
        }

        file.sync_all().map_err(&failed)?;

        match fs::rename(path, &kept) {
            Err(error) if error.kind() == ErrorKind::NotFound && self.has(pointer) => Ok(()),
            renamed => renamed.map_err(failed),
        }
    }

    pub(crate) fn takes(&self, file: &Path) -> Result<Pointer> {
        let incoming = self.begins()?;
        let mut from = File::open(file).map_err(read_of(file))?;

        io::copy(&mut from, &mut &incoming.file).map_err(write_of(&incoming.path))?;

        let pointer = summed(&incoming.path)?;

        if pointer.bytes > 0 && !self.has(&pointer) {
            self.keeps(&incoming.file, &incoming.path, &pointer)?;
        }

        Ok(pointer)
    }

    pub(crate) fn gives(&self, pointer: &Pointer, to: &Path, is_executable: bool) -> Result<bool> {
        if pointer.bytes == 0 {
            return placed_through(to, is_executable, |_| Ok(())).map(|()| true);
        }

        let kept = self.path_of(&pointer.oid);

        if !self.has(pointer) {
            return Ok(false);
        }

        if summed(&kept)? != *pointer {
            self.sets_aside(&pointer.oid)?;

            return Ok(false);
        }

        let mut from = File::open(&kept).map_err(read_of(&kept))?;

        placed_through(to, is_executable, |file| {
            io::copy(&mut from, file).map(drop)
        })?;

        Ok(true)
    }

    fn sets_aside(&self, oid: &Oid) -> Result<()> {
        let folder = self.root.join(SPOILT);
        let aside = folder.join(oid.to_string());

        tracing::warn!(%oid, "a large file kept by git is not what it was and was set aside");
        fs::create_dir_all(&folder).map_err(write_of(&folder))?;
        fs::rename(self.path_of(oid), &aside).map_err(write_of(&aside))
    }

    pub(crate) fn hands(&self, pointer: &Pointer, to: &Self) -> Result<()> {
        let kept = self.path_of(&pointer.oid);
        let mut incoming = to.begins()?;
        let mut from = File::open(&kept).map_err(read_of(&kept))?;
        let mut piece = vec![0; BYTES_AT_ONCE];

        loop {
            let read = from.read(&mut piece).map_err(read_of(&kept))?;

            if read == 0 {
                return incoming.lands(to, pointer);
            }

            incoming.takes(&piece[..read])?;
        }
    }
}
