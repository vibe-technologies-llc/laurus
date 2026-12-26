use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    path::{self, Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

use laurus_asset::{
    Library, Made, Model, Swept, Tailored, files, imported, links_of, packed_sky_note,
};
use laurus_core::{PropertyKind, span};
use laurus_physics::Cuts;
use laurus_scene::Dress;
use parking_lot::{Condvar, Mutex};

use crate::{
    along::ahead,
    error::{Error, Result},
    finer::Tail,
    gathered::{Code, Gathered},
    materials::coded::role_of,
    models::{broken::cutting_as, wears},
    pictured::Pictured,
    project::Opened,
    shared_values::SharedValues,
    stage::Folders,
    tailored::{sound_cooked, sounds_asked_of},
    workshop::{Texts, Workshop},
};

const COOKED_AT_ONCE: usize = 4;
const MOST_BYTES_OF_SOURCES_AT_ONCE: u64 = 1 << 30;

#[derive(Clone, Debug, PartialEq)]
pub enum Is {
    Model,
    Picture(Box<Pictured<PathBuf>>),
    Sky,
    Surface(Box<Code>),
    Sound(Tailored),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToCook {
    pub named: String,
    pub path: PathBuf,
    pub is: Is,
    pub cuts: BTreeSet<(String, Cuts)>,
}

#[derive(Clone, Debug)]
pub struct OnItsShelf {
    pub path: PathBuf,
    pub packed_as: PathBuf,
    pub textures: Vec<PathBuf>,
    pub pictures: Vec<(PathBuf, PathBuf)>,
    pub pieces: Vec<PathBuf>,
    pub note: Option<(String, Vec<u8>)>,
    pub made: Made,
    pub took: Duration,
}

#[derive(Debug)]
pub enum OneCooked<'a> {
    Made {
        file: &'a str,
        bytes: u64,
        took: Duration,
    },
    Failed {
        file: &'a str,
        error: &'a Error,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CookedAhead {
    pub made: usize,
    pub there_before: usize,
    pub failed: usize,
    pub bytes: u64,
    pub took: Duration,
    pub missing: BTreeSet<String>,
    pub left_to_play: usize,
}

struct Shelved {
    path: PathBuf,
    made: Made,
}

struct WorkedSurface {
    path: PathBuf,
    pictures: Vec<(PathBuf, PathBuf)>,
    made: Made,
}

#[derive(Default)]
struct Room {
    taken: Mutex<u64>,
    freed: Condvar,
}

struct Taken<'a> {
    room: &'a Room,
    bytes: u64,
}

impl Room {
    fn for_as_many(&self, bytes: u64) -> Taken<'_> {
        let mut taken = self.taken.lock();

        while *taken > 0 && taken.saturating_add(bytes) > MOST_BYTES_OF_SOURCES_AT_ONCE {
            self.freed.wait(&mut taken);
        }

        *taken = taken.saturating_add(bytes);

        Taken { room: self, bytes }
    }
}

impl Drop for Taken<'_> {
    fn drop(&mut self) {
        let mut taken = self.room.taken.lock();

        *taken = taken.saturating_sub(self.bytes);
        self.room.freed.notify_all();
    }
}

impl ToCook {
    fn bytes_of_its_sources(&self) -> u64 {
        let linked = match &self.is {
            Is::Model => links_of(&self.path).unwrap_or_default(),

            Is::Picture(picture) => picture
                .over
                .iter()
                .map(|(relief, _)| relief.clone())
                .collect(),

            Is::Sky | Is::Surface(_) | Is::Sound(_) => Vec::new(),
        };

        linked
            .iter()
            .chain([&self.path])
            .filter_map(|path| files::bytes_of(path).ok())
            .sum()
    }

    fn cut(&self, model: &Model, library: &Library) -> Result<Vec<Shelved>> {
        self.cuts
            .iter()
            .filter_map(|(variant, cuts)| {
                let mut dressed = Cow::Borrowed(model);

                if !variant.is_empty() {
                    wears(
                        dressed.to_mut(),
                        &Dress {
                            file: self.named.clone(),
                            variant: variant.clone(),
                        },
                    );
                }

                match library.chips_of(&dressed, cutting_as(*cuts)) {
                    Ok(cut) => Some(Ok(Shelved {
                        path: library.path_of_model(&cut.name),
                        made: cut.made,
                    })),

                    Err(laurus_asset::Error::Uncut(why)) => {
                        tracing::warn!(
                            error = &why as &dyn std::error::Error,
                            file = self.named,
                            "a model that cannot be cut into pieces never breaks"
                        );

                        None
                    }

                    Err(source) => Some(Err(Error::Asset { source })),
                }
            })
            .collect()
    }

    fn worked_out(code: &Code, library: &Library) -> Result<WorkedSurface> {
        let looked = Workshop::of_this_process().works_out(
            &code.named,
            Texts {
                roots: &code.roots,
                drafts: &code.drafts,
                shared: &SharedValues::of(&code.roots),
            },
            library,
        );
        let worked = looked.found?;

        let pictures = code.pictures.iter().filter_map(|(property, path)| {
            let declared = worked
                .properties
                .iter()
                .find(|declared| declared.name == *property)?;

            match declared.kind {
                PropertyKind::Picture { of } => Some((path, role_of(of))),
                _ => None,
            }
        });
        let mut made = worked.made;
        let mut beside = Vec::new();

        for (path, role) in pictures {
            let cooked = library
                .picture(path, role)
                .map_err(|source| Error::Asset { source })?;
            let path = library.path_of_picture(&cooked.name);

            let packed_as = cooked
                .unheld
                .map_or_else(|| path.clone(), |name| library.path_of_picture(&name));

            beside.push((packed_as, path));

            if cooked.made == Made::JustNow {
                made = Made::JustNow;
            }
        }

        let own = library.path_of_a_worked_surface(&worked.sources);
        let of_its_pack = || {
            let shelf = library.of_the_pack_around(&code.roots.found(&code.named).ok()?)?;

            Some(shelf.path_of_a_worked_surface(&worked.sources))
                .filter(|path| files::is_file(path))
        };

        let path = if files::is_file(&own) {
            own
        } else {
            of_its_pack().unwrap_or(own)
        };

        Ok(WorkedSurface {
            path,
            pictures: beside,
            made,
        })
    }

    fn cooked(&self, library: &Library) -> Result<OnItsShelf> {
        let _cooks = span("cook a file");
        let began = Instant::now();
        let asset = |source| Error::Asset { source };

        let mut pieces = Vec::new();
        let mut pictures = Vec::new();
        let mut packed_as = None;
        let mut note = None;

        let (path, textures, made) = match &self.is {
            Is::Model => {
                let cooked = imported(&self.path, library).map_err(asset)?;
                let textures = cooked
                    .it
                    .textures
                    .iter()
                    .map(|name| library.path_of_texture(name))
                    .collect();

                let cut = self.cut(&cooked.it, library)?;
                let is_new = cut.iter().any(|cut| cut.made == Made::JustNow);

                pieces.extend(cut.into_iter().map(|cut| cut.path));

                (
                    library.path_of_model(&cooked.name),
                    textures,
                    if is_new { Made::JustNow } else { cooked.made },
                )
            }

            Is::Picture(picture) => {
                let cooked = picture.cooked(library, Tail::SINCE).map_err(asset)?;

                packed_as = cooked.unheld.map(|name| library.path_of_picture(&name));

                (
                    library.path_of_picture(&cooked.name),
                    Vec::new(),
                    cooked.made,
                )
            }

            Is::Sky => {
                let cooked = library
                    .levels_of_a_sky(&self.path, Tail::SINCE_OF_A_SKY)
                    .map_err(asset)?;

                note = files::bytes_of(&self.path)
                    .ok()
                    .map(|bytes| packed_sky_note(&self.named, bytes, &cooked.name));

                (
                    library.path_of_panorama(&cooked.name),
                    Vec::new(),
                    cooked.made,
                )
            }

            Is::Surface(code) => {
                let worked = Self::worked_out(code, library)?;

                pictures = worked.pictures;

                (worked.path, Vec::new(), worked.made)
            }

            Is::Sound(says) => {
                let cooked = sound_cooked(&self.path, *says, library)?;

                (cooked.path, Vec::new(), cooked.made)
            }
        };

        Ok(OnItsShelf {
            packed_as: packed_as.unwrap_or_else(|| path.clone()),
            path,
            textures,
            pictures,
            pieces,
            note,
            made,
            took: began.elapsed(),
        })
    }
}

impl OnItsShelf {
    pub fn files(&self) -> impl Iterator<Item = &PathBuf> {
        self.textures
            .iter()
            .chain(self.pictures.iter().map(|(_, path)| path))
            .chain(&self.pieces)
            .chain([&self.path])
    }
}

fn bytes_together<'a>(files: impl IntoIterator<Item = &'a PathBuf>) -> u64 {
    files
        .into_iter()
        .filter_map(|path| files::bytes_of(path).ok())
        .sum()
}

pub fn to_cook(gathered: &Gathered) -> Vec<ToCook> {
    let Gathered {
        plain,
        models,
        pictures,
        skies,
        codes,
        broken,
        ..
    } = gathered;

    let models = models.iter().map(|(named, path)| ToCook {
        named: named.clone(),
        path: path.clone(),
        cuts: broken.get(path).cloned().unwrap_or_default(),
        is: Is::Model,
    });
    let pictures = pictures.iter().map(|(picture, named)| ToCook {
        named: named.clone(),
        path: picture.file.clone(),
        is: Is::Picture(Box::new(picture.clone())),
        cuts: BTreeSet::new(),
    });
    let skies = skies.iter().map(|(path, named)| ToCook {
        named: named.clone(),
        path: path.clone(),
        is: Is::Sky,
        cuts: BTreeSet::new(),
    });

    let codes = codes.iter().map(|(path, code)| ToCook {
        named: code.named.clone(),
        path: path.clone(),
        is: Is::Surface(Box::new(code.clone())),
        cuts: BTreeSet::new(),
    });

    let sounds = sounds_asked_of(plain)
        .into_iter()
        .map(|(named, path, says)| ToCook {
            named: named.clone(),
            path: path.clone(),
            is: Is::Sound(says),
            cuts: BTreeSet::new(),
        });

    models
        .chain(pictures)
        .chain(skies)
        .chain(codes)
        .chain(sounds)
        .collect()
}

pub fn all_cooked(
    all: &[ToCook],
    library: &Library,
    told: impl Fn(&ToCook, &Result<OnItsShelf>) + Sync,
) -> Vec<Result<OnItsShelf>> {
    let next = AtomicUsize::new(0);
    let room = Room::default();
    let cooked = Mutex::new(BTreeMap::new());

    let cooks = || {
        while let nth = next.fetch_add(1, Ordering::Relaxed)
            && let Some(one) = all.get(nth)
        {
            let taken = room.for_as_many(one.bytes_of_its_sources());
            let done = one.cooked(library);

            drop(taken);
            told(one, &done);
            cooked.lock().insert(nth, done);
        }
    };

    thread::scope(|scope| {
        for _ in 0..all.len().min(COOKED_AT_ONCE) {
            scope.spawn(cooks);
        }
    });

    cooked.into_inner().into_values().collect()
}

pub fn cooked_ahead(
    project: &Path,
    folders: &Folders,
    told: impl Fn(OneCooked<'_>) + Sync,
) -> Result<CookedAhead> {
    let began = Instant::now();
    let project = path::absolute(project).map_err(|source| Error::ReadingAFolder {
        path: project.to_owned(),
        source,
    })?;

    let opened = Opened::at(&project)?;
    let gathered = Gathered::of(&opened, &folders.sources, None)?;

    let library = Library::in_folder(&folders.library);
    let all = all_cooked(&to_cook(&gathered), &library, |one, done| match done {
        Ok(shelved) if shelved.made == Made::JustNow => told(OneCooked::Made {
            file: &one.named,
            bytes: bytes_together(shelved.files()),
            took: shelved.took,
        }),

        Ok(_) => {}

        Err(error) => told(OneCooked::Failed {
            file: &one.named,
            error,
        }),
    });

    let shelved: Vec<&OnItsShelf> = all.iter().flatten().collect();
    let made = shelved
        .iter()
        .filter(|shelved| shelved.made == Made::JustNow)
        .count();
    let mut files: BTreeSet<PathBuf> = shelved
        .iter()
        .flat_map(|shelved| shelved.files())
        .cloned()
        .collect();

    let mut counted = CookedAhead {
        made,
        there_before: shelved.len() - made,
        failed: all.len() - shelved.len(),
        left_to_play: gathered.laid.left_to_play,
        ..CookedAhead::default()
    };

    for (called, part) in ahead::cooked(&gathered.laid.laid, &library) {
        match part {
            Ok(part) => {
                if part.made == Made::JustNow {
                    counted.made += 1;
                    told(OneCooked::Made {
                        file: &part.called,
                        bytes: bytes_together([&part.path]),
                        took: part.took,
                    });
                } else {
                    counted.there_before += 1;
                }

                files.insert(part.path);
            }

            Err(error) => {
                counted.failed += 1;
                told(OneCooked::Failed {
                    file: &called,
                    error: &error,
                });
            }
        }
    }

    Ok(CookedAhead {
        bytes: bytes_together(&files),
        took: began.elapsed(),
        missing: gathered.missing,
        ..counted
    })
}

pub fn stale_in_the_library(folders: &Folders, unused_for: Duration) -> Result<Swept> {
    Library::in_folder(&folders.library)
        .stale(unused_for)
        .map_err(|source| Error::Library { source })
}

pub fn library_swept(folders: &Folders, unused_for: Duration) -> Result<Swept> {
    Library::in_folder(&folders.library)
        .swept(unused_for)
        .map_err(|source| Error::Library { source })
}

#[cfg(test)]
mod tests {
    use std::{thread, time::Duration};

    use super::{MOST_BYTES_OF_SOURCES_AT_ONCE, Room};

    #[test]
    fn what_is_too_large_waits_for_the_rest_and_is_cooked_alone() {
        const TOO_LARGE: u64 = MOST_BYTES_OF_SOURCES_AT_ONCE * 2;

        let room = Room::default();
        let first = room.for_as_many(1);

        thread::scope(|scope| {
            let large = scope.spawn(|| {
                let _all_of_it = room.for_as_many(TOO_LARGE);

                *room.taken.lock()
            });

            thread::sleep(Duration::from_millis(20));

            assert!(!large.is_finished());

            drop(first);

            assert_eq!(large.join().expect("it was let in"), TOO_LARGE);
        });

        assert_eq!(*room.taken.lock(), 0);
    }
}
