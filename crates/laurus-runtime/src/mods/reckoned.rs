use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read as _},
    path::{Path, PathBuf},
};

use laurus_asset::{
    COOKED, Pack,
    files::{self, Overlaid},
};
use laurus_scene::{Altered, Alters, Id, Met, Registry, Sort, altered_by};

use super::{Named, Note, PlayedMod};
use crate::{
    error::{self, Error},
    packs::{MANIFEST, is_cooked},
    project, subtitles,
};

const MOST_BYTES_OF_CHANGES: u64 = 4 << 20;
pub(super) const MOST_BYTES_CHANGED: u64 = 16 << 20;
const MOST_BYTES_MADE: usize = 256 << 20;
const MOST_FILES_CHANGED: usize = 4096;
const MOST_NOTES: usize = 256;
const CODE: &str = ".slang";
const SURFACES: &str = "surfaces";
const TEXTURES: &str = "textures";
const PORTRAITS: &str = "portraits";
const SOUNDS: &str = "sounds";
const WORDS: &str = "words";
const WRITTEN: &str = ".toml";

struct Opened {
    named: Named,
    path: PathBuf,
    pack: Pack,
    without: BTreeSet<String>,
    notes: Vec<Note>,
    brought: BTreeMap<String, BTreeSet<Id>>,
}

struct Whole {
    mod_at: usize,
    digests: Option<Vec<[u8; 32]>>,
}

fn is_cooked_as(file: &str, shelf: &str) -> bool {
    file.strip_prefix(COOKED)
        .and_then(|rest| rest.strip_prefix('/'))
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(folder, _)| folder == shelf)
}

fn is_code_for_the_card(file: &str) -> bool {
    file.to_ascii_lowercase().ends_with(CODE) || is_cooked_as(file, SURFACES)
}

fn is_not_changed(file: &str) -> bool {
    file == project::FILE || file == MANIFEST || is_cooked(file)
}

fn is_only_seen_heard_or_read(file: &str) -> bool {
    let extension = Path::new(file)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();

    matches!(Sort::of(file), Sort::Sound | Sort::Font)
        || matches!(extension, "webm" | "mkv" | subtitles::EXTENSION)
        || file.split('/').next() == Some(WORDS)
        || [TEXTURES, PORTRAITS, SOUNDS]
            .iter()
            .any(|shelf| is_cooked_as(file, shelf))
}

pub(super) fn is_played_by(file: &str) -> bool {
    file != MANIFEST
        && file != project::FILE
        && !is_code_for_the_card(file)
        && !is_only_seen_heard_or_read(file)
}

fn overlaid(pack: &Path, without: BTreeSet<String>) -> Overlaid {
    Overlaid {
        under: PathBuf::new(),
        pack: pack.to_owned(),
        without,
    }
}

fn not_laid(errors: Vec<laurus_asset::Error>) {
    for error in errors {
        tracing::warn!(
            error = &error as &dyn std::error::Error,
            "a pack added to the game could not be read, and the game is played without it"
        );
    }
}

impl Note {
    pub fn of_what_is_not_let_in(file: &str) -> Option<Self> {
        if is_code_for_the_card(file) {
            Some(Self::BringsCodeForTheCard)
        } else {
            (file == project::FILE).then_some(Self::BringsAProject)
        }
    }
}

impl Opened {
    fn of((named, path): (Named, PathBuf)) -> Option<Self> {
        let pack = Pack::opened(&path)
            .inspect_err(|error| {
                tracing::error!(
                    error = error as &dyn std::error::Error,
                    pack = %path.display(),
                    "a mod could not be read, and the game is played without it"
                );
            })
            .ok()?;

        let without: BTreeSet<String> = pack
            .names()
            .filter(|name| *name == MANIFEST || Note::of_what_is_not_let_in(name).is_some())
            .map(str::to_owned)
            .collect();
        let notes: BTreeSet<Note> = without
            .iter()
            .filter_map(|name| Note::of_what_is_not_let_in(name))
            .collect();

        Some(Self {
            named,
            path,
            pack,
            without,
            notes: notes.into_iter().collect(),
            brought: BTreeMap::new(),
        })
    }

    fn notes(&mut self, note: Note) {
        if self.notes.len() < MOST_NOTES {
            self.notes.push(note);
        }
    }

    fn whole_files(&self) -> Vec<String> {
        self.pack
            .names()
            .filter(|name| !self.without.contains(*name) && altered_by(name).is_none())
            .map(str::to_owned)
            .collect()
    }

    fn changes(&self) -> Vec<(String, String)> {
        self.pack
            .names()
            .filter_map(|name| Some((name.to_owned(), altered_by(name)?)))
            .take(MOST_FILES_CHANGED)
            .collect()
    }

    fn alters(&self, file: &str) -> Result<Alters, Note> {
        let unread = || Note::ChangesUnread {
            file: file.to_owned(),
        };
        let bytes = self.pack.bytes_of(file).unwrap_or(u64::MAX);

        if bytes > MOST_BYTES_OF_CHANGES {
            return Err(unread());
        }

        let mut text = String::new();

        self.pack
            .file(file)
            .and_then(|mut opened| opened.read_to_string(&mut text))
            .map_err(|error| {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    file,
                    "the changes a mod makes could not be read"
                );

                unread()
            })?;

        Alters::read(&text).map_err(|error| {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                file,
                "the changes a mod makes to a file make no sense"
            );

            unread()
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReadFrom {
    TheFolderAlone,
    WhateverIsLaid,
}

fn text_changed(path: &Path, from: ReadFrom) -> io::Result<String> {
    let bytes = match from {
        ReadFrom::TheFolderAlone => fs::metadata(path)?.len(),
        ReadFrom::WhateverIsLaid => files::bytes_of(path)?,
    };

    if bytes > MOST_BYTES_CHANGED {
        return Err(io::ErrorKind::FileTooLarge.into());
    }

    match from {
        ReadFrom::TheFolderAlone => fs::read_to_string(path),
        ReadFrom::WhateverIsLaid => files::read_to_string(path),
    }
}

fn base_at(path: &Path, file: &str, from: ReadFrom, registry: &Registry) -> Result<Altered, Note> {
    let not_changed = || Note::CannotBeChanged {
        file: file.to_owned(),
    };
    let text = text_changed(path, from).map_err(|_| not_changed())?;

    Altered::read(&text, registry).map_err(|error| {
        tracing::debug!(
            error = &error as &dyn std::error::Error,
            file,
            "a mod changes a file that cannot be changed"
        );

        not_changed()
    })
}

fn base_of(root: &Path, file: &str, registry: &Registry) -> Result<Altered, Note> {
    let path = root.join(file);

    if !files::is_file(&path) {
        return Err(Note::NothingToChange {
            file: file.to_owned(),
        });
    }

    base_at(&path, file, ReadFrom::WhateverIsLaid, registry)
}

fn entities_beneath(root: &Path, file: &str, registry: &Registry) -> Option<BTreeSet<Id>> {
    Some(base_of(root, file, registry).ok()?.entities())
}

fn compares_whole_files(opened: &mut [Opened], root: &Path, registry: &Registry) {
    let mut whole: BTreeMap<String, Whole> = BTreeMap::new();

    for at in 0..opened.len() {
        for file in opened[at].whole_files() {
            let digests = opened[at].pack.digests_of(&file);
            let earlier = whole
                .get(&file)
                .filter(|earlier| earlier.digests != digests && !is_cooked(&file))
                .map(|earlier| opened[earlier.mod_at].named.name.clone());

            if let Some(other) = earlier {
                opened[at].notes(Note::AlsoBroughtBy {
                    file: file.clone(),
                    other,
                });
            }

            if file.ends_with(WRITTEN)
                && !is_cooked(&file)
                && let Some(beneath) = entities_beneath(root, &file, registry)
                && let Some(says) = says_of(&opened[at].pack, &file, registry)
            {
                let brings: BTreeSet<Id> = says.difference(&beneath).cloned().collect();

                if !brings.is_empty() {
                    opened[at].brought.insert(file.clone(), brings);
                }
            }

            whole.insert(
                file,
                Whole {
                    mod_at: at,
                    digests,
                },
            );
        }
    }
}

fn says_of(pack: &Pack, file: &str, registry: &Registry) -> Option<BTreeSet<Id>> {
    pack.bytes_of(file)
        .filter(|bytes| *bytes <= MOST_BYTES_CHANGED)?;

    let mut text = String::new();

    pack.file(file).ok()?.read_to_string(&mut text).ok()?;

    Some(Altered::read(&text, registry).ok()?.entities())
}

fn made_of_changes(
    opened: &mut [Opened],
    root: &Path,
    registry: &Registry,
) -> BTreeMap<String, Vec<u8>> {
    let mut altered: BTreeMap<String, Altered> = BTreeMap::new();

    for one in opened.iter_mut() {
        for (changes, file) in one.changes() {
            if is_not_changed(&file) {
                one.notes(Note::CannotBeChanged { file });

                continue;
            }

            let read = one.alters(&changes).and_then(|alters| {
                if !altered.contains_key(&file) {
                    altered.insert(file.clone(), base_of(root, &file, registry)?);
                }

                Ok(alters)
            });

            let alters = match read {
                Ok(alters) => alters,

                Err(note) => {
                    one.notes(note);

                    continue;
                }
            };

            if let Some(altered) = altered.get_mut(&file) {
                for met in altered.is_altered_by(&alters, &one.named.name, registry) {
                    one.notes(Note::Met {
                        file: file.clone(),
                        met,
                    });
                }
            }
        }
    }

    for (file, altered) in &altered {
        for (id, who) in altered.added() {
            if let Some(one) = opened.iter_mut().find(|one| one.named.name == *who) {
                one.brought
                    .entry(file.clone())
                    .or_default()
                    .insert(id.clone());
            }
        }
    }

    let mut left = MOST_BYTES_MADE;

    altered
        .into_iter()
        .filter_map(|(file, altered)| {
            let bytes = altered.written().into_bytes();

            left = left.checked_sub(bytes.len()).or_else(|| {
                tracing::error!(
                    file,
                    "mods change more than is let in, and this is left as it is"
                );

                None
            })?;

            Some((file, bytes))
        })
        .collect()
}

pub(super) fn laid(
    root: &Path,
    additions: &[PathBuf],
    mods: Vec<(Named, PathBuf)>,
    registry: &Registry,
) -> Vec<PlayedMod> {
    let beneath = || {
        additions
            .iter()
            .map(|pack| overlaid(pack, BTreeSet::new()))
            .collect::<Vec<_>>()
    };
    let mut opened: Vec<Opened> = mods.into_iter().filter_map(Opened::of).collect();

    not_laid(files::lay_with(root, beneath(), BTreeMap::new()));
    compares_whole_files(&mut opened, root, registry);

    let with_mods = || {
        beneath()
            .into_iter()
            .chain(
                opened
                    .iter()
                    .map(|one| overlaid(&one.path, one.without.clone())),
            )
            .collect::<Vec<_>>()
    };
    let (first, last) = (with_mods(), with_mods());

    not_laid(files::lay_with(root, first, BTreeMap::new()));

    let made = made_of_changes(&mut opened, root, registry);

    not_laid(files::lay_with(root, last, made));

    opened
        .into_iter()
        .map(|one| PlayedMod {
            digest: one.pack.digest_of_all(is_played_by),
            named: one.named,
            notes: one.notes,
            brought: one.brought,
        })
        .collect()
}

pub(super) fn alters_in(path: &Path) -> error::Result<Alters> {
    let reading = |source| Error::ReadingTheChangesOfAMod {
        path: path.to_owned(),
        source,
    };

    if files::bytes_of(path).map_err(reading)? > MOST_BYTES_OF_CHANGES {
        return Err(reading(io::ErrorKind::FileTooLarge.into()));
    }

    let text = files::read_to_string(path).map_err(reading)?;

    Alters::read(&text).map_err(|source| Error::ChangesOfAMod {
        path: path.to_owned(),
        source,
    })
}

pub(super) fn altered_in(
    folder: &Path,
    root: &Path,
    (changes, file): (&str, &str),
    registry: &Registry,
) -> Result<(Altered, Vec<Met>), Note> {
    if is_not_changed(file) {
        return Err(Note::CannotBeChanged {
            file: file.to_owned(),
        });
    }

    let alters = alters_in(&folder.join(changes)).map_err(|error| {
        tracing::debug!(
            error = &error as &dyn std::error::Error,
            "the changes a mod makes could not be read"
        );

        Note::ChangesUnread {
            file: changes.to_owned(),
        }
    })?;
    let itself = folder.join(file);

    let from = if files::folder_over_another(folder).is_some() {
        ReadFrom::TheFolderAlone
    } else {
        ReadFrom::WhateverIsLaid
    };

    let is_its_own =
        itself.is_file() || from == ReadFrom::WhateverIsLaid && files::is_file(&itself);
    let mut altered = if is_its_own {
        base_at(&itself, file, from, registry)?
    } else {
        base_of(root, file, registry)?
    };

    let met = altered.is_altered_by(&alters, "", registry);

    Ok((altered, met))
}

pub fn met_by_a_folder(
    folder: &Path,
    root: &Path,
    registry: &Registry,
) -> BTreeMap<String, Result<Vec<Met>, Note>> {
    files::names_under(folder)
        .into_iter()
        .filter_map(|name| Some((altered_by(&name)?, name)))
        .map(|(file, changes)| {
            let met = altered_in(folder, root, (&changes, &file), registry).map(|(_, met)| met);

            (changes, met)
        })
        .collect()
}
