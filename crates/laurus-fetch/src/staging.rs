use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs::{self, File},
    io::Write as _,
    path::{Path, PathBuf},
    process,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use md5::{Digest as _, Md5};

use crate::{
    Form, Holds, Map, Part, Reach, Stop,
    archive::{model_unpacked, sky_unpacked, unpacked},
    error::{Error, Result},
};

const UNFINISHED: &str = ".part";
const LEFT_BEHIND_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Clone, Debug, Default)]
pub struct Going {
    pub stop: Stop,
    came: Arc<AtomicU64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Came {
    Model { file: String },
    Material { maps: BTreeMap<Map, String> },
    Sky { file: String },
}

pub struct Standing {
    unfinished: Unfinished,
    into: PathBuf,
}

pub struct Staged {
    pub standing: Standing,
    pub came: Came,
}

struct Unfinished(PathBuf);

impl Going {
    pub fn came(&self) -> u64 {
        self.came.load(Ordering::Relaxed)
    }
}

pub fn writing(path: &Path) -> impl Fn(std::io::Error) -> Error {
    move |source| Error::Writing {
        path: path.to_owned(),
        source,
    }
}

fn is_unfinished(name: &OsStr) -> bool {
    let name = name.as_encoded_bytes();

    name.starts_with(b".") && name.ends_with(UNFINISHED.as_bytes())
}

fn takes_away_what_was_left_behind(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };

    for entry in entries.flatten() {
        let is_old = entry
            .metadata()
            .ok()
            .filter(fs::Metadata::is_dir)
            .and_then(|about| about.modified().ok()?.elapsed().ok())
            .is_some_and(|age| age > LEFT_BEHIND_AFTER);

        if is_old && is_unfinished(&entry.file_name()) {
            fs::remove_dir_all(entry.path()).ok();
        }
    }
}

impl Unfinished {
    fn beside(into: &Path) -> Result<Self> {
        static STAGED: AtomicU64 = AtomicU64::new(0);

        let around = into.parent().unwrap_or(Path::new("."));
        let name = into.file_name().unwrap_or_default().to_string_lossy();
        let folder = around.join(format!(
            ".{name}.{}-{}{UNFINISHED}",
            process::id(),
            STAGED.fetch_add(1, Ordering::Relaxed)
        ));

        fs::create_dir_all(around).map_err(writing(around))?;
        takes_away_what_was_left_behind(around);
        fs::create_dir(&folder).map_err(writing(&folder))?;

        Ok(Self(folder))
    }
}

impl Drop for Unfinished {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn written(reach: &Reach, part: &Part, into: &Path, going: &Going) -> Result<()> {
    let of_another_length = || Error::OfAnotherLength {
        file: part.named.clone(),
        said: part.bytes,
    };

    if let Some(folder) = into.parent() {
        fs::create_dir_all(folder).map_err(writing(folder))?;
    }

    let mut file = File::create_new(into).map_err(writing(into))?;
    let mut digest = Md5::new();
    let mut came = 0;

    reach
        .reads(&part.address, part.bytes, &going.stop, |piece| {
            came += piece.len() as u64;
            going.came.fetch_add(piece.len() as u64, Ordering::Relaxed);
            digest.update(piece);

            file.write_all(piece).map_err(writing(into))
        })
        .map_err(|error| match error {
            Error::TooLarge { .. } => of_another_length(),
            error => error,
        })?;

    if came != part.bytes {
        return Err(of_another_length());
    }

    if part
        .digest
        .is_some_and(|said| said[..] != digest.finalize()[..])
    {
        return Err(Error::OfAnotherDigest {
            file: part.named.clone(),
        });
    }

    file.sync_all().map_err(writing(into))
}

fn out_of<Taken>(
    reach: &Reach,
    archive: &Part,
    folder: &Path,
    going: &Going,
    takes: impl FnOnce(File) -> Result<Taken>,
) -> Result<Taken> {
    let path = folder.join(&archive.named);

    written(reach, archive, &path, going)?;

    let opened = File::open(&path).map_err(|source| Error::Reading {
        path: path.clone(),
        source,
    })?;
    let taken = takes(opened)?;

    fs::remove_file(&path).map_err(writing(&path))?;

    Ok(taken)
}

fn all_written(reach: &Reach, holds: &Holds, folder: &Path, going: &Going) -> Result<Came> {
    match holds {
        Holds::Model { itself, beside } => {
            for part in beside.iter().chain([itself]) {
                written(reach, part, &folder.join(&part.named), going)?;
            }

            Ok(Came::Model {
                file: itself.named.clone(),
            })
        }

        Holds::ModelInAnArchive(archive) => {
            let file = out_of(reach, archive, folder, going, |opened| {
                model_unpacked(opened, folder, &going.stop)
            })?;

            Ok(Came::Model { file })
        }

        Holds::Maps(maps) => {
            for (_, part) in maps {
                written(reach, part, &folder.join(&part.named), going)?;
            }

            Ok(Came::Material {
                maps: maps
                    .iter()
                    .map(|(map, part)| (*map, part.named.clone()))
                    .collect(),
            })
        }

        Holds::Archive(archive) => {
            let maps = out_of(reach, archive, folder, going, |opened| {
                unpacked(opened, folder, &going.stop)
            })?;

            Ok(Came::Material { maps })
        }

        Holds::Sky(part) => {
            written(reach, part, &folder.join(&part.named), going)?;

            Ok(Came::Sky {
                file: part.named.clone(),
            })
        }

        Holds::SkyInAnArchive { itself, archive } => {
            out_of(reach, archive, folder, going, |opened| {
                sky_unpacked(opened, folder, itself, &going.stop)
            })?;

            Ok(Came::Sky {
                file: itself.clone(),
            })
        }
    }
}

pub fn staged(reach: &Reach, form: &Form, into: &Path, going: &Going) -> Result<Staged> {
    let standing = Standing::beside(into)?;
    let came = all_written(reach, &form.holds, standing.folder(), going)?;

    Ok(Staged { standing, came })
}

fn synced(folder: &Path) -> Result<()> {
    File::open(folder)
        .and_then(|folder| folder.sync_all())
        .map_err(writing(folder))
}

impl Standing {
    pub fn beside(into: &Path) -> Result<Self> {
        if fs::symlink_metadata(into).is_ok() {
            return Err(Error::AlreadyThere {
                folder: into.to_owned(),
            });
        }

        Ok(Self {
            unfinished: Unfinished::beside(into)?,
            into: into.to_owned(),
        })
    }

    pub fn folder(&self) -> &Path {
        &self.unfinished.0
    }

    pub fn lands(self) -> Result<()> {
        synced(self.folder())?;
        fs::rename(self.folder(), &self.into).map_err(writing(&self.into))?;

        self.into.parent().map_or(Ok(()), synced)
    }
}
