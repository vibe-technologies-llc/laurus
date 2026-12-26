use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
};

use bevy_ecs::{
    component::Component,
    entity::Entity,
    hierarchy::ChildOf,
    query::With,
    resource::Resource,
    world::{EntityRef, EntityWorldMut, World},
};
use toml::{Table, Value};

use crate::{
    at_rest::EvenAtRest,
    called::{CALLED_ANEW, CalledAnew},
    error::{Error, Result},
    form::{Form, Grids},
    header::{headed, is_headed_as, undated},
    id::{Id, Known},
    order::Order,
    part::{Part, Wrong},
    registry::Registry,
    standing::Standing,
    tiles::WrittenTiles,
    value::Step,
};

const KIND: &str = "scene";
pub(crate) const VERSIONS_KEY: &str = "versions";
const ENTITIES_KEY: &str = "entities";
const NAME_KEY: &str = "name";
const PARENT_KEY: &str = "parent";
const ORDER_KEY: &str = "order";
const FROM_KEY: &str = "from";
const WITHOUT_KEY: &str = "without";
const GONE_KEY: &str = "gone";
pub const DEEPEST: usize = 64;

const STEPS: &[Step] = &[];

pub type Parts = BTreeMap<String, Table>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Written {
    pub name: Option<String>,
    pub parent: Option<Id>,
    pub order: Option<Id>,
    pub from: Option<String>,
    pub parts: Parts,
    pub without: BTreeSet<String>,
    pub is_gone: bool,
    pub grids: BTreeMap<String, Grids>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub called_anew: CalledAnew,
    pub whole: Parts,
    pub entities: BTreeMap<Id, Written>,
    pub strays: BTreeMap<Id, Written>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Component)]
pub struct Whole;

#[derive(Clone, Debug, PartialEq, Eq, Component)]
pub struct Name(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Component)]
pub struct MadeFrom(pub String);

#[derive(Clone, Debug, PartialEq, Component)]
pub struct Unknown(pub Parts);

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct Strays(pub BTreeMap<Id, Written>);

pub(crate) struct Reading<'a> {
    registry: &'a Registry,
    versions: BTreeMap<String, u32>,
}

impl<'a> Reading<'a> {
    pub fn of(registry: &'a Registry, versions: Table, kind: &'static str) -> Result<Self> {
        Ok(Self {
            registry,
            versions: versions
                .into_iter()
                .map(|(part, version)| {
                    version
                        .as_integer()
                        .and_then(|version| u32::try_from(version).ok())
                        .filter(|version| *version > 0)
                        .map(|version| (part, version))
                        .ok_or(Error::NotOfItsKind { kind })
                })
                .collect::<Result<_>>()?,
        })
    }

    pub fn part(&self, entity: &str, name: &str, written: Value) -> Result<Table> {
        let Value::Table(table) = written else {
            return Err(Error::NotAPart {
                entity: entity.to_owned(),
                part: name.to_owned(),
            });
        };
        let Some(part) = self.registry.part(name) else {
            return Ok(table);
        };

        let held = self.versions.get(name).copied().unwrap_or(1);

        if held > part.version() {
            return Err(Error::PartFromTheFuture {
                part: part.name,
                held,
                known: part.version(),
            });
        }

        let table = part
            .steps
            .iter()
            .skip(held as usize - 1)
            .fold(table, |table, step| step(table));

        (part.checked)(&table).map_err(|source| {
            let entity = entity.to_owned();
            let part = part.name;

            let meant = matches!(source, Wrong::NoSuchField { .. })
                .then(|| self.registry.only_part_that_could_say(&table))
                .flatten();

            match meant {
                Some(meant) => Error::SaidOfAnother {
                    entity,
                    part,
                    meant,
                    source,
                },
                None => Error::Wrong {
                    entity,
                    part,
                    source,
                },
            }
        })?;

        Ok(table)
    }

    pub fn entity(&self, key: &str, written: Value) -> Result<(Id, Written)> {
        let id = Id::new(key).ok_or_else(|| Error::NotAnId {
            text: key.to_owned(),
        })?;
        let Value::Table(mut table) = written else {
            return Err(Error::NotAnEntity { id: id.to_string() });
        };

        let mut text = |key| match table.remove(key) {
            None => Ok(None),
            Some(Value::String(text)) => Ok(Some(text)),
            Some(_) => Err(Error::NotAnEntity { id: id.to_string() }),
        };

        let name = text(NAME_KEY)?;
        let an_id = |text: String| Id::new(&text).ok_or(Error::NotAnId { text });

        let parent = text(PARENT_KEY)?.map(an_id).transpose()?;
        let order = text(ORDER_KEY)?.map(an_id).transpose()?;
        let from = text(FROM_KEY)?;

        let not_one = || Error::NotAnEntity { id: id.to_string() };
        let is_gone = table
            .remove(GONE_KEY)
            .map_or(Some(false), |gone| gone.as_bool())
            .ok_or_else(not_one)?;
        let without: BTreeSet<String> = match table.remove(WITHOUT_KEY) {
            None => BTreeSet::new(),
            Some(Value::Array(without)) => without
                .iter()
                .map(|one| one.as_str().map(str::to_owned).ok_or_else(not_one))
                .collect::<Result<_>>()?,
            Some(_) => return Err(not_one()),
        };

        if !id.is_inside() && (is_gone || !without.is_empty()) {
            return Err(Error::TakesAway { id: id.to_string() });
        }

        let parts = table
            .into_iter()
            .map(|(name, written)| Ok((name.clone(), self.part(key, &name, written)?)))
            .collect::<Result<Parts>>()?;

        Ok((
            id,
            Written {
                name,
                parent,
                order,
                from,
                parts,
                without,
                is_gone,
                grids: BTreeMap::new(),
            },
        ))
    }
}

fn dressed(
    spawning: &mut EntityWorldMut<'_>,
    registry: &Registry,
    entity: &str,
    parts: &Parts,
) -> Result<()> {
    let mut unknown = Parts::new();

    for (name, table) in parts {
        let Some(part) = registry.part(name) else {
            unknown.insert(name.clone(), table.clone());

            continue;
        };

        (part.inserted)(table, spawning).map_err(|source| Error::Wrong {
            entity: entity.to_owned(),
            part: part.name,
            source,
        })?;
    }

    if !unknown.is_empty() {
        spawning.insert(Unknown(unknown));
    }

    Ok(())
}

fn parts_of(entity: EntityRef<'_>, registry: &Registry) -> Parts {
    registry
        .parts()
        .filter_map(|part| Some((part.name.to_owned(), (part.written)(entity)?)))
        .chain(
            entity
                .get::<Unknown>()
                .into_iter()
                .flat_map(|unknown| unknown.0.clone()),
        )
        .collect()
}

pub(crate) fn as_a_key(name: &str) -> String {
    let is_plain = !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));

    if is_plain {
        return name.to_owned();
    }

    let mut key = String::from("\"");

    for letter in name.chars() {
        match letter {
            '"' | '\\' => key.extend(['\\', letter]),

            letter if letter.is_control() => {
                write!(key, "\\u{:04X}", u32::from(letter)).ok();
            }

            letter => key.push(letter),
        }
    }

    key.push('"');
    key
}

impl Written {
    pub fn of(world: &World, registry: &Registry, entity: Entity) -> Option<Self> {
        let written = Self::beside_its_parts(world, entity)?;
        let entity = world.get_entity(entity).ok()?;

        Some(Self {
            parts: parts_of(entity, registry),
            ..written
        })
    }

    pub fn to_be_told(world: &World, registry: &Registry, entity: Entity) -> Option<Self> {
        let mut written = Self::beside_its_parts(world, entity)?;
        let entity = world.get_entity(entity).ok()?;

        for part in registry.parts() {
            written.holds(part.name, part.form(entity));
        }

        if let Some(Unknown(unknown)) = entity.get::<Unknown>() {
            written.parts.extend(unknown.clone());
        }

        Some(written)
    }

    fn beside_its_parts(world: &World, entity: Entity) -> Option<Self> {
        let entity = world.get_entity(entity).ok()?;

        let parent = entity
            .get::<ChildOf>()
            .and_then(|child| world.get::<Id>(child.parent()))
            .cloned();

        Some(Self {
            name: entity.get::<Name>().map(|name| name.0.clone()),
            parent,
            order: entity.get::<Order>().map(|order| order.0.clone()),
            from: entity.get::<MadeFrom>().map(|from| from.0.clone()),
            ..Self::default()
        })
    }

    pub fn part<T: Part>(&self) -> Option<T> {
        self.parts
            .get(T::NAME)
            .and_then(|table| T::read_with(table, self.grids.get(T::NAME)).ok())
    }

    pub fn form(&self, part: &str) -> Option<Form> {
        Some(Form {
            table: self.parts.get(part)?.clone(),
            grids: self.grids.get(part).cloned().unwrap_or_default(),
        })
    }

    pub fn in_text(&self) -> Parts {
        self.parts
            .keys()
            .filter_map(|name| Some((name.clone(), self.form(name)?.as_text())))
            .collect()
    }

    pub fn holds(&mut self, part: &str, form: Option<Form>) {
        self.parts.remove(part);
        self.grids.remove(part);

        let Some(Form { table, grids }) = form else {
            return;
        };

        self.parts.insert(part.to_owned(), table);

        if !grids.0.is_empty() {
            self.grids.insert(part.to_owned(), grids);
        }
    }

    pub fn grid(&self, part: &str, field: &str) -> Option<WrittenTiles> {
        let table = self.parts.get(part)?;

        self.grids
            .get(part)
            .and_then(|grids| grids.0.get(field).cloned())
            .or_else(|| table.get(field)?.as_str().map(WrittenTiles::from))
            .or_else(|| Some(WrittenTiles::default()))
    }

    pub fn lay(&mut self, part: &str, field: &str, grid: WrittenTiles) {
        let Some(table) = self.parts.get_mut(part) else {
            return;
        };

        table.remove(field);
        self.grids
            .entry(part.to_owned())
            .or_default()
            .0
            .insert(field.to_owned(), grid);
    }

    #[must_use]
    pub fn with(mut self, part: &impl Part) -> Self {
        self.put(part);
        self
    }

    pub(crate) fn as_table(&self) -> Table {
        let said = [
            (NAME_KEY, self.name.as_deref()),
            (PARENT_KEY, self.parent.as_ref().map(Id::as_str)),
            (ORDER_KEY, self.order.as_ref().map(Id::as_str)),
            (FROM_KEY, self.from.as_deref()),
        ];

        let without: Vec<_> = self.without.iter().cloned().map(Value::String).collect();
        let without = (!without.is_empty()).then_some(Value::Array(without));
        let gone = self.is_gone.then_some(Value::Boolean(true));

        said.into_iter()
            .filter_map(|(key, said)| Some((key.to_owned(), Value::String(said?.to_owned()))))
            .chain(
                [(WITHOUT_KEY, without), (GONE_KEY, gone)]
                    .into_iter()
                    .filter_map(|(key, said)| Some((key.to_owned(), said?))),
            )
            .chain(
                self.in_text()
                    .into_iter()
                    .map(|(name, table)| (name, Value::Table(table))),
            )
            .collect()
    }

    pub fn put<T: Part>(&mut self, part: &T) {
        self.grids.remove(T::NAME);
        self.parts.insert(T::NAME.to_owned(), part.written());
    }
}

impl Scene {
    pub fn is_one(beginning: &str) -> bool {
        is_headed_as(beginning, KIND)
    }

    pub fn read(text: &str, registry: &Registry) -> Result<Self> {
        let mut table = undated(text, KIND, STEPS)?;

        let called_anew = table
            .remove(CALLED_ANEW)
            .map_or_else(|| Ok(CalledAnew::default()), |said| CalledAnew::read(&said))?;

        let mut named = |key: &str| match table.remove(key) {
            None => Ok(Table::new()),
            Some(Value::Table(table)) => Ok(table),
            Some(_) => Err(Error::NotOfItsKind { kind: KIND }),
        };

        let versions = named(VERSIONS_KEY)?;
        let entities = named(ENTITIES_KEY)?;

        let reading = Reading::of(registry, versions, KIND)?;
        let scene = Self {
            called_anew,
            whole: table
                .into_iter()
                .map(|(name, written)| Ok((name.clone(), reading.part(KIND, &name, written)?)))
                .collect::<Result<_>>()?,
            entities: entities
                .into_iter()
                .map(|(key, written)| reading.entity(&key, written))
                .collect::<Result<_>>()?,
            strays: BTreeMap::new(),
        };

        scene.changes_only_what_is_placed()?;
        scene.is_a_forest()?;

        Ok(scene)
    }

    pub fn is_placed(&self, id: &Id) -> bool {
        self.entities
            .get(id)
            .is_some_and(|written| written.from.is_some())
    }

    pub(crate) fn is_placed_around(&self, id: &Id) -> bool {
        id.around().any(|outer| self.is_placed(&outer))
    }

    fn changes_only_what_is_placed(&self) -> Result<()> {
        self.entities
            .keys()
            .find(|id| id.is_inside() && !self.is_placed_around(id))
            .map_or(Ok(()), |id| {
                Err(Error::InsideNothing { id: id.to_string() })
            })
    }

    pub fn is_a_forest(&self) -> Result<()> {
        for (id, written) in &self.entities {
            let mut above = written.parent.as_ref();
            let mut depth = 0;

            while let Some(parent) = above {
                let held = match self.entities.get(parent) {
                    Some(held) => held,
                    None if self.is_placed_around(parent) => break,

                    None => {
                        return Err(Error::NoSuchParent {
                            entity: id.to_string(),
                            parent: parent.to_string(),
                        });
                    }
                };

                depth += 1;

                if depth > DEEPEST {
                    return Err(Error::TooDeep {
                        entity: id.to_string(),
                        deepest: DEEPEST,
                    });
                }

                above = held.parent.as_ref();
            }
        }

        Ok(())
    }

    pub fn part<T: Part>(&self) -> Option<T> {
        self.whole
            .get(T::NAME)
            .and_then(|table| T::read(table).ok())
    }

    fn parts_named(&self) -> BTreeSet<&str> {
        self.entities
            .values()
            .map(|written| &written.parts)
            .chain([&self.whole])
            .flat_map(|parts| parts.keys().map(String::as_str))
            .collect()
    }

    pub fn unknown_to<'a>(&'a self, registry: &'a Registry) -> impl Iterator<Item = &'a str> {
        self.parts_named()
            .into_iter()
            .filter(|name| registry.part(name).is_none())
    }

    pub fn written(&self, registry: &Registry) -> String {
        let mut text = headed(KIND, STEPS);

        self.called_anew.write(&mut text);

        let versions: Vec<_> = self
            .parts_named()
            .into_iter()
            .filter_map(|name| registry.part(name))
            .filter(|part| part.version() > 1)
            .collect();
        let quoted = |text: &str| Value::String(text.to_owned()).to_string();

        if !versions.is_empty() {
            writeln!(text, "\n[{VERSIONS_KEY}]").ok();

            for part in versions {
                writeln!(text, "{} = {}", as_a_key(part.name), part.version()).ok();
            }
        }

        for (name, table) in &self.whole {
            writeln!(text, "\n[{}]", as_a_key(name)).ok();

            for (field, value) in table {
                writeln!(text, "{} = {value}", as_a_key(field)).ok();
            }
        }

        for (id, entity) in &self.entities {
            writeln!(text, "\n[{ENTITIES_KEY}.{}]", as_a_key(id.as_str())).ok();

            if let Some(name) = &entity.name {
                writeln!(text, "{NAME_KEY} = {}", quoted(name)).ok();
            }

            if let Some(parent) = &entity.parent {
                writeln!(text, "{PARENT_KEY} = {}", quoted(parent.as_str())).ok();
            }

            if let Some(order) = &entity.order {
                writeln!(text, "{ORDER_KEY} = {}", quoted(order.as_str())).ok();
            }

            if let Some(from) = &entity.from {
                writeln!(text, "{FROM_KEY} = {}", quoted(from)).ok();
            }

            if entity.is_gone {
                writeln!(text, "{GONE_KEY} = true").ok();
            }

            if !entity.without.is_empty() {
                let without = entity.without.iter().cloned().map(Value::String).collect();

                writeln!(text, "{WITHOUT_KEY} = {}", Value::Array(without)).ok();
            }

            for (name, table) in &entity.parts {
                writeln!(text, "{} = {}", as_a_key(name), Value::Table(table.clone())).ok();
            }
        }

        text
    }

    pub fn spawned(&self, world: &mut World, registry: &Registry) -> Result<()> {
        world.insert_resource(Strays(self.strays.clone()));
        dressed(&mut world.spawn(Whole), registry, KIND, &self.whole)?;
        self.entities_spawned(world, registry)
    }

    pub fn entities_spawned(&self, world: &mut World, registry: &Registry) -> Result<()> {
        let mut spawned = BTreeMap::new();

        for (id, written) in &self.entities {
            let mut spawning = world.spawn((id.clone(), Standing::default()));

            if let Some(name) = &written.name {
                spawning.insert(Name(name.clone()));
            }

            if let Some(order) = &written.order {
                spawning.insert(Order(order.clone()));
            }

            if let Some(from) = &written.from {
                spawning.insert(MadeFrom(from.clone()));
            }

            dressed(&mut spawning, registry, id.as_str(), &written.parts)?;
            spawned.insert(id, spawning.id());
        }

        for (id, written) in &self.entities {
            let parent = written.parent.as_ref().and_then(|parent| {
                spawned
                    .get(parent)
                    .copied()
                    .or_else(|| world.get_resource::<Known>()?.entity(parent))
            });

            if let (Some(entity), Some(parent)) = (spawned.get(id), parent) {
                world.entity_mut(*entity).insert(ChildOf(parent));
            }
        }

        Ok(())
    }

    pub fn of(world: &mut World, registry: &Registry) -> Self {
        let mut entities = world.query_filtered::<Entity, (With<Id>, EvenAtRest)>();

        let entities: Vec<Entity> = entities.iter(world).collect();

        Self::of_those(world, registry, entities)
    }

    pub fn whole_of(world: &World, registry: &Registry) -> Parts {
        world
            .try_query_filtered::<EntityRef<'_>, With<Whole>>()
            .into_iter()
            .flat_map(|mut wholes| {
                wholes
                    .iter(world)
                    .flat_map(|whole| parts_of(whole, registry))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    pub fn of_those(
        world: &World,
        registry: &Registry,
        entities: impl IntoIterator<Item = Entity>,
    ) -> Self {
        Self {
            called_anew: CalledAnew::default(),
            whole: Self::whole_of(world, registry),
            entities: entities
                .into_iter()
                .filter_map(|entity| {
                    let written = Written::of(world, registry, entity)?;

                    Some((world.get::<Id>(entity)?.clone(), written))
                })
                .collect(),
            strays: world
                .get_resource::<Strays>()
                .map(|strays| strays.0.clone())
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests;
