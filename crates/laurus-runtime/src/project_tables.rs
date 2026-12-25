#[cfg(test)]
mod tests;

use std::{
    collections::BTreeMap,
    io,
    path::Path,
    sync::{Arc, mpsc::Receiver},
};

use bevy_ecs::{resource::Resource, world::World};
use laurus_asset::files;
use laurus_script::{
    Call, DEEPEST_VALUE, Gives, LONGEST_TEXT, MOST_IN_A_LIST, MOST_IN_A_TABLE, Refusal, Refuses,
    Said, Takes, Verb,
};
use parking_lot::Mutex;
use toml::{Table, Value};

use crate::{
    error::Error,
    net::files::{FilesPlayed, Holds},
    roots::Roots,
    watch::{Eye, Watcher},
};

pub const MOST_BYTES_OF_A_TABLE_FILE: u64 = 1 << 18;
const MOST_TABLES_KEPT: usize = 1024;
const KIND_KEY: &str = "laurus";
const KIND: &str = "table";
const VERSION_KEY: &str = "version";
const VALUES_IN_LISTS: &str = "values in its lists";
const VALUES_IN_TABLES: &str = "values in its tables";
const BYTES_OF_TEXT: &str = "bytes of text";
const DEEP: &str = "values one within another";

#[derive(Clone, Debug, thiserror::Error)]
pub enum TableFault {
    #[error("there is no such file")]
    Missing,
    #[error("it is not within the folders of the game")]
    Outside,
    #[error("it cannot be read")]
    Unread {
        #[source]
        source: Arc<io::Error>,
    },
    #[error("it is {bytes} bytes long, and {most} are taken")]
    TooLarge { bytes: u64, most: u64 },
    #[error("it is not TOML")]
    NotToml {
        #[source]
        source: Box<toml::de::Error>,
    },
    #[error("{key} is a date, which a script cannot hold")]
    Dated { key: String },
    #[error("{key} is no number")]
    NotFinite { key: String },
    #[error("it has more than {most} {what}")]
    PastABound { what: &'static str, most: usize },
}

type Kept = std::result::Result<Arc<Said>, TableFault>;

#[derive(Default, Resource)]
pub struct ProjectTables {
    within: Option<Within>,
    kept: BTreeMap<String, Kept>,
}

struct Within {
    roots: Roots,
    eye: Eye,
    written_again: Mutex<Receiver<String>>,
}

#[derive(Default)]
struct Measured {
    listed: usize,
    entered: usize,
    text: usize,
}

fn within_bound(held: usize, most: usize, what: &'static str) -> Result<(), TableFault> {
    if held > most {
        Err(TableFault::PastABound { what, most })
    } else {
        Ok(())
    }
}

fn named_under(key: &str, name: &str) -> String {
    if key.is_empty() {
        name.to_owned()
    } else {
        format!("{key}.{name}")
    }
}

impl Measured {
    fn said(&mut self, value: Value, key: &str, deep: usize) -> Result<Said, TableFault> {
        let deeper = deep.checked_sub(1).ok_or(TableFault::PastABound {
            what: DEEP,
            most: DEEPEST_VALUE,
        })?;

        Ok(match value {
            Value::Integer(count) => Said::Count(count),
            Value::Boolean(flag) => Said::Flag(flag),
            Value::Float(number) if number.is_finite() => Said::Number(number),

            Value::Float(_) => {
                return Err(TableFault::NotFinite {
                    key: key.to_owned(),
                });
            }

            Value::Datetime(_) => {
                return Err(TableFault::Dated {
                    key: key.to_owned(),
                });
            }

            Value::String(text) => {
                self.text += text.len();
                within_bound(self.text, LONGEST_TEXT, BYTES_OF_TEXT)?;

                Said::Text(text)
            }

            Value::Array(list) => {
                self.listed += list.len();
                within_bound(self.listed, MOST_IN_A_LIST, VALUES_IN_LISTS)?;

                Said::List(
                    list.into_iter()
                        .enumerate()
                        .map(|(at, value)| {
                            self.said(value, &named_under(key, &at.to_string()), deeper)
                        })
                        .collect::<Result<_, _>>()?,
                )
            }

            Value::Table(table) => Said::Table(self.entries(table, key, deeper)?),
        })
    }

    fn entries(
        &mut self,
        table: Table,
        key: &str,
        deeper: usize,
    ) -> Result<BTreeMap<String, Said>, TableFault> {
        self.entered += table.len();
        within_bound(self.entered, MOST_IN_A_TABLE, VALUES_IN_TABLES)?;

        table
            .into_iter()
            .map(|(name, value)| {
                let said = self.said(value, &named_under(key, &name), deeper)?;

                Ok((name, said))
            })
            .collect()
    }
}

pub(crate) fn table_in(text: &str) -> Result<Said, TableFault> {
    let mut table: Table = text.parse().map_err(|source| TableFault::NotToml {
        source: Box::new(source),
    })?;

    if table.get(KIND_KEY).and_then(Value::as_str) == Some(KIND) {
        table.remove(KIND_KEY);
        table.remove(VERSION_KEY);
    }

    Measured::default()
        .entries(table, "", DEEPEST_VALUE - 1)
        .map(Said::Table)
}

fn text_at(path: &Path) -> Result<String, TableFault> {
    let unread = |source| TableFault::Unread {
        source: Arc::new(source),
    };

    let bytes = files::bytes_of(path).map_err(unread)?;

    if bytes > MOST_BYTES_OF_A_TABLE_FILE {
        return Err(TableFault::TooLarge {
            bytes,
            most: MOST_BYTES_OF_A_TABLE_FILE,
        });
    }

    files::read_to_string(path).map_err(unread)
}

pub(crate) fn table_at(path: &Path) -> Result<Said, TableFault> {
    table_in(&text_at(path)?)
}

impl Within {
    fn read(&self, file: &str, played: Option<&FilesPlayed>) -> Kept {
        let path = self.roots.found(file).map_err(|error| match error {
            Error::OutsideItsFolders { .. } => TableFault::Outside,
            _ => TableFault::Missing,
        })?;
        let text = text_at(&path)?;

        if let Some(played) = played {
            played.holds(file, Holds::ATable, &text);
        }

        table_in(&text).map(Arc::new)
    }
}

fn says_what_is_wrong(file: &str, fault: &TableFault) {
    tracing::error!(
        error = fault as &dyn std::error::Error,
        file,
        "a table is not taken"
    );
}

impl TableFault {
    fn refusal(&self, file: &str) -> Refusal {
        let file = file.to_owned();

        match self {
            Self::Missing => Refusal::NoSuchTable { file },
            Self::Outside => Refusal::TableOutside { file },
            Self::Unread { .. } => Refusal::UnreadTable { file },

            Self::TooLarge { most, .. } => Refusal::TableTooLarge { file, most: *most },

            Self::NotToml { .. } => Refusal::TableNotToml { file },

            Self::Dated { key } => Refusal::TableHoldsADate {
                file,
                key: key.clone(),
            },

            Self::NotFinite { key } => Refusal::TableHoldsNoNumber {
                file,
                key: key.clone(),
            },

            Self::PastABound { what, most } => Refusal::TableHoldsTooMuch {
                file,
                what,
                most: *most,
            },
        }
    }
}

impl ProjectTables {
    pub fn within(roots: Roots, watcher: &Watcher) -> Self {
        let (eye, written_again) = watcher.eye();

        Self {
            within: Some(Within {
                roots,
                eye,
                written_again: Mutex::new(written_again),
            }),
            kept: BTreeMap::new(),
        }
    }

    fn follows_its_files(&mut self, played: Option<&FilesPlayed>) {
        let Some(within) = &self.within else {
            return;
        };
        let written_again: Vec<String> = within.written_again.lock().try_iter().collect();

        for file in written_again {
            let Some(before) = self.kept.get_mut(&file) else {
                continue;
            };

            match within.read(&file, played) {
                Err(fault) if before.is_ok() => {
                    says_what_is_wrong(&file, &fault);
                    tracing::warn!(file, "the table as it was before is given");
                }

                now => {
                    if let Err(fault) = &now {
                        says_what_is_wrong(&file, fault);
                    }

                    *before = now;
                }
            }
        }
    }

    fn read_and_kept(&mut self, file: &str, played: Option<&FilesPlayed>) -> Kept {
        if let Some(kept) = self.kept.get(file) {
            return kept.clone();
        }

        let Some(within) = &self.within else {
            return Err(TableFault::Missing);
        };
        let has_room = self.kept.len() < MOST_TABLES_KEPT;

        if has_room {
            within.eye.on(file);
        }

        let read = within.read(file, played);

        if let Err(fault) = &read {
            says_what_is_wrong(file, fault);
        }

        if has_room {
            self.kept.insert(file.to_owned(), read.clone());
        }

        read
    }

    pub(crate) fn brings<'a>(
        &mut self,
        files: impl IntoIterator<Item = &'a str>,
        played: Option<&FilesPlayed>,
    ) {
        for file in files {
            self.read_and_kept(file, played).ok();
        }
    }

    pub fn table(
        &mut self,
        file: &str,
        played: Option<&FilesPlayed>,
    ) -> std::result::Result<Arc<Said>, TableFault> {
        self.follows_its_files(played);
        self.read_and_kept(file, played)
    }
}

pub const VERBS: &[Verb] = &[Verb {
    name: "table_of",
    takes: &[("file", Takes::Text)],
    gives: Gives::Anything,
    refuses: &[Refuses::NoTable],
    says: "The TOML file of the project as a table of numbers, texts, flags, lists and tables, a copy to go through. It is read once and kept; a rewritten one is what the next call gives, and a script hears of the change by nothing, so ask again.",
    example: "let prices = table_of(\"prices.toml\");\n\nfor name in prices.keys() {\n    print(name);\n}",
    does: table_of,
}];

fn table_of(world: &mut World, call: &Call<'_>) -> std::result::Result<Said, Refusal> {
    let file = call.text(0)?;
    let played = world.get_resource::<FilesPlayed>().cloned();
    let mut tables = world.get_resource_or_init::<ProjectTables>();

    match tables.table(file, played.as_ref()) {
        Ok(table) => Ok(Said::clone(&table)),
        Err(fault) => Err(fault.refusal(file)),
    }
}
