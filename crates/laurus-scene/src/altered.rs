mod leading;

use std::collections::{BTreeMap, BTreeSet};

use toml::{Table, Value};

use crate::{
    error::{Error, Result},
    header::{headed, undated},
    id::Id,
    registry::Registry,
    value::Step,
};

const KIND: &str = "changes";
const KIND_KEY: &str = "laurus";
const VERSION_KEY: &str = "version";
const OF_VERSION: &str = "of_version";
const SCENE: &str = "scene";
const NOT_TO_BE_ALTERED: [&str; 2] = ["project", "pack"];
const VERSIONS: &str = "versions";
const ENTITIES: &str = "entities";
const ADDED: &str = "added";
const WITHOUT: &str = "without";
const GONE: &str = "gone";
const AS_PLACED: &str = "as_placed";
const FROM: &str = "from";
const PARENT: &str = "parent";
const OF_THE_ENTITY: [&str; 4] = ["name", PARENT, "order", FROM];
const CALLED_ANEW: &str = "called_anew";
const OF_A_KEY: char = '.';
const SUFFIX: &str = ".changes.toml";
const PLAIN_SUFFIX: &str = ".toml";
const DEEPEST_TABLE: usize = 32;
const MOST_TOLD: usize = 256;

const STEPS: &[Step] = &[];

type Path = Vec<String>;

#[derive(Clone, Debug, PartialEq)]
pub struct Alters {
    of_version: i64,
    says: Table,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Met {
    NotThere {
        at: String,
        taken_by: Option<String>,
    },
    ByBoth {
        at: String,
        earlier: String,
    },
    AlreadyThere {
        at: String,
    },
    MakesNoSense {
        at: String,
    },
    OfAnotherVersion {
        at: String,
        written_for: i64,
        is: i64,
    },
}

#[derive(Clone, Debug)]
pub struct Altered {
    kind: Option<String>,
    version: i64,
    says: Table,
    set_by: BTreeMap<Path, String>,
    added: BTreeMap<Id, String>,
}

struct Altering<'a> {
    file: &'a mut Altered,
    who: &'a str,
    met: Vec<Met>,
}

pub fn altered_by(file: &str) -> Option<String> {
    let of = file.strip_suffix(SUFFIX)?;
    let named = of.rsplit('/').next()?;

    (!named.is_empty()).then(|| format!("{of}{PLAIN_SUFFIX}"))
}

pub fn named_as_changes_to(file: &str) -> Option<String> {
    let changes = format!("{}{SUFFIX}", file.strip_suffix(PLAIN_SUFFIX)?);

    (altered_by(file).is_none() && altered_by(&changes).is_some()).then_some(changes)
}

fn is_too_deep(table: &Table, left: usize) -> bool {
    fn is(value: &Value, left: usize) -> bool {
        let Some(left) = left.checked_sub(1) else {
            return true;
        };

        match value {
            Value::Table(table) => table.values().any(|value| is(value, left)),
            Value::Array(list) => list.iter().any(|value| is(value, left)),
            _ => false,
        }
    }

    table.values().any(|value| is(value, left))
}

fn told(path: &[String]) -> String {
    path.join(".")
}

fn below(path: &[String], key: &str) -> Path {
    path.iter().cloned().chain([key.to_owned()]).collect()
}

fn path_of(keys: &[&str]) -> Path {
    keys.iter().map(|key| (*key).to_owned()).collect()
}

fn texts(said: &Value) -> Option<Vec<&str>> {
    said.as_array()?.iter().map(Value::as_str).collect()
}

fn keys_in(said: &Value) -> Option<Path> {
    let keys: Path = texts(said)?.into_iter().map(str::to_owned).collect();

    (!keys.is_empty()).then_some(keys)
}

fn path_said(said: &Value) -> Option<Path> {
    match said {
        Value::String(said) => Some(said.split(OF_A_KEY).map(str::to_owned).collect()),
        said => keys_in(said),
    }
}

fn path_within_an_entity(said: &Value) -> Option<Path> {
    match said {
        Value::String(said) => Some(said.splitn(2, OF_A_KEY).map(str::to_owned).collect()),
        said => keys_in(said).filter(|keys| keys.len() <= 2),
    }
}

fn paths(said: &Value, path_in: fn(&Value) -> Option<Path>) -> Option<Vec<Path>> {
    said.as_array()?.iter().map(path_in).collect()
}

fn table_in<'a>(table: &'a mut Table, key: &str) -> Option<&'a mut Table> {
    table
        .entry(key)
        .or_insert_with(|| Value::Table(Table::new()))
        .as_table_mut()
}

fn taken_out(table: &mut Table, key: &str) -> Table {
    match table.remove(key) {
        Some(Value::Table(table)) => table,
        _ => Table::new(),
    }
}

fn version_in(versions: &Table, part: &str) -> i64 {
    versions.get(part).and_then(Value::as_integer).unwrap_or(1)
}

fn brought_up(says: &mut Table, registry: &Registry) {
    let mut versions = taken_out(says, VERSIONS);

    for part in registry.parts().filter(|part| part.version() > 1) {
        let held = usize::try_from(version_in(&versions, part.name)).unwrap_or(1);

        if held > part.version() as usize {
            continue;
        }

        let steps = || part.steps.iter().skip(held.saturating_sub(1));
        let steps_up = |held: &mut Table| {
            if let Some(Value::Table(table)) = held.get_mut(part.name) {
                *table = steps().fold(std::mem::take(table), |table, step| step(table));
            }
        };

        steps_up(says);

        for among in [ENTITIES, ADDED] {
            let entities = says.get_mut(among).and_then(Value::as_table_mut);

            for (_, entity) in entities.into_iter().flatten() {
                if let Value::Table(entity) = entity {
                    steps_up(entity);
                }
            }
        }

        versions.insert(part.name.to_owned(), i64::from(part.version()).into());
    }

    if !versions.is_empty() {
        says.insert(VERSIONS.to_owned(), versions.into());
    }
}

impl Alters {
    pub fn read(text: &str) -> Result<Self> {
        let mut says = undated(text, KIND, STEPS)?;

        if is_too_deep(&says, DEEPEST_TABLE) {
            return Err(Error::NestedTooDeep {
                deepest: DEEPEST_TABLE,
            });
        }

        let of_version = match says.remove(OF_VERSION) {
            None => 1,

            Some(said) => {
                said.as_integer()
                    .filter(|version| *version > 0)
                    .ok_or(Error::SaysWrong {
                        kind: KIND,
                        key: OF_VERSION,
                    })?
            }
        };

        Ok(Self { of_version, says })
    }

    pub fn written(&self) -> String {
        let mut says = self.says.clone();

        if self.of_version != 1 {
            says.insert(OF_VERSION.to_owned(), self.of_version.into());
        }

        format!("{}\n{says}", headed(KIND, STEPS))
    }
}

impl Altered {
    pub fn read(text: &str, registry: &Registry) -> Result<Self> {
        let mut says: Table = text.parse().map_err(|source| Error::NotText {
            source: Box::new(source),
        })?;

        if is_too_deep(&says, DEEPEST_TABLE) {
            return Err(Error::NestedTooDeep {
                deepest: DEEPEST_TABLE,
            });
        }

        let kind = match says.get(KIND_KEY) {
            Some(Value::String(kind)) => Some(kind.clone()),
            _ => None,
        };
        let version = match (&kind, says.get(VERSION_KEY)) {
            (Some(_), Some(Value::Integer(version))) => *version,
            _ => 1,
        };

        if let Some(kind) = &kind {
            if NOT_TO_BE_ALTERED.contains(&kind.as_str()) {
                return Err(Error::NotToBeAltered { kind: kind.clone() });
            }

            says.remove(KIND_KEY);
            says.remove(VERSION_KEY);
        }

        if kind.as_deref() == Some(SCENE) {
            brought_up(&mut says, registry);
        }

        Ok(Self {
            kind,
            version,
            says,
            set_by: BTreeMap::new(),
            added: BTreeMap::new(),
        })
    }

    pub fn is_a_scene(&self) -> bool {
        self.kind.as_deref() == Some(SCENE)
    }

    pub fn entities(&self) -> BTreeSet<Id> {
        self.says
            .get(ENTITIES)
            .and_then(Value::as_table)
            .filter(|_| self.is_a_scene())
            .into_iter()
            .flat_map(Table::keys)
            .filter_map(|id| Id::new(id))
            .collect()
    }

    pub const fn added(&self) -> &BTreeMap<Id, String> {
        &self.added
    }

    pub fn is_altered_by(&mut self, alters: &Alters, who: &str, registry: &Registry) -> Vec<Met> {
        if alters.of_version != self.version {
            return vec![Met::OfAnotherVersion {
                at: VERSION_KEY.to_owned(),
                written_for: alters.of_version,
                is: self.version,
            }];
        }

        let is_a_scene = self.is_a_scene();
        let mut says = alters.says.clone();
        let mut altering = Altering {
            file: self,
            who,
            met: Vec::new(),
        };

        if is_a_scene {
            brought_up(&mut says, registry);
            altering.a_scene(says);
        } else {
            altering.any_table(says);
        }

        altering.met
    }

    pub fn written(&self) -> String {
        let head = self.kind.as_ref().map_or_else(String::new, |kind| {
            format!(
                "{KIND_KEY} = {}\n{VERSION_KEY} = {}\n",
                Value::String(kind.clone()),
                self.version
            )
        });

        format!("{head}{}", self.says)
    }
}

impl Altering<'_> {
    fn meets(&mut self, met: Met) {
        if self.met.len() < MOST_TOLD {
            self.met.push(met);
        }
    }

    fn makes_no_sense(&mut self, path: &[String]) {
        self.meets(Met::MakesNoSense { at: told(path) });
    }

    fn is_not_there(&mut self, path: &[String]) {
        let taken_by = (1..=path.len())
            .rev()
            .find_map(|length| self.file.set_by.get(&path[..length]))
            .filter(|earlier| *earlier != self.who)
            .cloned();

        self.meets(Met::NotThere {
            at: told(path),
            taken_by,
        });
    }

    fn earlier_at(&self, path: &[String], replaces: bool) -> Option<String> {
        let set_by = &self.file.set_by;
        let outermost = if replaces { 1 } else { path.len() };

        let above = (outermost..=path.len()).find_map(|length| {
            set_by
                .get(&path[..length])
                .filter(|earlier| *earlier != self.who)
        });
        let within = || {
            set_by
                .range(path.to_vec()..)
                .take_while(|(other, _)| other.starts_with(path))
                .map(|(_, earlier)| earlier)
                .find(|earlier| *earlier != self.who)
        };

        above.or_else(within).cloned()
    }

    fn sets(&mut self, path: Path, held: Option<&Value>, value: &Value) {
        if held != Some(value) {
            self.settles(path, held.is_some());
        }
    }

    fn settles(&mut self, path: Path, replaces: bool) {
        if let Some(earlier) = self.earlier_at(&path, replaces) {
            self.meets(Met::ByBoth {
                at: told(&path),
                earlier,
            });
        }

        self.file.set_by.insert(path, self.who.to_owned());
    }

    fn any_table(&mut self, mut says: Table) {
        if let Some(without) = says
            .get(WITHOUT)
            .and_then(|without| paths(without, path_said))
        {
            for path in without {
                self.takes_out(&path);
            }

            says.remove(WITHOUT);
        }

        let mut held = std::mem::take(&mut self.file.says);

        self.goes_into(&mut held, says, &[]);
        self.file.says = held;
    }

    fn takes_out(&mut self, path: &[String]) {
        let Some((last, above)) = path.split_last() else {
            return;
        };
        let mut held = Some(&mut self.file.says);

        for key in above {
            held = held
                .and_then(|table| table.get_mut(key))
                .and_then(Value::as_table_mut);
        }

        let was_there = held.is_some_and(|table| table.remove(last).is_some());

        if was_there {
            self.settles(path.to_vec(), true);
        } else {
            self.is_not_there(path);
        }
    }

    fn goes_into(&mut self, held: &mut Table, says: Table, path: &[String]) {
        for (key, value) in says {
            let path = below(path, &key);

            if let Value::Table(value) = value {
                if let Some(Value::Table(held)) = held.get_mut(&key) {
                    self.goes_into(held, value, &path);

                    continue;
                }

                self.settles(path, held.contains_key(&key));
                held.insert(key, Value::Table(value));

                continue;
            }

            self.sets(path, held.get(&key), &value);
            held.insert(key, value);
        }
    }

    fn a_scene(&mut self, mut says: Table) {
        let versions = taken_out(&mut says, VERSIONS);
        let entities = taken_out(&mut says, ENTITIES);
        let added = taken_out(&mut says, ADDED);
        let without = says.remove(WITHOUT);
        let as_placed = says.remove(AS_PLACED);
        let called_anew = says.remove(CALLED_ANEW);

        let mut held = taken_out(&mut self.file.says, ENTITIES);

        self.takes_from_the_whole(without);
        self.the_whole(says, &versions);
        self.adds(&mut held, added, &versions);
        self.are_as_placed(&mut held, as_placed);
        self.the_entities(&mut held, entities, &versions);

        if let Some(Value::Array(lines)) = called_anew
            && let Value::Array(held) = self
                .file
                .says
                .entry(CALLED_ANEW)
                .or_insert_with(|| Value::Array(Vec::new()))
        {
            held.extend(lines);
        }

        if !held.is_empty() {
            self.file.says.insert(ENTITIES.to_owned(), held.into());
        }
    }

    fn is_of_the_version(&mut self, part: &str, versions: &Table, path: &[String]) -> bool {
        let written_for = version_in(versions, part);
        let holds = self.file.says.get(VERSIONS).and_then(Value::as_table);
        let is = holds.map_or(1, |holds| version_in(holds, part));

        if written_for != is {
            self.meets(Met::OfAnotherVersion {
                at: told(path),
                written_for,
                is,
            });
        }

        written_for == is
    }

    fn takes_from_the_whole(&mut self, without: Option<Value>) {
        let Some(without) = without else {
            return;
        };
        let Some(without) = paths(&without, path_said) else {
            self.makes_no_sense(&path_of(&[WITHOUT]));

            return;
        };

        for path in without {
            self.takes_out(&path);
        }
    }

    fn the_whole(&mut self, says: Table, versions: &Table) {
        for (part, value) in says {
            let path = path_of(&[&part]);

            let Value::Table(fields) = value else {
                self.makes_no_sense(&path);

                continue;
            };

            if !self.is_of_the_version(&part, versions, &path) {
                continue;
            }

            let mut whole = std::mem::take(&mut self.file.says);

            if let Some(held) = table_in(&mut whole, &part) {
                self.fields_go_into(held, fields, &path);
            }

            self.file.says = whole;
        }
    }

    fn fields_go_into(&mut self, held: &mut Table, fields: Table, path: &[String]) {
        for (field, value) in fields {
            self.sets(below(path, &field), held.get(&field), &value);
            held.insert(field, value);
        }
    }

    fn adds(&mut self, held: &mut Table, added: Table, versions: &Table) {
        for (key, value) in added {
            let path = path_of(&[ENTITIES, &key]);
            let id = Id::new(&key).filter(|id| !id.is_inside());

            let (Some(id), Value::Table(mut entity)) = (id, value) else {
                self.makes_no_sense(&path);

                continue;
            };

            let parts: Vec<String> = entity
                .keys()
                .filter(|part| !OF_THE_ENTITY.contains(&part.as_str()))
                .cloned()
                .collect();

            for part in parts {
                if !self.is_of_the_version(&part, versions, &below(&path, &part)) {
                    entity.remove(&part);
                }
            }

            let entity = Value::Table(entity);

            let there = held.get(&key);

            if there.is_some_and(|there| *there != entity) && self.earlier_at(&path, true).is_none()
            {
                self.meets(Met::AlreadyThere { at: told(&path) });
            }

            self.sets(path, there, &entity);
            held.insert(key, entity);
            self.file.added.insert(id, self.who.to_owned());
        }
    }

    fn are_as_placed(&mut self, held: &mut Table, as_placed: Option<Value>) {
        let Some(as_placed) = as_placed else {
            return;
        };
        let Some(as_placed) = texts(&as_placed) else {
            self.makes_no_sense(&path_of(&[AS_PLACED]));

            return;
        };

        for key in as_placed {
            let path = path_of(&[ENTITIES, key]);

            if Id::new(key).is_none_or(|id| !id.is_inside()) {
                self.makes_no_sense(&path);
            } else if held.remove(key).is_some() {
                self.settles(path, true);
            } else {
                self.is_not_there(&path);
            }
        }
    }

    fn the_entities(&mut self, held: &mut Table, entities: Table, versions: &Table) {
        let mut gone = BTreeSet::new();

        for (key, value) in entities {
            let path = path_of(&[ENTITIES, &key]);

            let (Some(id), Value::Table(change)) = (Id::new(&key), value) else {
                self.makes_no_sense(&path);

                continue;
            };
            let is_placed = |outer: Id| {
                held.get(outer.as_str())
                    .is_some_and(|outer| outer.get(FROM).is_some())
            };

            let is_inside = id.is_inside() && id.around().any(is_placed);

            if !is_inside && !held.contains_key(&key) {
                self.is_not_there(&path);

                continue;
            }

            if change.get(GONE).and_then(Value::as_bool) == Some(true) {
                self.settles(path, true);

                if is_inside {
                    held.insert(
                        key,
                        Value::Table(Table::from_iter([(GONE.to_owned(), true.into())])),
                    );
                } else {
                    gone.insert(key);
                }

                continue;
            }

            if let Some(entity) = table_in(held, &key) {
                self.an_entity(entity, change, (&path, is_inside), versions);
            }
        }

        goes_with_all_below(held, gone);
    }

    fn an_entity(
        &mut self,
        held: &mut Table,
        mut change: Table,
        (path, is_inside): (&[String], bool),
        versions: &Table,
    ) {
        change.remove(GONE);

        if let Some(without) = change.remove(WITHOUT) {
            match paths(&without, path_within_an_entity) {
                Some(without) => {
                    for keys in without {
                        self.is_without(held, &keys, (path, is_inside));
                    }
                }

                None => self.makes_no_sense(&below(path, WITHOUT)),
            }
        }

        for (key, value) in change {
            let path = below(path, &key);

            if OF_THE_ENTITY.contains(&key.as_str()) {
                self.sets(path, held.get(&key), &value);
                held.insert(key, value);

                continue;
            }

            let Value::Table(fields) = value else {
                self.makes_no_sense(&path);

                continue;
            };

            if self.is_of_the_version(&key, versions, &path)
                && let Some(part) = table_in(held, &key)
            {
                self.sets_a_part(&path, fields.is_empty());
                self.fields_go_into(part, fields, &path);
            }
        }
    }

    fn sets_a_part(&mut self, path: &[String], is_bare: bool) {
        if is_bare && !self.file.set_by.contains_key(path) {
            self.file.set_by.insert(path.to_vec(), self.who.to_owned());
        }
    }

    fn is_without(
        &mut self,
        held: &mut Table,
        keys: &[String],
        (path, is_inside): (&[String], bool),
    ) {
        let was_there = match keys {
            [key] => held.remove(key).is_some(),

            [part, field] => held
                .get_mut(part)
                .and_then(Value::as_table_mut)
                .is_some_and(|part| part.remove(field).is_some()),

            _ => false,
        };
        let path: Path = path.iter().chain(keys).cloned().collect();
        let key = told(keys);

        if is_inside {
            let without = held
                .entry(WITHOUT)
                .or_insert_with(|| Value::Array(Vec::new()));

            if let Value::Array(without) = without
                && !without.iter().any(|one| one.as_str() == Some(&key))
            {
                without.push(key.as_str().into());
            }

            self.settles(path, true);
        } else if was_there {
            self.settles(path, true);
        } else {
            self.is_not_there(&path);
        }
    }
}

fn goes_with_all_below(held: &mut Table, mut gone: BTreeSet<String>) {
    if gone.is_empty() {
        return;
    }

    let mut below: BTreeMap<&str, Vec<&str>> = BTreeMap::new();

    for (id, entity) in &*held {
        if let Some(parent) = entity.get(PARENT).and_then(Value::as_str) {
            below.entry(parent).or_default().push(id);
        }

        if let Some(id) = Id::new(id)
            && let Some(outer) = id.around().last()
            && let Some((outer, _)) = held.get_key_value(outer.as_str())
            && let Some((id, _)) = held.get_key_value(id.as_str())
        {
            below.entry(outer).or_default().push(id);
        }
    }

    let mut reached: Vec<String> = gone.iter().cloned().collect();

    while let Some(id) = reached.pop() {
        for child in below.get(id.as_str()).into_iter().flatten() {
            if gone.insert((*child).to_owned()) {
                reached.push((*child).to_owned());
            }
        }
    }

    held.retain(|id, _| !gone.contains(id));
}

#[cfg(test)]
mod tests;
