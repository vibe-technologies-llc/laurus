use std::{
    collections::BTreeSet,
    fs::{self, DirEntry},
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use crate::{
    error::{Error, Result},
    library::{
        Library, MOST_BYTES_OF_A_NOTE, name_of_a_portrait,
        shelf::{
            Cook, Looks, MODELS, NOTES, PANORAMAS, PICTURES, PORTRAITS, SOUNDS, SURFACES, Shelf,
            TEXTURES,
        },
        sky_in_a_note,
    },
    model::{BYTES_OF_A_NAME, Model},
    stored::UNFINISHED,
};

const A_DAY: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    CookedOtherwise,
    NamedByNothing,
    NamesNothing,
    LongUnused,
    Unreadable,
    NeverFinished,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stale {
    pub path: PathBuf,
    pub bytes: u64,
    pub why: Why,
    last_used: SystemTime,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Swept {
    pub stale: Vec<Stale>,
    pub files_kept: usize,
    pub bytes_kept: u64,
}

pub enum Named {
    Whole([u8; BYTES_OF_A_NAME]),
    Unfinished,
}

enum Is {
    Broken,
    Unfinished,
    Cooked {
        name: [u8; BYTES_OF_A_NAME],
        by: Cook,
    },
}

struct Found {
    is: Is,
    path: PathBuf,
    bytes: u64,
    last_used: SystemTime,
}

struct Judge {
    now: SystemTime,
    unused_for: Duration,
    named: BTreeSet<[u8; BYTES_OF_A_NAME]>,
    skies: BTreeSet<[u8; BYTES_OF_A_NAME]>,
    portraits: BTreeSet<[u8; BYTES_OF_A_NAME]>,
}

enum NoteSky {
    Named([u8; BYTES_OF_A_NAME]),
    FromTheFuture,
    Gone,
    Unreadable,
}

impl Why {
    pub const ALL: [Self; 6] = [
        Self::CookedOtherwise,
        Self::NamedByNothing,
        Self::NamesNothing,
        Self::LongUnused,
        Self::Unreadable,
        Self::NeverFinished,
    ];

    pub const fn said(self) -> &'static str {
        match self {
            Self::CookedOtherwise => "cooked as an older laurus did",
            Self::NamedByNothing => "textures no model names",
            Self::NamesNothing => "notes of skies no longer kept",
            Self::LongUnused => "not used for long",
            Self::Unreadable => "damaged, or of a shape nothing reads",
            Self::NeverFinished => "never written to their end",
        }
    }
}

fn name_in(hex: &str) -> Option<[u8; BYTES_OF_A_NAME]> {
    let mut name = [0; BYTES_OF_A_NAME];

    if hex.len() != BYTES_OF_A_NAME * 2 {
        return None;
    }

    for (byte, pair) in name.iter_mut().zip(hex.as_bytes().as_chunks::<2>().0) {
        let [high, low] = pair.map(|digit| match digit {
            b'0'..=b'9' => Some(digit - b'0'),
            b'a'..=b'f' => Some(digit - b'a' + 10),
            _ => None,
        });

        *byte = high? << 4 | low?;
    }

    Some(name)
}

pub fn is_of_an_unfinished_one(said: &str) -> bool {
    let is_a_number =
        |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());

    said.strip_suffix(UNFINISHED)
        .and_then(|numbers| numbers.split_once('-'))
        .is_some_and(|(process, nth)| is_a_number(process) && is_a_number(nth))
}

pub fn named_as_ours(file: &str) -> Option<Named> {
    match file.split_once('.') {
        None => name_in(file).map(Named::Whole),

        Some((name, said)) => {
            (name_in(name).is_some() && is_of_an_unfinished_one(said)).then_some(Named::Unfinished)
        }
    }
}

fn unless_gone<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(it) => Ok(Some(it)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn found_in(entry: &DirEntry, shelf: &Shelf) -> io::Result<Option<Found>> {
    let path = entry.path();
    let Some(named) = entry.file_name().to_str().and_then(named_as_ours) else {
        return Ok(None);
    };
    let Some(held) = unless_gone(entry.metadata())?.filter(fs::Metadata::is_file) else {
        return Ok(None);
    };

    let is = match named {
        Named::Unfinished => Is::Unfinished,

        Named::Whole(name) => match unless_gone(shelf.looks(&path))? {
            None | Some(Looks::Strange) => return Ok(None),
            Some(Looks::Broken) => Is::Broken,
            Some(Looks::Cooked(by)) => Is::Cooked { name, by },
        },
    };

    Ok(Some(Found {
        is,
        path,
        bytes: held.len(),
        last_used: held.modified()?,
    }))
}

fn is_a_folder_itself(path: &Path) -> Result<bool> {
    unless_gone(fs::symlink_metadata(path))
        .map(|held| held.is_some_and(|held| held.is_dir()))
        .map_err(|source| Error::Reading {
            path: path.to_owned(),
            source,
        })
}

fn textures_named_by(path: &Path) -> Result<Option<Vec<[u8; BYTES_OF_A_NAME]>>> {
    match MODELS.looked_into(path, Model::unpressed) {
        Ok(model) => Ok(Some(model.textures)),
        Err(Error::FromTheFuture { .. }) => Ok(Some(Vec::new())),

        Err(Error::Reading { source, .. }) if source.kind() == ErrorKind::NotFound => {
            Ok(Some(Vec::new()))
        }

        Err(error @ Error::Reading { .. }) => Err(error),
        Err(_) => Ok(None),
    }
}

fn sky_in_note(path: &Path) -> Result<NoteSky> {
    match NOTES.looked_into(path, sky_in_a_note) {
        Ok(sky) => Ok(NoteSky::Named(sky)),
        Err(Error::FromTheFuture { .. }) => Ok(NoteSky::FromTheFuture),

        Err(Error::Reading { source, .. }) if source.kind() == ErrorKind::NotFound => {
            Ok(NoteSky::Gone)
        }

        Err(error @ Error::Reading { .. }) => Err(error),
        Err(_) => Ok(NoteSky::Unreadable),
    }
}

impl Judge {
    fn has_been_idle_for(&self, found: &Found, long: Duration) -> bool {
        self.now
            .duration_since(found.last_used)
            .is_ok_and(|idle| idle >= long)
    }

    fn of_a_picture(&self, found: &Found) -> Option<Why> {
        match found.is {
            Is::Broken => Some(Why::Unreadable),

            Is::Unfinished => self
                .has_been_idle_for(found, A_DAY)
                .then_some(Why::NeverFinished),

            Is::Cooked {
                by: Cook::Before, ..
            } => Some(Why::CookedOtherwise),

            Is::Cooked { .. } => self
                .has_been_idle_for(found, self.unused_for.max(A_DAY))
                .then_some(Why::LongUnused),
        }
    }

    fn of_a_texture(&self, found: &Found) -> Option<Why> {
        match found.is {
            Is::Cooked { name, .. } if self.named.contains(&name) => None,

            Is::Cooked {
                by: Cook::Today, ..
            } => self
                .has_been_idle_for(found, A_DAY)
                .then_some(Why::NamedByNothing),

            _ => self.of_a_picture(found),
        }
    }

    fn of_a_model(&mut self, found: &Found) -> Result<Option<Why>> {
        let why = self.of_a_picture(found);

        if why.is_some() || matches!(found.is, Is::Unfinished) {
            return Ok(why);
        }

        let Some(textures) = textures_named_by(&found.path)? else {
            return Ok(Some(Why::Unreadable));
        };

        self.named.extend(textures);

        Ok(None)
    }

    fn of_a_panorama(&mut self, found: &Found) -> Option<Why> {
        let why = self.of_a_picture(found);

        if why.is_none()
            && let Is::Cooked { name, .. } = found.is
        {
            self.skies.insert(name);
        }

        why
    }

    fn of_a_portrait(&mut self, found: &Found) -> Option<Why> {
        let why = self.of_a_picture(found);

        if why.is_none()
            && let Is::Cooked { name, .. } = found.is
        {
            self.portraits.insert(name);
        }

        why
    }

    fn of_a_note(&self, found: &Found) -> Result<Option<Why>> {
        let why = self.of_a_picture(found);

        if why.is_some() || matches!(found.is, Is::Unfinished) {
            return Ok(why);
        }

        if found.bytes > MOST_BYTES_OF_A_NOTE {
            return Ok(Some(Why::Unreadable));
        }

        match sky_in_note(&found.path)? {
            NoteSky::Named(sky) => {
                let kept =
                    self.skies.contains(&sky) || self.portraits.contains(&name_of_a_portrait(&sky));

                Ok((!kept).then_some(Why::NamesNothing))
            }

            NoteSky::FromTheFuture | NoteSky::Gone => Ok(None),
            NoteSky::Unreadable => Ok(Some(Why::Unreadable)),
        }
    }
}

impl Swept {
    pub fn bytes(&self) -> u64 {
        self.stale.iter().map(|stale| stale.bytes).sum()
    }

    fn judged(&mut self, found: Found, why: Option<Why>) {
        let Found {
            path,
            bytes,
            last_used,
            ..
        } = found;

        match why {
            Some(why) => self.stale.push(Stale {
                path,
                bytes,
                why,
                last_used,
            }),

            None => {
                self.files_kept += 1;
                self.bytes_kept += bytes;
            }
        }
    }
}

impl Library {
    fn found_on(&self, shelf: &Shelf) -> Result<Vec<Found>> {
        let folder = self.folder.join(shelf.folder);
        let reading = |path: PathBuf| |source| Error::Reading { path, source };

        if !is_a_folder_itself(&folder)? {
            return Ok(Vec::new());
        }

        let mut all = Vec::new();

        for entry in fs::read_dir(&folder).map_err(reading(folder.clone()))? {
            let entry = entry.map_err(reading(folder.clone()))?;

            all.extend(found_in(&entry, shelf).map_err(reading(entry.path()))?);
        }

        all.sort_by(|one, other| one.path.cmp(&other.path));

        Ok(all)
    }

    fn is_one(&self) -> Result<bool> {
        if !is_a_folder_itself(&self.folder)? {
            return Ok(false);
        }

        for shelf in [
            &MODELS, &TEXTURES, &PICTURES, &PANORAMAS, &PORTRAITS, &SURFACES, &SOUNDS, &NOTES,
        ] {
            if is_a_folder_itself(&self.folder.join(shelf.folder))? {
                return Ok(true);
            }
        }

        Ok(false)
    }

    pub fn stale(&self, unused_for: Duration) -> Result<Swept> {
        if !self.is_one()? {
            return Err(Error::NotALibrary {
                path: self.folder.clone(),
            });
        }

        let mut judge = Judge {
            now: SystemTime::now(),
            unused_for,
            named: BTreeSet::new(),
            skies: BTreeSet::new(),
            portraits: BTreeSet::new(),
        };
        let mut swept = Swept::default();

        for found in self.found_on(&MODELS)? {
            let why = judge.of_a_model(&found)?;

            swept.judged(found, why);
        }

        for found in self.found_on(&PANORAMAS)? {
            let why = judge.of_a_panorama(&found);

            swept.judged(found, why);
        }

        for found in self.found_on(&PORTRAITS)? {
            let why = judge.of_a_portrait(&found);

            swept.judged(found, why);
        }

        for found in self.found_on(&TEXTURES)? {
            let why = judge.of_a_texture(&found);

            swept.judged(found, why);
        }

        for shelf in [&PICTURES, &SURFACES, &SOUNDS] {
            for found in self.found_on(shelf)? {
                let why = judge.of_a_picture(&found);

                swept.judged(found, why);
            }
        }

        for found in self.found_on(&NOTES)? {
            let why = judge.of_a_note(&found)?;

            swept.judged(found, why);
        }

        Ok(swept)
    }

    fn frees(stale: &Stale) -> Result<bool> {
        let removing = |source| Error::Removing {
            path: stale.path.clone(),
            source,
        };
        let held = unless_gone(fs::symlink_metadata(&stale.path)).map_err(removing)?;

        let is_as_it_was_found = held.is_some_and(|held| {
            held.is_file() && held.modified().is_ok_and(|used| used == stale.last_used)
        });

        if !is_as_it_was_found {
            return Ok(false);
        }

        unless_gone(fs::remove_file(&stale.path))
            .map(|gone| gone.is_some())
            .map_err(removing)
    }

    pub fn swept(&self, unused_for: Duration) -> Result<Swept> {
        let models = self.folder.join(MODELS.folder);
        let panoramas = self.folder.join(PANORAMAS.folder);
        let portraits = self.folder.join(PORTRAITS.folder);
        let mut gone = Vec::new();

        for stale in self.stale(unused_for)?.stale {
            let first = stale.path.starts_with(&models)
                || stale.path.starts_with(&panoramas)
                || stale.path.starts_with(&portraits);

            if first && Self::frees(&stale)? {
                gone.push(stale);
            }
        }

        let after_the_first = self.stale(unused_for)?;
        let mut left = Swept {
            stale: gone,
            ..after_the_first
        };

        for stale in after_the_first.stale {
            if Self::frees(&stale)? {
                left.stale.push(stale);
            } else {
                left.files_kept += 1;
                left.bytes_kept += stale.bytes;
            }
        }

        Ok(left)
    }
}
