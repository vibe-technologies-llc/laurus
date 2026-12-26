use std::{
    collections::{BTreeMap, BTreeSet},
    path::{self, Path, PathBuf},
    sync::Arc,
};

use laurus_asset::{files, write_whole};
use laurus_interface::{
    Brought, Catalogue, ENGLISH, Gap, Incomplete, Language, MOST_BYTES_OF_A_CATALOGUE, Refused,
    Said, Speech, Tongue, Vocabulary, is_the_form_for_none,
};

use super::{SaidByTheProject, engine, file_of, is_a_table_of_words, read_with_its_text};
use crate::{
    error::{Error, Result},
    project::Opened,
    roots::Roots,
    settings::{languages, understood},
};

mod gathering;
mod looked;

pub use self::{
    gathering::{MovedWords, WordsGathered, WrittenByAScript, WrittenOver},
    looked::{LookedThrough, Unasked, Unlettered},
};

const EXTENSION: &str = "po";
const OF_PACKS: &str = "packs/";
const NO_SCENE: &str = "no-scene.toml";

struct Table {
    language: Language,
    path: PathBuf,
    text: String,
    words: Arc<Vocabulary>,
    is_of_a_pack: bool,
}

pub struct WordTables {
    opened: Option<Opened>,
    roots: Roots,
    folder: PathBuf,
    of: String,
    tables: Vec<Table>,
    speech: Speech,
    made_in: Language,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lacking {
    pub file: String,
    pub what: Incomplete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakenOut {
    pub language: Language,
    pub into: PathBuf,
    pub keys: usize,
    pub translated: usize,
    pub unsure: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BroughtIn {
    pub from: PathBuf,
    pub keys: BTreeMap<String, usize>,
    pub refused: Vec<(String, Refused)>,
    pub unsure: BTreeSet<String>,
}

fn tables_at(
    language: Language,
    places: impl IntoIterator<Item = PathBuf>,
    is_of_a_pack: bool,
) -> Result<Vec<Table>> {
    places
        .into_iter()
        .filter(|path| files::is_file(path))
        .map(|path| {
            let (words, text) = read_with_its_text(&path)?;

            Ok(Table {
                language,
                path,
                text,
                words: Arc::new(words),
                is_of_a_pack,
            })
        })
        .collect()
}

fn catalogue_at(path: &Path) -> Result<Catalogue> {
    let reading = |source| Error::ReadingTranslations {
        path: path.to_owned(),
        source,
    };
    let bytes = files::bytes_of(path).map_err(reading)?;

    if bytes > MOST_BYTES_OF_A_CATALOGUE as u64 {
        return Err(Error::TranslationsTooLarge {
            path: path.to_owned(),
            bytes,
        });
    }

    let text = files::read_to_string(path).map_err(reading)?;

    Catalogue::read(&text).map_err(|source| Error::Translations {
        path: path.to_owned(),
        source,
    })
}

fn is_a_catalogue(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == EXTENSION)
}

fn language_of(path: &Path) -> Result<Language> {
    path.file_stem()
        .and_then(|stem| understood(stem.to_str()?))
        .ok_or_else(|| Error::OfNoLanguage {
            path: path.to_owned(),
        })
}

fn catalogues_in(from: &Path, language: Option<Language>) -> Result<Vec<(Language, PathBuf)>> {
    if !from.is_dir() {
        let language = language.map_or_else(|| language_of(from), Ok)?;

        return Ok(vec![(language, from.to_owned())]);
    }

    let found: Vec<(Language, PathBuf)> = files::names_in(from)
        .into_iter()
        .map(|name| from.join(name))
        .filter(|path| is_a_catalogue(path))
        .map(|path| Ok((language_of(&path)?, path)))
        .collect::<Result<_>>()?;
    let asked: Vec<(Language, PathBuf)> = found
        .into_iter()
        .filter(|(of, _)| language.is_none_or(|language| language == *of))
        .collect();

    if asked.is_empty() {
        return Err(Error::NoTranslations {
            path: from.to_owned(),
        });
    }

    Ok(asked)
}

fn written(path: &Path, text: &str) -> Result<()> {
    write_whole(path, &[text.as_bytes()]).map_err(|source| Error::Asset { source })
}

impl WordTables {
    pub fn of(at: &Path) -> Result<Self> {
        let found = Self::there(at)?;

        if found.tables.is_empty() {
            return Err(Error::NoTablesOfWords { path: found.folder });
        }

        Ok(found)
    }

    pub fn there(at: &Path) -> Result<Self> {
        let (scene, project) = if Opened::is_at(at) {
            let project = Opened::at(at)?;
            let scene = project
                .first_scene()
                .unwrap_or_else(|_| project.folder.join(NO_SCENE));

            (scene, Some(project))
        } else if files::is_file(at) {
            (at.to_owned(), Opened::around(at))
        } else {
            return Err(Error::NoSuchFile {
                path: at.to_owned(),
            });
        };

        let roots = Roots::of(&scene, project.as_ref(), Path::new(""));
        let folder = project
            .as_ref()
            .map(|project| project.folder.as_path())
            .or_else(|| scene.parent())
            .unwrap_or(Path::new(""));
        let folder = path::absolute(folder).unwrap_or_else(|_| folder.to_owned());
        let said = SaidByTheProject::of(project.as_ref());

        let mut tables = Vec::new();
        let mut tongues = Vec::new();

        for language in languages() {
            let file = file_of(language);
            let of_the_packs = said
                .packs
                .iter()
                .filter_map(|pack| {
                    Some(Opened::under_a_pack(pack).join(&file).to_str()?.to_owned())
                })
                .flat_map(|within| roots.places_in_the_game_of(&within));

            let mut found = tables_at(language, roots.places_in_the_game_of(&file), false)?;

            found.extend(tables_at(language, of_the_packs, true)?);
            tongues.push(Tongue {
                language,
                of_the_game: found.iter().map(|table| Arc::clone(&table.words)).collect(),
                of_the_engine: engine::words_in(language),
            });
            tables.extend(found);
        }

        Ok(Self {
            made_in: said.made_in.unwrap_or(ENGLISH),
            speech: Speech::of(tongues, said.made_in, BTreeMap::new()),
            of: project
                .as_ref()
                .map(|project| project.project.name.clone())
                .unwrap_or_default(),
            opened: project,
            roots,
            folder,
            tables,
        })
    }

    fn named(&self, path: &Path) -> String {
        self.roots
            .named(path)
            .unwrap_or_else(|| path.display().to_string())
    }

    pub fn languages(&self) -> Vec<Language> {
        self.speech.languages_of_the_game()
    }

    fn ours(&self) -> impl Iterator<Item = &Table> {
        self.tables.iter().filter(|table| !table.is_of_a_pack)
    }

    fn keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self
            .tables
            .iter()
            .filter(|table| table.language == self.made_in)
            .flat_map(|table| Vocabulary::keys_as_they_lie(&table.text).unwrap_or_default())
            .collect();

        keys.extend(
            self.speech
                .keys_said_by_the_game()
                .into_iter()
                .map(str::to_owned),
        );

        let mut passed = BTreeSet::new();

        keys.retain(|key| passed.insert(key.clone()));

        keys
    }

    fn place_of(&self, language: Language, key: &str) -> PathBuf {
        let says_it = |of: Language| {
            self.ours()
                .find(|table| table.language == of && table.words.says(key).is_some())
        };

        says_it(language)
            .map(|table| table.path.clone())
            .or_else(|| {
                let beside = says_it(self.made_in)?.path.parent()?.parent()?;

                Some(beside.join(file_of(language)))
            })
            .unwrap_or_else(|| self.folder.join(file_of(language)))
    }

    pub fn lacking(&self) -> Vec<Lacking> {
        let wrong = self.tables.iter().flat_map(|table| {
            table.words.faults().iter().map(|fault| Lacking {
                file: self.named(&table.path),
                what: Incomplete {
                    language: table.language,
                    key: fault.key.clone(),
                    gap: Gap::Wrong(fault.wrong),
                },
            })
        });
        let gaps = self
            .speech
            .incomplete()
            .into_iter()
            .filter(|what| !matches!(what.gap, Gap::Wrong(_)))
            .map(|what| Lacking {
                file: self.named(&self.place_of(what.language, &what.key)),
                what,
            });

        wrong.chain(gaps).collect()
    }

    pub fn heard_only_elsewhere(&self) -> Vec<String> {
        let heard: BTreeSet<String> = self
            .tables
            .iter()
            .map(|table| self.named(&table.path))
            .collect();

        files::names_under(&self.folder)
            .into_iter()
            .filter(|name| is_a_table_of_words(Path::new(name)))
            .filter(|name| !name.starts_with(OF_PACKS) && !heard.contains(name))
            .collect()
    }

    pub fn taken_out(&self, into: &Path, asked: Option<Language>) -> Result<Vec<TakenOut>> {
        let taken = asked.map_or_else(|| self.languages(), |language| vec![language]);
        let keys = self.keys();
        let mut told = Vec::new();

        for language in taken {
            let path = into.join(language).with_extension(EXTENSION);
            let before = files::is_file(&path)
                .then(|| catalogue_at(&path))
                .transpose()?;
            let lost = before.as_ref().map_or(0, |before| {
                self.speech.keys_that_would_be_lost(language, before)
            });

            if lost > 0 {
                return Err(Error::TranslationsNotBroughtIn { path, keys: lost });
            }

            let catalogue = self
                .speech
                .taken_out(language, &self.of, &keys, before.as_ref());

            told.push((path, language, catalogue));
        }

        told.into_iter()
            .map(|(into, language, catalogue)| {
                written(&into, &catalogue.written())?;

                let entries: Vec<_> = catalogue
                    .entries
                    .iter()
                    .filter(|entry| !is_the_form_for_none(&entry.key))
                    .collect();

                Ok(TakenOut {
                    language,
                    into,
                    keys: entries.len(),
                    translated: entries.iter().filter(|entry| entry.is_translated()).count(),
                    unsure: entries.iter().filter(|entry| entry.is_fuzzy).count(),
                })
            })
            .collect()
    }

    pub fn brought_in(&self, from: &Path, asked: Option<Language>) -> Result<Vec<BroughtIn>> {
        let keys = self.keys();
        let mut told = Vec::new();
        let mut to_write = Vec::new();

        for (language, from) in catalogues_in(from, asked)? {
            let Brought {
                changes,
                refused,
                unsure,
            } = self.speech.brought_in(language, &catalogue_at(&from)?);
            let mut by_place: BTreeMap<PathBuf, BTreeMap<String, Said>> = BTreeMap::new();

            for (key, said) in changes {
                by_place
                    .entry(self.place_of(language, &key))
                    .or_default()
                    .insert(key, said);
            }

            let mut brought = BroughtIn {
                from,
                keys: BTreeMap::new(),
                refused,
                unsure,
            };

            for (path, changes) in by_place {
                brought.keys.insert(self.named(&path), changes.len());
                to_write.push((self.amended(&path, &changes, &keys)?, path));
            }

            told.push(brought);
        }

        for (text, path) in to_write {
            written(&path, &text)?;
        }

        Ok(told)
    }

    pub fn says(&self, (language, key): (Language, &str), says: &str) -> Result<PathBuf> {
        let path = self.place_of(language, key);
        let changes = BTreeMap::from([(key.to_owned(), Said::Plain(says.to_owned()))]);

        written(&path, &self.amended(&path, &changes, &self.keys())?)?;

        Ok(path)
    }

    fn amended(
        &self,
        path: &Path,
        changes: &BTreeMap<String, Said>,
        order: &[String],
    ) -> Result<String> {
        let begun = Vocabulary::begun();
        let text = self
            .ours()
            .find(|table| table.path == path)
            .map_or(&begun, |table| &table.text);

        Vocabulary::amended(text, changes, order).map_err(|source| Error::WordsNotWritten {
            path: path.to_owned(),
            source,
        })
    }
}

#[cfg(test)]
mod tests;
