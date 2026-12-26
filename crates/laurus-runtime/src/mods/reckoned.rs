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

use super::{
    AmissOver, CheckedOver, FoundOver, Named, Note, PlayedMod,
    fits::{GameIs, LeftOut, Row, left_out_by_what_they_say},
    found,
};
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

enum Source {
    Pack(Pack),
    Folder(PathBuf),
}

struct Opened {
    named: Named,
    path: PathBuf,
    source: Source,
    without: BTreeSet<String>,
    notes: Vec<Note>,
    brought: BTreeMap<String, BTreeSet<Id>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MetFile {
    Target,
    Changes,
}

impl Source {
    fn names(&self) -> Vec<String> {
        match self {
            Self::Pack(pack) => pack.names().map(str::to_owned).collect(),
            Self::Folder(folder) => files::names_of_its_own(folder).into_iter().collect(),
        }
    }

    fn bytes_of(&self, file: &str) -> Option<u64> {
        match self {
            Self::Pack(pack) => pack.bytes_of(file),
            Self::Folder(folder) => fs::metadata(folder.join(file))
                .ok()
                .filter(fs::Metadata::is_file)
                .map(|about| about.len()),
        }
    }

    fn read_to_string(&self, file: &str) -> io::Result<String> {
        match self {
            Self::Pack(pack) => {
                let mut text = String::new();

                pack.file(file)?.read_to_string(&mut text)?;

                Ok(text)
            }

            Self::Folder(folder) => fs::read_to_string(folder.join(file)),
        }
    }

    fn read_bytes(&self, file: &str) -> io::Result<Vec<u8>> {
        match self {
            Self::Pack(pack) => {
                let mut bytes = Vec::new();

                pack.file(file)?.read_to_end(&mut bytes)?;

                Ok(bytes)
            }

            Self::Folder(folder) => fs::read(folder.join(file)),
        }
    }

    fn digests_of(&self, file: &str) -> Option<Vec<[u8; 32]>> {
        match self {
            Self::Pack(pack) => pack.digests_of(file),
            Self::Folder(_) => None,
        }
    }

    fn digest_of_all(&self) -> Option<[u8; 32]> {
        match self {
            Self::Pack(pack) => pack.digest_of_all(is_played_by),
            Self::Folder(_) => None,
        }
    }
}

fn holds_the_same(one: &Source, other: &Source, file: &str) -> bool {
    if let (Some(these), Some(those)) = (one.digests_of(file), other.digests_of(file)) {
        return these == those;
    }

    let Some(bytes) = one.bytes_of(file) else {
        return false;
    };

    if other.bytes_of(file) != Some(bytes) || bytes > MOST_BYTES_CHANGED {
        return false;
    }

    matches!(
        (one.read_bytes(file), other.read_bytes(file)),
        (Ok(these), Ok(those)) if these == those
    )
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
    fn from_source(named: Named, path: PathBuf, source: Source) -> Self {
        let without: BTreeSet<String> = source
            .names()
            .into_iter()
            .filter(|name| name == MANIFEST || Note::of_what_is_not_let_in(name).is_some())
            .collect();
        let notes: BTreeSet<Note> = without
            .iter()
            .filter_map(|name| Note::of_what_is_not_let_in(name))
            .collect();

        Self {
            named,
            path,
            source,
            without,
            notes: notes.into_iter().collect(),
            brought: BTreeMap::new(),
        }
    }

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

        Some(Self::from_source(named, path, Source::Pack(pack)))
    }

    fn from_path(named: Named, path: PathBuf) -> Option<Self> {
        if path.is_dir() {
            Some(Self::from_source(named, path.clone(), Source::Folder(path)))
        } else {
            Self::of((named, path))
        }
    }

    fn notes(&mut self, note: Note) {
        if self.notes.len() < MOST_NOTES {
            self.notes.push(note);
        }
    }

    fn whole_files(&self) -> Vec<String> {
        self.source
            .names()
            .into_iter()
            .filter(|name| !self.without.contains(name) && altered_by(name).is_none())
            .collect()
    }

    fn changes(&self) -> Vec<(String, String)> {
        self.source
            .names()
            .into_iter()
            .filter_map(|name| {
                let target = altered_by(&name)?;

                Some((name, target))
            })
            .take(MOST_FILES_CHANGED)
            .collect()
    }

    fn alters(&self, file: &str) -> Result<Alters, Note> {
        let unread = || Note::ChangesUnread {
            file: file.to_owned(),
        };
        let bytes = self.source.bytes_of(file).unwrap_or(u64::MAX);

        if bytes > MOST_BYTES_OF_CHANGES {
            return Err(unread());
        }

        let text = self.source.read_to_string(file).map_err(|error| {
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

fn base_from_source(source: &Source, file: &str, registry: &Registry) -> Result<Altered, Note> {
    let not_changed = || Note::CannotBeChanged {
        file: file.to_owned(),
    };
    let bytes = source.bytes_of(file).ok_or_else(not_changed)?;

    if bytes > MOST_BYTES_CHANGED {
        return Err(not_changed());
    }

    let text = source.read_to_string(file).map_err(|_| not_changed())?;

    Altered::read(&text, registry).map_err(|error| {
        tracing::debug!(
            error = &error as &dyn std::error::Error,
            file,
            "a mod changes a file that cannot be changed"
        );

        not_changed()
    })
}

fn entities_beneath(root: &Path, file: &str, registry: &Registry) -> Option<BTreeSet<Id>> {
    Some(base_of(root, file, registry).ok()?.entities())
}

fn compares_whole_files(
    opened: &mut [Opened],
    root: &Path,
    registry: &Registry,
    tracks_brought: bool,
) -> BTreeMap<String, usize> {
    let mut whole: BTreeMap<String, usize> = BTreeMap::new();

    for at in 0..opened.len() {
        for file in opened[at].whole_files() {
            let earlier = whole
                .get(&file)
                .copied()
                .filter(|&before| {
                    !is_cooked(&file)
                        && !holds_the_same(&opened[before].source, &opened[at].source, &file)
                })
                .map(|before| opened[before].named.name.clone());

            if let Some(other) = earlier {
                opened[at].notes(Note::AlsoBroughtBy {
                    file: file.clone(),
                    other,
                });
            }

            if tracks_brought
                && file.ends_with(WRITTEN)
                && !is_cooked(&file)
                && let Some(beneath) = entities_beneath(root, &file, registry)
                && let Some(says) = says_of(&opened[at].source, &file, registry)
            {
                let brings: BTreeSet<Id> = says.difference(&beneath).cloned().collect();

                if !brings.is_empty() {
                    opened[at].brought.insert(file.clone(), brings);
                }
            }

            whole.insert(file, at);
        }
    }

    whole
}

fn says_of(source: &Source, file: &str, registry: &Registry) -> Option<BTreeSet<Id>> {
    source
        .bytes_of(file)
        .filter(|bytes| *bytes <= MOST_BYTES_CHANGED)?;

    let text = source.read_to_string(file).ok()?;

    Some(Altered::read(&text, registry).ok()?.entities())
}

fn applies_changes(
    opened: &mut [Opened],
    base: impl Fn(&[Opened], &str) -> Result<Altered, Note>,
    registry: &Registry,
    met_file: MetFile,
) -> (BTreeMap<String, Altered>, usize) {
    let mut altered: BTreeMap<String, Altered> = BTreeMap::new();
    let mut files = 0;

    for at in 0..opened.len() {
        let changes = opened[at].changes();

        files += changes.len();

        for (changes, file) in changes {
            if is_not_changed(&file) {
                opened[at].notes(Note::CannotBeChanged { file });

                continue;
            }

            let read = opened[at].alters(&changes).and_then(|alters| {
                if !altered.contains_key(&file) {
                    altered.insert(file.clone(), base(opened, &file)?);
                }

                Ok(alters)
            });

            let alters = match read {
                Ok(alters) => alters,

                Err(note) => {
                    opened[at].notes(note);

                    continue;
                }
            };

            let named = opened[at].named.name.clone();
            let met_named = match met_file {
                MetFile::Target => file.clone(),
                MetFile::Changes => changes,
            };

            if let Some(altered) = altered.get_mut(&file) {
                for met in altered.is_altered_by(&alters, &named, registry) {
                    opened[at].notes(Note::Met {
                        file: met_named.clone(),
                        met,
                    });
                }
            }
        }
    }

    (altered, files)
}

fn made_of_changes(
    opened: &mut [Opened],
    root: &Path,
    registry: &Registry,
) -> BTreeMap<String, Vec<u8>> {
    let (altered, _) = applies_changes(
        opened,
        |_, file| base_of(root, file, registry),
        registry,
        MetFile::Target,
    );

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
    compares_whole_files(&mut opened, root, registry, true);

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
            digest: one.source.digest_of_all(),
            named: one.named,
            notes: one.notes,
            brought: one.brought,
        })
        .collect()
}

pub(super) fn checked(
    mods: &[PathBuf],
    game: &GameIs,
    root: &Path,
    registry: &Registry,
) -> CheckedOver {
    let mut rows: Vec<Row> = mods
        .iter()
        .map(|path| Row {
            found: found::at(path),
            is_on: true,
            left_out: None,
        })
        .collect();

    left_out_by_what_they_say(&mut rows, game, false);

    let mut opened = Vec::new();
    let mut slot_of: Vec<Option<usize>> = Vec::with_capacity(rows.len());

    for row in &mut rows {
        if !row.is_played() {
            slot_of.push(None);

            continue;
        }

        match Opened::from_path(row.found.named.clone(), row.found.pack.clone()) {
            Some(one) => {
                slot_of.push(Some(opened.len()));
                opened.push(one);
            }

            None => {
                row.left_out = Some(LeftOut::Unreadable);
                slot_of.push(None);
            }
        }
    }

    let whole = compares_whole_files(&mut opened, root, registry, false);
    let (_, files) = applies_changes(
        &mut opened,
        |opened, file| match whole.get(file).copied() {
            Some(at) => base_from_source(&opened[at].source, file, registry),
            None => base_of(root, file, registry),
        },
        registry,
        MetFile::Changes,
    );

    let mut findings = Vec::new();

    for (row, slot) in rows.into_iter().zip(slot_of) {
        if let Some(why) = row.left_out {
            findings.push(FoundOver {
                mod_name: row.found.named.name,
                is: AmissOver::LeftOut(why),
            });
        } else if let Some(slot) = slot {
            for note in &opened[slot].notes {
                findings.push(FoundOver {
                    mod_name: opened[slot].named.name.clone(),
                    is: AmissOver::Note(note.clone()),
                });
            }
        }
    }

    CheckedOver { files, findings }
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
