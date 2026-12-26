use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    iter::once,
    path::{self, Path, PathBuf},
    sync::{Arc, mpsc::Receiver},
};

use bevy_ecs::{entity::Entity, resource::Resource, world::World};
use laurus_asset::files;
use laurus_core::SharedKind;
use laurus_scene::{
    BEFORE_A_NAME_OF_A_PACK, Id, Kind, Known, MOST_SHARED, Part, SharedFile, SharedValue, Value,
};
use laurus_script::{
    Allowance, Call, Deed, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_did, a_script_wrote,
};

use crate::{
    error::Error,
    packs::{PACKS, manifest_of},
    project::{FILE as PROJECT, Opened},
    roots::Roots,
    watch::{Eye, Watcher},
};

const MOST_BYTES_OF_VALUES: u64 = 1 << 20;
const MADE_FOR_A_VALUE: &str = "shared-";
const MOST_A_NUMBER: f64 = 1e9;

laurus_scene::part! {
    "sets" => Sets says "Sets a value the project shares, for every material that reads it, as long as this is there. The first by its id wins where several set one." {
        value: String = String::new(), Kind::Text, "Which of the project's values, by its name.";
        number: f64 = 0.0, Kind::number(-MOST_A_NUMBER, MOST_A_NUMBER, ""), "What it is set to, where it is a number. It is held within its range.";
        colour: [f32; 3] = [1.0; 3], Kind::Colour, "What it is set to, where it is a colour.";
        is_on: bool = false, Kind::Flag, "Whether it is on, where it is a switch.";
    },
    shown: {
        "" [
            value,
            number,
            colour,
            is_on as "On",
        ]
    }
}

#[derive(Debug, Default, PartialEq)]
struct Held {
    each: BTreeMap<String, SharedValue>,
    files: BTreeSet<PathBuf>,
}

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct SharedValues(Arc<Held>);

#[derive(Clone, Debug, Default)]
pub struct SharedNow {
    pub values: SharedValues,
    set: BTreeMap<String, Value>,
}

struct Source {
    before_its_names: String,
    named: String,
    path: PathBuf,
}

pub struct SharedValueFiles {
    roots: Roots,
    eye: Eye,
    written_again: Receiver<String>,
    drafts: BTreeMap<String, SharedFile>,
    said: BTreeMap<String, SharedFile>,
    values: SharedValues,
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "shared_value",
        takes: &[("name", Takes::Text)],
        gives: Gives::OrNothing(&Gives::Anything),
        refuses: &[],
        says: "What a value the project shares is now: a number, a vector of a colour or true and false, or () where it shares none of that name.",
        example: "let rain = shared_value(\"rain\");\n\nif rain != () {\n    print(rain);\n}",
        does: |world, call| {
            let name = call.text(0)?.to_owned();

            Ok(match SharedNow::of(world).get(&name) {
                Some(Value::Number(number)) => Said::Number(number),
                Some(Value::Three(three)) => Said::Vector(three.into()),
                Some(Value::Flag(is_on)) => Said::Flag(is_on),
                _ => Said::Nothing,
            })
        },
    },
    Verb {
        name: "set_shared_value",
        takes: &[("name", Takes::Text), ("to", Takes::Anything)],
        gives: Gives::Entity,
        refuses: &[
            Refuses::NoSuchSharedValue,
            Refuses::SharedAsAnother,
            Refuses::TooMany,
        ],
        says: "Sets a value the project shares for every material that reads it, held within its range, and gives the entity that sets it: the value is as the project has it again once that is removed.",
        example: "try {\n    set_shared_value(\"rain\", 0.8);\n} catch (refused) {\n    print(refused);\n}",
        does: set_shared_value,
    },
];

fn who_sets(world: &mut World) -> BTreeMap<String, Entity> {
    let mut found: BTreeMap<String, (bool, Option<Id>, Entity)> = BTreeMap::new();

    for (entity, sets, id) in world.query::<(Entity, &Sets, Option<&Id>)>().iter(world) {
        if sets.value.is_empty() {
            continue;
        }

        let comes = (id.is_none(), id.cloned(), entity);

        found
            .entry(sets.value.clone())
            .and_modify(|there| {
                if comes < *there {
                    there.clone_from(&comes);
                }
            })
            .or_insert(comes);
    }

    found
        .into_iter()
        .map(|(name, (.., entity))| (name, entity))
        .collect()
}

fn free_id_for(name: &str, known: &Known) -> Option<Id> {
    let words: String = name
        .chars()
        .map(|letter| {
            if letter.is_ascii_alphanumeric() {
                letter.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let like = format!("{MADE_FOR_A_VALUE}{words}");

    once(like.clone())
        .chain((2..=MOST_SHARED).map(|nth| format!("{like}-{nth}")))
        .filter_map(|named| Id::new(&named))
        .find(|id| known.entity(id).is_none())
}

fn set_shared_value(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let name = call.text(0)?.to_owned();

    let is = world
        .resource::<SharedValues>()
        .get(&name)
        .map(|shared| shared.is.clone())
        .ok_or_else(|| Refusal::NoSuchSharedValue { name: name.clone() })?;
    let to = call
        .said(1)
        .value()
        .and_then(|to| is.held(&to))
        .ok_or_else(|| Refusal::SharedAsAnother {
            name: name.clone(),
            is: is.kind(),
        })?;

    let gives = |sets: &mut Sets| match to {
        Value::Number(number) => {
            sets.number = number.clamp(-MOST_A_NUMBER, MOST_A_NUMBER);

            "number"
        }

        Value::Three(three) => {
            sets.colour = three.map(|part| part as f32);

            "colour"
        }

        _ => {
            sets.is_on = to == Value::Flag(true);

            "is_on"
        }
    };

    let there = who_sets(world).remove(&name);

    if let Some(there) = there
        && let Some(mut sets) = world.get_mut::<Sets>(there)
    {
        let field = gives(&mut sets);

        a_script_wrote(world, there, Sets::NAME, &[field]);

        return Ok(Said::Entity(there));
    }

    world.resource_mut::<Allowance>().makes(1)?;

    let id = free_id_for(&name, world.resource::<Known>());
    let mut sets = Sets {
        value: name,
        ..Sets::default()
    };

    gives(&mut sets);

    let made = world.spawn(sets).id();

    if let Some(id) = id {
        world.entity_mut(made).insert(id);
        a_script_did(world, Deed::Made(made));
    }

    Ok(Said::Entity(made))
}

impl Sets {
    fn as_a(&self, kind: SharedKind) -> Value {
        match kind {
            SharedKind::Number => Value::Number(self.number),
            SharedKind::Colour => Value::Three(self.colour.map(f64::from)),
            SharedKind::Switch => Value::Flag(self.is_on),
        }
    }
}

impl SharedValues {
    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn of(roots: &Roots) -> Self {
        SharedValueFiles::within(roots.clone(), &Watcher::default()).values
    }

    pub fn get(&self, name: &str) -> Option<&SharedValue> {
        self.0.each.get(name)
    }

    pub fn each(&self) -> impl Iterator<Item = (&str, &SharedValue)> {
        self.0
            .each
            .iter()
            .map(|(name, shared)| (name.as_str(), shared))
    }

    pub fn files(&self) -> &BTreeSet<PathBuf> {
        &self.0.files
    }

    pub fn are_of_the_same_kinds(&self, other: &Self) -> bool {
        let kinds = |values: &Self| -> Vec<(String, SharedKind)> {
            values
                .each()
                .map(|(name, shared)| (name.to_owned(), shared.is.kind()))
                .collect()
        };

        self.is(other) || kinds(self) == kinds(other)
    }
}

pub fn as_shared_in<'a>(file: &str, name: &'a str) -> Cow<'a, str> {
    let of_a_pack = file
        .strip_prefix(PACKS)
        .and_then(|file| file.strip_prefix('/'))
        .and_then(|file| file.split_once('/'));

    match of_a_pack {
        Some((pack, _)) if !name.contains(BEFORE_A_NAME_OF_A_PACK) => {
            Cow::Owned(format!("{pack}{BEFORE_A_NAME_OF_A_PACK}{name}"))
        }

        _ => Cow::Borrowed(name),
    }
}

impl SharedNow {
    pub fn of(world: &mut World) -> Self {
        let values = world
            .get_resource::<SharedValues>()
            .cloned()
            .unwrap_or_default();

        let set = who_sets(world)
            .into_iter()
            .filter_map(|(name, by)| {
                let is = &values.get(&name)?.is;
                let to = is.held(&world.get::<Sets>(by)?.as_a(is.kind()))?;

                Some((name, to))
            })
            .collect();

        Self { values, set }
    }

    pub const fn as_the_project_says(values: SharedValues) -> Self {
        Self {
            values,
            set: BTreeMap::new(),
        }
    }

    pub fn get(&self, name: &str) -> Option<Value> {
        self.set
            .get(name)
            .cloned()
            .or_else(|| Some(self.values.get(name)?.is.usual()))
    }
}

fn read_from(path: &Path) -> Result<SharedFile, Error> {
    let reading = |source| Error::ReadingSharedValues {
        path: path.to_owned(),
        source,
    };

    let bytes = files::bytes_of(path).map_err(reading)?;

    if bytes > MOST_BYTES_OF_VALUES {
        return Err(reading(std::io::ErrorKind::FileTooLarge.into()));
    }

    SharedFile::read(&files::read_to_string(path).map_err(reading)?).map_err(|source| {
        Error::SharedValues {
            path: path.to_owned(),
            source,
        }
    })
}

pub fn seen_as_shared_values(path: &Path) -> Result<(), Error> {
    read_from(path).map(drop)
}

fn its_own(folder: &Path, file: Option<&String>) -> Option<Source> {
    let file = file?;

    Some(Source {
        before_its_names: String::new(),
        named: file.clone(),
        path: folder.join(file),
    })
}

fn sources_of(opened: &Opened) -> Vec<Source> {
    let own = its_own(&opened.folder, opened.project.values.as_ref());

    let of_packs = opened.project.packs.iter().filter_map(|name| {
        let under = Opened::under_a_pack(name);
        let folder = opened.folder.join(&under);
        let file = manifest_of(&folder).ok()?.values?;

        Some(Source {
            before_its_names: format!("{name}{BEFORE_A_NAME_OF_A_PACK}"),
            named: format!("{}/{file}", under.display()),
            path: folder.join(file),
        })
    });

    own.into_iter().chain(of_packs).collect()
}

impl SharedValueFiles {
    pub fn within(roots: Roots, watcher: &Watcher) -> Self {
        let (eye, written_again) = watcher.eye();

        let mut files = Self {
            roots,
            eye,
            written_again,
            drafts: BTreeMap::new(),
            said: BTreeMap::new(),
            values: SharedValues::default(),
        };

        files.reads();
        files
    }

    pub const fn values(&self) -> &SharedValues {
        &self.values
    }

    fn sources(&self) -> Option<Vec<Source>> {
        let Some(folder) = self
            .roots
            .project()
            .and_then(|folder| path::absolute(folder).ok())
        else {
            return Some(Vec::new());
        };

        self.eye.on(folder.join(PROJECT).to_str()?);

        if !Opened::is_at(&folder) {
            let manifest = manifest_of(&folder).ok();
            let file = manifest.and_then(|manifest| manifest.values);

            return Some(its_own(&folder, file.as_ref()).into_iter().collect());
        }

        Opened::at(&folder)
            .map(|opened| sources_of(&opened))
            .inspect_err(|error| {
                tracing::error!(
                    error = error as &dyn std::error::Error,
                    "a project makes no sense, and the values it shares stay as they were"
                );
            })
            .ok()
    }

    fn reads(&mut self) {
        let Some(sources) = self.sources() else {
            return;
        };

        let mut said = BTreeMap::new();
        let mut held = Held::default();

        for Source {
            before_its_names,
            named,
            path,
        } in sources
        {
            if let Some(path) = path.to_str() {
                self.eye.on(path);
            }

            let read = match self.drafts.get(&named) {
                Some(draft) => Ok(draft.clone()),
                None => read_from(&path),
            };

            let file = read.unwrap_or_else(|error| {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "the values a project shares make no sense and stay as they were"
                );

                self.said
                    .get(&before_its_names)
                    .cloned()
                    .unwrap_or_default()
            });

            held.each.extend(
                file.values()
                    .map(|(name, shared)| (format!("{before_its_names}{name}"), shared.clone())),
            );
            held.files.insert(path);
            said.insert(before_its_names, file);
        }

        self.said = said;

        if held != *self.values.0 {
            self.values = SharedValues(Arc::new(held));
        }
    }

    pub fn drafts(&mut self, file: &str, draft: Option<SharedFile>) {
        let is_changed = match draft {
            Some(draft) if self.drafts.get(file) == Some(&draft) => false,

            Some(draft) => {
                self.drafts.insert(file.to_owned(), draft);

                true
            }

            None => self.drafts.remove(file).is_some(),
        };

        if is_changed {
            self.reads();
        }
    }

    pub fn follows_its_files(&mut self) {
        if self.written_again.try_iter().count() > 0 {
            self.reads();
        }
    }

    pub fn lends_them_to(&self, world: &mut World) {
        let has_them = world
            .get_resource::<SharedValues>()
            .is_some_and(|had| had.is(&self.values));

        if !has_them {
            world.insert_resource(self.values.clone());
        }
    }
}

#[cfg(test)]
mod tests;
