mod keeper;

use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

use bevy_ecs::{resource::Resource, world::World};
use laurus_scene::{Known, Step, headed, undated};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb};
use toml::{Table, Value};

use self::keeper::Keeper;
use crate::{
    course::weighed,
    error::{Error, Result},
    game::{Game, Taped},
    net::Net,
    project::Opened,
    saves::{DEEPEST_SAID, game_named, said_in, table_of},
    settings,
    stage::Folders,
};

const KIND: &str = "record";
const FILE: &str = "_record.toml";
const RECORDED: &str = "recorded";
const STEPS: &[Step] = &[];
const MOST_NAMES: usize = 1024;
const MOST_BYTES_RECORDED: usize = 64 << 10;
const WHILE_ONE_IS_TOLD_FOR_ANOTHER: usize = 2;

pub(crate) type Contents = BTreeMap<String, Said>;

#[derive(Clone, Debug, Default, Resource)]
pub struct Record {
    holds: Arc<Contents>,
    began: Arc<Contents>,
    kept_by: Option<Arc<Keeper>>,
    ones_own: Option<Box<Self>>,
}

impl PartialEq for Record {
    fn eq(&self, other: &Self) -> bool {
        self.holds == other.holds
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unrecordable {
    NoTable,
    TooMuch,
}

pub(crate) fn recorded_written(contents: &Contents) -> Table {
    table_of(contents, &|_| None)
}

fn read_in(table: &Table) -> Contents {
    said_in(table, &Known::default(), DEEPEST_SAID)
}

fn told_in(text: &str) -> std::result::Result<Contents, Unrecordable> {
    text.parse::<Table>()
        .map(|table| read_in(&table))
        .map_err(|_| Unrecordable::NoTable)
}

fn is_read_again(name: &str, what: &Said) -> bool {
    let one = Contents::from([(name.to_owned(), what.clone())]);

    told_in(&recorded_written(&one).to_string()) == Ok(one)
}

fn is_within_bounds(contents: &Contents, times: usize) -> bool {
    let weight: Option<usize> = contents
        .iter()
        .map(|(name, said)| weighed(name, said).ok())
        .sum();

    contents.len() <= times * MOST_NAMES
        && weight.is_some_and(|weight| weight <= times * MOST_BYTES_RECORDED)
}

fn path_for(scene: &Path, project: Option<&Opened>, saves: &Path) -> PathBuf {
    saves.join(game_named(scene, project)).join(FILE)
}

pub(crate) fn text_of(contents: &Contents) -> String {
    let table = Table::from_iter([(RECORDED.to_owned(), recorded_written(contents).into())]);

    format!("{}\n{table}", headed(KIND, STEPS))
}

fn understood(text: &str) -> laurus_scene::Result<Contents> {
    let Some(Value::Table(recorded)) = undated(text, KIND, STEPS)?.remove(RECORDED) else {
        return Err(laurus_scene::Error::NotOfItsKind { kind: KIND });
    };

    let mut contents = read_in(&recorded);

    contents.retain(|_, said| *said != Said::Nothing);

    for name in recorded.keys().filter(|name| !contents.contains_key(*name)) {
        tracing::warn!(name, "what is recorded makes no sense and is left out");
    }

    Ok(contents)
}

pub(crate) fn read(path: &Path) -> Result<Contents> {
    let text = match settings::read(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Contents::new()),

        Err(source) => {
            return Err(Error::ReadingARecord {
                path: path.to_owned(),
                source,
            });
        }
    };
    let contents = understood(&text).map_err(|source| Error::Record {
        path: path.to_owned(),
        source,
    })?;

    is_within_bounds(&contents, 1)
        .then_some(contents)
        .ok_or_else(|| Error::RecordTooLarge {
            path: path.to_owned(),
        })
}

impl Record {
    pub fn of_the_game_of(scene: &Path, project: Option<&Opened>, saves: &Path) -> Self {
        let path = path_for(scene, project, saves);

        match read(&path) {
            Ok(contents) => {
                let holds = Arc::new(contents);

                Self {
                    began: Arc::clone(&holds),
                    holds,
                    kept_by: Some(Arc::new(Keeper::at(path))),
                    ones_own: None,
                }
            }

            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "what the game recorded before is left as it is, and what it records now is not kept"
                );

                Self::default()
            }
        }
    }

    pub fn of(&self, name: &str) -> Option<&Said> {
        self.holds.get(name)
    }

    fn is_kept(&self) -> bool {
        self.kept_by.is_some()
            || self
                .ones_own
                .as_ref()
                .is_some_and(|ones_own| ones_own.kept_by.is_some())
    }

    pub fn waits_until_written(&self) {
        if let Some(keeper) = &self.kept_by {
            keeper.waits_until_written();
        }
    }

    pub(crate) const fn holds(&self) -> &Arc<Contents> {
        &self.holds
    }

    pub(crate) fn begins(&mut self) {
        self.began = Arc::clone(&self.holds);
    }

    pub(crate) fn as_it_began(&self) -> Self {
        Self {
            holds: Arc::clone(&self.began),
            began: Arc::clone(&self.began),
            kept_by: None,
            ones_own: None,
        }
    }

    pub(crate) fn is_kept_no_more(&mut self) {
        self.kept_by = None;
    }

    pub(crate) fn is_the_hosts(&mut self) {
        let ones_own = self
            .ones_own
            .take()
            .or_else(|| self.is_kept().then(|| Box::new(self.clone())));

        *self = Self {
            ones_own,
            ..Self::default()
        };
    }

    pub(crate) fn is_ones_own_again(&mut self) {
        if let Some(ones_own) = self.ones_own.take() {
            *self = *ones_own;
        }
    }

    pub(crate) fn is_told(&mut self, bytes: &[u8]) -> std::result::Result<(), Unrecordable> {
        let text = str::from_utf8(bytes).map_err(|_| Unrecordable::NoTable)?;
        let mut contents = Contents::clone(&self.holds);

        for (name, said) in told_in(text)? {
            if said == Said::Nothing {
                contents.remove(&name);
            } else {
                contents.insert(name, said);
            }
        }

        if !is_within_bounds(&contents, WHILE_ONE_IS_TOLD_FOR_ANOTHER) {
            return Err(Unrecordable::TooMuch);
        }

        self.holds = Arc::new(contents);

        Ok(())
    }

    fn takes(&mut self, name: &str, what: &Said) -> std::result::Result<(), Refusal> {
        if self.of(name) == Some(what) || (*what == Said::Nothing && self.of(name).is_none()) {
            return Ok(());
        }

        let mut contents = Contents::clone(&self.holds);

        if *what == Said::Nothing {
            contents.remove(name);
        } else {
            let mut weight = weighed(name, what)?;

            for (other, said) in contents.iter().filter(|(other, _)| *other != name) {
                weight += weighed(other, said)?;
            }

            if weight > MOST_BYTES_RECORDED {
                return Err(Refusal::TooMany {
                    what: "bytes are recorded",
                    most: MOST_BYTES_RECORDED,
                });
            }

            if !is_read_again(name, what) {
                return Err(Refusal::NotToBeRecorded);
            }

            contents.insert(name.to_owned(), what.clone());

            if contents.len() > MOST_NAMES {
                return Err(Refusal::TooMany {
                    what: "names are recorded",
                    most: MOST_NAMES,
                });
            }
        }

        self.holds = Arc::new(contents);

        if let Some(keeper) = &self.kept_by {
            keeper.takes(Arc::clone(&self.holds));
        }

        Ok(())
    }
}

impl Game {
    pub fn keeps_the_record_of_this_person(&mut self, scene: &Path, folders: &Folders) {
        let is_carried_on = self.world.resource::<Record>().is_kept();
        let is_the_hosts = self.world.get_resource::<Net>().is_some_and(Net::joins);

        if is_carried_on || is_the_hosts {
            return;
        }

        let project = Opened::around(scene);

        self.world.insert_resource(Record::of_the_game_of(
            scene,
            project.as_ref(),
            &folders.saves,
        ));
    }

    pub fn has_the_record_of(&mut self, before: &Self) {
        self.world
            .insert_resource(before.world.resource::<Record>().clone());
    }

    pub fn has_the_record_of_a_tape(&mut self, tape: &[Taped]) {
        if let Some(record) = tape.iter().find_map(|taped| taped.record.clone()) {
            self.world.insert_resource(record);
        }
    }
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "record",
        takes: &[("name", Takes::Text), ("what", Takes::Anything)],
        gives: Gives::Nothing,
        refuses: &[
            Refuses::OfItsSceneAlone,
            Refuses::TooMany,
            Refuses::NotToBeRecorded,
        ],
        says: "Keeps something under a name from one run of the game to the next, apart from every save, or with () forgets it; where the game is another's, only the host records.",
        example: "if recorded(\"best\") == () || 41.5 < recorded(\"best\") {\n    record(\"best\", 41.5);\n}",
        does: record,
    },
    Verb {
        name: "recorded",
        takes: &[("name", Takes::Text)],
        gives: Gives::Anything,
        refuses: &[],
        says: "What was recorded under the name in this run of the game or one before it, or ().",
        example: "let best = recorded(\"best\");",
        does: |world, call| {
            let record = world.resource::<Record>();

            Ok(record.of(call.text(0)?).cloned().unwrap_or_default())
        },
    },
];

fn record(world: &mut World, call: &Call<'_>) -> std::result::Result<Said, Refusal> {
    let (name, what) = (call.text(0)?, call.said(1));

    if world.get_resource::<Net>().is_some_and(Net::joins) {
        return Ok(Said::Nothing);
    }

    world.resource_mut::<Record>().takes(name, what)?;

    Ok(Said::Nothing)
}

#[cfg(test)]
mod tests;
