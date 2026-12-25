use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io, mem,
    path::{self, Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use laurus_asset::{files, write_whole};
use laurus_runtime::{HeldOver, read_a_made_clip};
use laurus_scene::{MadeClip, name_of_a_made_clip};

use crate::{
    document::Moved,
    error::{Error, Result},
    filing::with_the_clips_beside,
    versions::refuses_what_wants_a_lock,
};

pub type ClipSides = [Option<Arc<MadeClip>>; 2];

type Stamp = (u64, Option<SystemTime>);

#[derive(Clone, Debug, PartialEq)]
pub struct Reclipped {
    pub file: String,
    pub path: PathBuf,
    pub clip: Option<Arc<MadeClip>>,
}

#[derive(Clone, Debug)]
struct Held {
    path: PathBuf,
    now: Option<Arc<MadeClip>>,
    saved: Option<Arc<MadeClip>>,
    on_disk: Option<Stamp>,
    is_away: bool,
}

#[derive(Debug, Default)]
pub struct Clips {
    held: BTreeMap<String, Held>,
    times_changed: u64,
}

fn stamp_of(path: &Path) -> Option<Stamp> {
    let about = fs::metadata(path).ok()?;

    Some((about.len(), about.modified().ok()))
}

fn read(path: &Path) -> Result<Option<Arc<MadeClip>>> {
    if !files::is_file(path) {
        return Ok(None);
    }

    read_a_made_clip(path)
        .map(|clip| Some(Arc::new(clip)))
        .map_err(|source| Error::Runtime {
            source: Box::new(source),
        })
}

fn keeps_what_changed<V: Clone + PartialEq>(
    [mine, before]: [&BTreeMap<String, V>; 2],
    theirs: &mut BTreeMap<String, V>,
) {
    let names: BTreeSet<&String> = mine.keys().chain(before.keys()).collect();

    for name in names {
        if mine.get(name) == before.get(name) {
            continue;
        }

        match mine.get(name) {
            Some(value) => theirs.insert(name.clone(), value.clone()),
            None => theirs.remove(name),
        };
    }
}

fn both_changes(mine: &MadeClip, before: &MadeClip, theirs: &MadeClip) -> MadeClip {
    let mut both = theirs.clone();

    if mine.origin != before.origin {
        both.origin.clone_from(&mine.origin);
    }

    if mine.joins_over.total_cmp(&before.joins_over).is_ne() {
        both.joins_over = mine.joins_over;
    }

    if mine.travels != before.travels {
        both.travels.clone_from(&mine.travels);
    }

    if mine.marks != before.marks {
        both.marks.clone_from(&mine.marks);
    }

    keeps_what_changed([&mine.pairs, &before.pairs], &mut both.pairs);
    keeps_what_changed([&mine.joints, &before.joints], &mut both.joints);
    keeps_what_changed([&mine.pieces, &before.pieces], &mut both.pieces);
    keeps_what_changed([&mine.shapes, &before.shapes], &mut both.shapes);

    both
}

fn are_one(one: Option<&Arc<MadeClip>>, other: Option<&Arc<MadeClip>>) -> bool {
    match (one, other) {
        (Some(one), Some(other)) => Arc::ptr_eq(one, other) || one == other,
        (one, other) => one.is_none() && other.is_none(),
    }
}

impl Held {
    fn read(path: &Path) -> Result<Self> {
        let on_disk = stamp_of(path);
        let saved = read(path)?;

        Ok(Self {
            path: path.to_owned(),
            now: saved.clone(),
            saved,
            on_disk,
            is_away: false,
        })
    }

    fn is_changed(&self) -> bool {
        !are_one(self.now.as_ref(), self.saved.as_ref())
    }

    fn with_what_was_written_elsewhere(&mut self) -> Result<Option<Option<Arc<MadeClip>>>> {
        if self.is_away {
            return Ok(None);
        }

        let on_disk = stamp_of(&self.path);

        if on_disk == self.on_disk {
            return Ok(None);
        }

        self.on_disk = on_disk;

        let theirs = read(&self.path)?;

        if theirs == self.saved {
            return Ok(None);
        }

        let becomes = match (&self.now, &self.saved, &theirs) {
            _ if !self.is_changed() => theirs.clone(),

            (Some(mine), Some(before), Some(theirs)) => {
                Some(Arc::new(both_changes(mine, before, theirs)))
            }

            (mine, ..) => mine.clone(),
        };

        self.saved = theirs;

        Ok((becomes != self.now).then_some(becomes))
    }

    fn write(&mut self) -> Result<()> {
        let path = &self.path;

        if let Some(clip) = &self.now {
            write_whole(path, &[clip.written().as_bytes()]).map_err(|source| {
                Error::SavingAClip {
                    path: path.clone(),
                    source,
                }
            })?;
        } else {
            match fs::remove_file(path) {
                Err(source) if source.kind() != io::ErrorKind::NotFound => {
                    return Err(Error::RemovingAClip {
                        path: path.clone(),
                        source,
                    });
                }

                _ => {}
            }

            if let Some(folder) = path.parent() {
                fs::remove_dir(folder).ok();
            }
        }

        self.saved.clone_from(&self.now);
        self.on_disk = stamp_of(&self.path);

        Ok(())
    }
}

impl Clips {
    pub const fn times_changed(&self) -> u64 {
        self.times_changed
    }

    pub fn holds(&self, file: &str) -> bool {
        self.held.contains_key(file)
    }

    pub fn now(&self, file: &str) -> Option<&Arc<MadeClip>> {
        self.held.get(file)?.now.as_ref()
    }

    pub fn takes_in(&mut self, file: &str, path: &Path) -> Result<()> {
        if !self.holds(file) {
            self.held.insert(file.to_owned(), Held::read(path)?);
        }

        Ok(())
    }

    pub fn takes_up(&mut self, left: &Reclipped) {
        if !self.holds(&left.file) {
            let held = Held::read(&left.path).unwrap_or_else(|_| Held {
                path: left.path.clone(),
                now: None,
                saved: None,
                on_disk: stamp_of(&left.path),
                is_away: false,
            });

            self.held.insert(left.file.clone(), held);
        }
    }

    pub fn becomes(
        &mut self,
        file: &str,
        clip: Option<Arc<MadeClip>>,
    ) -> Option<Option<Arc<MadeClip>>> {
        let held = self.held.get_mut(file)?;

        self.times_changed += 1;

        Some(mem::replace(&mut held.now, clip))
    }

    pub fn changed_since(
        &self,
        before: BTreeMap<String, Option<Arc<MadeClip>>>,
    ) -> BTreeMap<String, ClipSides> {
        before
            .into_iter()
            .filter_map(|(file, before)| {
                let after = self.held.get(&file)?.now.clone();

                (before != after).then_some((file, [before, after]))
            })
            .collect()
    }

    pub fn are_changed(&self) -> bool {
        self.held.values().any(Held::is_changed)
    }

    pub fn changed(&self) -> Vec<Reclipped> {
        self.held
            .iter()
            .filter(|(_, held)| held.is_changed())
            .map(|(file, held)| Reclipped {
                file: file.clone(),
                path: held.path.clone(),
                clip: held.now.clone(),
            })
            .collect()
    }

    pub fn held_over(&self) -> BTreeMap<String, HeldOver> {
        let mut over = BTreeMap::<String, HeldOver>::new();

        for (file, held) in &self.held {
            if let Some((folder, _)) = file.rsplit_once('/')
                && let Some(name) = name_of_a_made_clip(Path::new(file))
                && !held.is_away
                && (held.now.is_some() || held.saved.is_some())
            {
                over.entry(folder.to_owned())
                    .or_default()
                    .insert(name.to_owned(), held.now.clone());
            }
        }

        over
    }

    pub fn go_along(&mut self, moved: &Moved) {
        let moved = with_the_clips_beside(moved);

        for held in self.held.values_mut() {
            let path = path::absolute(&held.path).unwrap_or_else(|_| held.path.clone());
            let lies_in = |end: usize| moved.iter().any(|ends| path.starts_with(&ends[end]));

            if lies_in(0) {
                held.is_away = true;
            } else if lies_in(1) {
                held.is_away = false;
            }
        }
    }

    pub fn written_elsewhere(&mut self) -> (BTreeMap<String, Option<Arc<MadeClip>>>, Result<()>) {
        let mut taken_up = BTreeMap::new();
        let mut went = Ok(());

        for (file, held) in &mut self.held {
            match held.with_what_was_written_elsewhere() {
                Ok(None) => {}

                Ok(Some(becomes)) => {
                    taken_up.insert(file.clone(), becomes);
                }

                Err(error) => went = Err(error),
            }
        }

        (taken_up, went)
    }

    pub fn may_be_written(&self) -> Result<()> {
        self.held
            .values()
            .filter(|held| held.is_changed())
            .try_for_each(|held| refuses_what_wants_a_lock(&held.path))
    }

    pub fn write(&mut self) -> Result<()> {
        self.held
            .values_mut()
            .filter(|held| held.is_changed())
            .try_for_each(Held::write)
    }
}
