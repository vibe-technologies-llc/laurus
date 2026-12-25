use std::{
    collections::{BTreeMap, BTreeSet},
    slice,
    sync::LazyLock,
};

use toml::{Table, Value};

use super::{
    ADDED, AS_PLACED, Altered, Alters, CALLED_ANEW, ENTITIES, FROM, GONE, OF_A_KEY, OF_THE_ENTITY,
    PARENT, VERSIONS, WITHOUT, below, path_said, path_within_an_entity, version_in,
};
use crate::{
    effect::EffectFile,
    error::Result,
    id::Id,
    material::MaterialFile,
    registry::Registry,
    scene::Scene,
    shared::SharedFile,
    story::{CastFile, StoryFile},
};

static NOTHING: LazyLock<Table> = LazyLock::new(Table::new);

fn as_the_engine_writes_it(text: &str) -> Option<String> {
    if MaterialFile::is_one(text) {
        Some(MaterialFile::read(text).ok()?.written())
    } else if EffectFile::is_one(text) {
        Some(EffectFile::read(text).ok()?.written())
    } else if SharedFile::is_one(text) {
        Some(SharedFile::read(text).ok()?.written())
    } else if StoryFile::is_one(text) {
        Some(StoryFile::read(text).ok()?.written())
    } else if CastFile::is_one(text) {
        Some(CastFile::read(text).ok()?.written())
    } else {
        None
    }
}

fn settled(text: &str, registry: &Registry) -> Result<Altered> {
    let written = as_the_engine_writes_it(text);

    Altered::read(written.as_deref().unwrap_or(text), registry)
}

fn are_alike(one: &Value, other: &Value) -> bool {
    match (one, other) {
        (Value::Float(one), Value::Float(other)) => {
            one.to_bits() == other.to_bits() || one.is_nan() && other.is_nan()
        }

        (Value::Array(one), Value::Array(other)) => {
            one.len() == other.len()
                && one
                    .iter()
                    .zip(other)
                    .all(|(one, other)| are_alike(one, other))
        }

        (Value::Table(one), Value::Table(other)) => are_tables_alike(one, other),
        _ => one == other,
    }
}

fn are_tables_alike(one: &Table, other: &Table) -> bool {
    one.len() == other.len()
        && one
            .iter()
            .all(|(key, one)| other.get(key).is_some_and(|other| are_alike(one, other)))
}

fn table_of<'a>(table: &'a Table, key: &str) -> &'a Table {
    table.get(key).and_then(Value::as_table).unwrap_or(&NOTHING)
}

fn is_true(table: &Table, key: &str) -> bool {
    table.get(key).and_then(Value::as_bool) == Some(true)
}

fn said_as_a_path(path: &[String], told_apart: usize) -> Value {
    let is_plain = path.len() <= told_apart
        && path
            .iter()
            .enumerate()
            .all(|(at, key)| !key.is_empty() && (at + 1 == told_apart || !key.contains(OF_A_KEY)));

    if is_plain {
        path.join(".").into()
    } else {
        Value::Array(path.iter().cloned().map(Value::String).collect())
    }
}

fn of_the_whole(path: &[String]) -> Value {
    said_as_a_path(path, usize::MAX)
}

fn of_an_entity(path: &[String]) -> Value {
    said_as_a_path(path, 2)
}

fn puts_a_list(table: &mut Table, key: &str, list: Vec<Value>) {
    if list.is_empty() {
        return;
    }

    if let Value::Array(held) = table.entry(key).or_insert_with(|| Value::Array(Vec::new())) {
        for one in list {
            if !held.contains(&one) {
                held.push(one);
            }
        }
    }
}

fn puts_a_table(table: &mut Table, key: &str, held: Table) {
    if !held.is_empty() {
        table.insert(key.to_owned(), held.into());
    }
}

struct Leading<'a> {
    registry: &'a Registry,
}

impl Leading<'_> {
    fn means_the_same(&self, part: &str, field: &str, [one, other]: [&Table; 2]) -> bool {
        let (Some(said), Some(wanted)) = (one.get(field), other.get(field)) else {
            return !one.contains_key(field) && !other.contains_key(field);
        };

        are_alike(said, wanted)
            || self.registry.part(part).is_some_and(|part| {
                let meant = part.within(one, field);

                meant.is_some() && meant == part.within(other, field)
            })
    }

    fn a_part(
        &self,
        part: &str,
        [base, wanted]: [&Table; 2],
        path: &[String],
        without: &mut Vec<Vec<String>>,
    ) -> Table {
        let gone = base.keys().filter(|field| !wanted.contains_key(*field));

        without.extend(gone.map(|field| below(path, field)));

        wanted
            .iter()
            .filter(|(field, _)| !self.means_the_same(part, field, [base, wanted]))
            .map(|(field, value)| (field.clone(), value.clone()))
            .collect()
    }

    fn parts(&self, [base, wanted]: [&Table; 2]) -> (Table, Vec<Vec<String>>) {
        let mut says = Table::new();
        let mut without: Vec<Vec<String>> = base
            .keys()
            .filter(|key| !wanted.contains_key(*key))
            .map(|key| vec![key.clone()])
            .collect();

        for (key, wanted) in wanted {
            let held = base.get(key);

            if let (Some(Value::Table(base)), Value::Table(wanted)) = (held, wanted) {
                let fields = self.a_part(key, [base, wanted], slice::from_ref(key), &mut without);

                puts_a_table(&mut says, key, fields);
            } else if held.is_none_or(|held| !are_alike(held, wanted)) {
                says.insert(key.clone(), wanted.clone());
            }
        }

        (says, without)
    }

    fn an_entity(&self, base: &Table, wanted: &Table) -> Table {
        let (mut says, without) = self.parts([base, wanted]);

        puts_a_list(
            &mut says,
            WITHOUT,
            without.iter().map(|path| of_an_entity(path)).collect(),
        );

        says
    }

    fn what_is_inside(&self, base: &Table, wanted: &Table) -> Option<Table> {
        if is_true(base, GONE) || is_true(wanted, GONE) {
            let goes = is_true(wanted, GONE) && wanted.len() == 1;

            if is_true(base, GONE) || !goes {
                return are_tables_alike(base, wanted).then(Table::new);
            }

            return Some(wanted.clone());
        }

        let (mut base, mut wanted) = (base.clone(), wanted.clone());
        let taken = |table: &mut Table| match table.remove(WITHOUT) {
            Some(Value::Array(without)) => without,
            _ => Vec::new(),
        };

        let (was, is) = (taken(&mut base), taken(&mut wanted));

        if was.iter().any(|key| !is.contains(key)) {
            return None;
        }

        let new: Vec<Value> = is.into_iter().filter(|key| !was.contains(key)).collect();

        for path in new.iter().filter_map(path_within_an_entity) {
            match path.as_slice() {
                [part] => {
                    base.remove(part);
                }

                [part, field] => {
                    if let Some(Value::Table(part)) = base.get_mut(part) {
                        part.remove(field);
                    }
                }

                _ => return None,
            }
        }

        let (mut says, without) = self.parts([&base, &wanted]);

        puts_a_list(&mut says, WITHOUT, new);

        without.is_empty().then_some(says)
    }

    fn entities(&self, base: &Table, wanted: &Table, says: &mut Table) {
        let mut changed = Table::new();
        let mut added = Table::new();
        let mut as_placed = Vec::new();

        let is_gone = |id: &str| base.contains_key(id) && !wanted.contains_key(id);
        let is_inside = |key: &str| Id::new(key).is_some_and(|id| id.is_inside());

        for (key, held) in base {
            let held = held.as_table().unwrap_or(&NOTHING);

            match wanted.get(key).and_then(Value::as_table) {
                None if is_inside(key) => {
                    let goes_with_what_it_is_in = Id::new(key).is_some_and(|id| {
                        id.around().last().is_some_and(|id| is_gone(id.as_str()))
                    });

                    if !goes_with_what_it_is_in {
                        as_placed.push(Value::from(key.clone()));
                    }
                }

                None => {
                    let goes_with_its_parent = held
                        .get(PARENT)
                        .and_then(Value::as_str)
                        .is_some_and(|parent| !is_inside(parent) && is_gone(parent));

                    if !goes_with_its_parent {
                        let gone = Table::from_iter([(GONE.to_owned(), true.into())]);

                        changed.insert(key.clone(), gone.into());
                    }
                }

                Some(wanted) if is_inside(key) => match self.what_is_inside(held, wanted) {
                    Some(change) => puts_a_table(&mut changed, key, change),

                    None => {
                        as_placed.push(Value::from(key.clone()));
                        changed.insert(key.clone(), wanted.clone().into());
                    }
                },

                Some(wanted) => {
                    puts_a_table(&mut changed, key, self.an_entity(held, wanted));
                }
            }
        }

        for (key, wanted) in wanted {
            if !base.contains_key(key) {
                let among = if is_inside(key) {
                    &mut changed
                } else {
                    &mut added
                };

                among.insert(key.clone(), wanted.clone());
            }
        }

        puts_a_list(says, AS_PLACED, as_placed);
        puts_a_table(says, ADDED, added);
        puts_a_table(says, ENTITIES, changed);
    }

    fn a_scene(&self, base: &Table, wanted: &Table) -> Option<Table> {
        let plain = |table: &Table| -> Table {
            table
                .iter()
                .filter(|(key, _)| ![ENTITIES, VERSIONS, CALLED_ANEW].contains(&key.as_str()))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect()
        };
        let called = |table: &Table| {
            table
                .get(CALLED_ANEW)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        };

        let (mut says, without) = self.parts([&plain(base), &plain(wanted)]);
        let (was_called, is_called) = (called(base), called(wanted));

        puts_a_list(
            &mut says,
            WITHOUT,
            without.iter().map(|path| of_the_whole(path)).collect(),
        );
        self.entities(
            table_of(base, ENTITIES),
            table_of(wanted, ENTITIES),
            &mut says,
        );

        let called_since = is_called.strip_prefix(was_called.as_slice())?;

        if !called_since.is_empty() {
            says.insert(CALLED_ANEW.to_owned(), called_since.to_vec().into());
        }

        let named = parts_named_in(&says);
        let versions: Table = table_of(wanted, VERSIONS)
            .iter()
            .filter(|(part, _)| named.contains(*part))
            .map(|(part, version)| (part.clone(), version.clone()))
            .collect();

        puts_a_table(&mut says, VERSIONS, versions);

        Some(says)
    }

    fn are_scenes_alike(&self, one: &Scene, other: &Scene) -> bool {
        let tables = |scene: &Scene| -> BTreeMap<Option<Id>, Table> {
            let whole = scene
                .whole
                .iter()
                .map(|(part, table)| (part.clone(), Value::Table(table.clone())))
                .collect();

            scene
                .entities
                .iter()
                .map(|(id, written)| (Some(id.clone()), written.as_table()))
                .chain([(None, whole)])
                .collect()
        };
        let (ones, others) = (tables(one), tables(other));

        one.called_anew == other.called_anew
            && ones.len() == others.len()
            && ones.iter().zip(&others).all(|((id, one), (as_id, other))| {
                let (says, without) = self.parts([one, other]);

                id == as_id && says.is_empty() && without.is_empty()
            })
    }

    fn leads_there(&self, alters: &Alters, base: &str, wanted: &str) -> bool {
        let Ok(alters) = Alters::read(&alters.written()) else {
            return false;
        };
        let Ok(mut altered) = Altered::read(base, self.registry) else {
            return false;
        };

        altered.is_altered_by(&alters, "", self.registry);

        let became = altered.written();

        if altered.is_a_scene() {
            let read = |text: &str| Scene::read(text, self.registry).ok();

            return read(&became)
                .zip(read(wanted))
                .is_some_and(|(became, wanted)| self.are_scenes_alike(&became, &wanted));
        }

        let read = |text: &str| settled(text, self.registry).ok();

        read(&became)
            .zip(read(wanted))
            .is_some_and(|(became, wanted)| {
                became.kind == wanted.kind
                    && became.version == wanted.version
                    && are_tables_alike(&became.says, &wanted.says)
            })
    }
}

fn parts_named_in(says: &Table) -> BTreeSet<String> {
    [ADDED, ENTITIES]
        .iter()
        .flat_map(|among| table_of(says, among).values())
        .filter_map(Value::as_table)
        .chain([says])
        .flat_map(Table::keys)
        .filter(|key| !OF_THE_ENTITY.contains(&key.as_str()))
        .cloned()
        .collect()
}

fn any_table(
    [base, wanted]: [&Table; 2],
    path: &[String],
    without: &mut Vec<Vec<String>>,
) -> Table {
    let gone = base.keys().filter(|key| !wanted.contains_key(*key));
    let mut says = Table::new();

    without.extend(gone.map(|key| below(path, key)));

    for (key, wanted) in wanted {
        match (base.get(key), wanted) {
            (Some(Value::Table(base)), Value::Table(wanted)) => {
                let within = any_table([base, wanted], &below(path, key), without);

                puts_a_table(&mut says, key, within);
            }

            (Some(held), wanted) if are_alike(held, wanted) => {}

            (_, wanted) => {
                says.insert(key.clone(), wanted.clone());
            }
        }
    }

    says
}

fn is_there(table: &Table, path: &[String]) -> bool {
    let Some((last, above)) = path.split_last() else {
        return false;
    };

    above
        .iter()
        .try_fold(table, |table, key| table.get(key)?.as_table())
        .is_some_and(|table| table.contains_key(last))
}

fn that_are_not_there(without: Option<&Value>, table: &Table, is_of_an_entity: bool) -> Vec<Value> {
    let read = if is_of_an_entity {
        path_within_an_entity
    } else {
        path_said
    };

    without
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|said| read(said).is_none_or(|path| !is_there(table, &path)))
        .cloned()
        .collect()
}

fn that_finds_nothing(earlier: &Alters, base: &Altered) -> Table {
    let mut left = Table::new();

    puts_a_list(
        &mut left,
        WITHOUT,
        that_are_not_there(earlier.says.get(WITHOUT), &base.says, false),
    );

    if !base.is_a_scene() {
        return left;
    }

    let held = table_of(&base.says, ENTITIES);
    let holds_versions = table_of(&base.says, VERSIONS);
    let versions = table_of(&earlier.says, VERSIONS);

    let is_of_another_version =
        |part: &str| version_in(versions, part) != version_in(holds_versions, part);
    let is_placed = |id: &Id| {
        id.around().any(|outer| {
            held.get(outer.as_str())
                .is_some_and(|outer| outer.get(FROM).is_some())
        })
    };

    let mut entities = Table::new();
    let mut added = Table::new();

    for (key, change) in table_of(&earlier.says, ENTITIES) {
        let id = Id::new(key);

        let (Some(id), Value::Table(change)) = (id, change) else {
            entities.insert(key.clone(), change.clone());

            continue;
        };
        let Some(entity) = held.get(key).and_then(Value::as_table) else {
            if !(id.is_inside() && is_placed(&id)) {
                entities.insert(key.clone(), change.clone().into());
            }

            continue;
        };

        let mut kept: Table = change
            .iter()
            .filter(|(part, said)| {
                let is_of_the_entity = [GONE, WITHOUT]
                    .iter()
                    .chain(&OF_THE_ENTITY)
                    .any(|key| key == part);

                !is_of_the_entity && (!said.is_table() || is_of_another_version(part))
            })
            .map(|(part, said)| (part.clone(), said.clone()))
            .collect();

        if !id.is_inside() {
            let without = that_are_not_there(change.get(WITHOUT), entity, true);

            puts_a_list(&mut kept, WITHOUT, without);
        }

        puts_a_table(&mut entities, key, kept);
    }

    for (key, entity) in table_of(&earlier.says, ADDED) {
        if !entity.is_table() || Id::new(key).is_none_or(|id| id.is_inside()) {
            added.insert(key.clone(), entity.clone());
        }
    }

    let as_placed = earlier
        .says
        .get(AS_PLACED)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|id| id.as_str().is_none_or(|id| !held.contains_key(id)))
        .cloned()
        .collect();

    puts_a_list(&mut left, AS_PLACED, as_placed);

    for (part, said) in &earlier.says {
        let is_a_part =
            ![WITHOUT, ENTITIES, ADDED, AS_PLACED, VERSIONS, CALLED_ANEW].contains(&part.as_str());

        if is_a_part && (!said.is_table() || is_of_another_version(part)) {
            left.insert(part.clone(), said.clone());
        }
    }

    puts_a_table(&mut left, ENTITIES, entities);
    puts_a_table(&mut left, ADDED, added);

    left
}

fn laid_beside(says: &mut Table, left: Table) {
    for (key, left) in left {
        match (says.get_mut(&key), left) {
            (None, left) => {
                says.insert(key, left);
            }

            (Some(Value::Table(says)), Value::Table(left)) => laid_beside(says, left),

            (Some(Value::Array(says)), Value::Array(left))
                if [WITHOUT, AS_PLACED].contains(&key.as_str()) =>
            {
                for one in left {
                    if !says.contains(&one) {
                        says.push(one);
                    }
                }
            }

            _ => {}
        }
    }
}

impl Alters {
    pub fn leading(
        base: &str,
        wanted: &str,
        earlier: Option<&Self>,
        registry: &Registry,
    ) -> Result<Option<Self>> {
        let leading = Leading { registry };
        let (from, to) = (settled(base, registry)?, settled(wanted, registry)?);

        if from.kind != to.kind || from.version != to.version {
            return Ok(None);
        }

        let says = if from.is_a_scene() {
            leading.a_scene(&from.says, &to.says)
        } else {
            let mut without = Vec::new();

            let mut says = any_table([&from.says, &to.says], &[], &mut without);

            puts_a_list(
                &mut says,
                WITHOUT,
                without.iter().map(|path| of_the_whole(path)).collect(),
            );

            Some(says)
        };
        let Some(says) = says else {
            return Ok(None);
        };
        let alters = Self {
            of_version: from.version,
            says,
        };

        if !leading.leads_there(&alters, base, wanted) {
            return Ok(None);
        }

        let Some(earlier) = earlier.filter(|earlier| earlier.of_version == from.version) else {
            return Ok(Some(alters));
        };
        let mut with_what_is_left = alters.clone();

        laid_beside(
            &mut with_what_is_left.says,
            that_finds_nothing(&earlier.brought_up(from.is_a_scene(), registry), &from),
        );

        let still_leads = leading.leads_there(&with_what_is_left, base, wanted);

        Ok(Some(if still_leads {
            with_what_is_left
        } else {
            alters
        }))
    }

    fn brought_up(&self, is_of_a_scene: bool, registry: &Registry) -> Self {
        let mut alters = self.clone();

        if is_of_a_scene {
            super::brought_up(&mut alters.says, registry);
        }

        alters
    }

    pub fn is_of_the_version_of(&self, altered: &Altered) -> bool {
        self.of_version == altered.version
    }

    pub fn says_nothing(&self) -> bool {
        self.says.iter().all(|(key, _)| key == VERSIONS)
    }
}

#[cfg(test)]
mod tests;
