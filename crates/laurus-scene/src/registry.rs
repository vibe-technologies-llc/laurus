use std::collections::BTreeMap;

use bevy_ecs::{
    entity::{Entity, EntityHashSet},
    query::With,
    resource::Resource,
    world::{EntityRef, EntityWorldMut, World},
};
use toml::Table;

use crate::{
    any_of::AnyOf,
    at_rest::EvenAtRest,
    day::Day,
    error::{Error, Result},
    form::{Form, Grids},
    id::Id,
    mirror::stirred_among,
    moment::of_every,
    part::{Part, Wrong},
    parts::{
        Among, Block, Clouds, Decal, Effect, Figure, Flat, FlatShape, Flipbook, Fog, Grain, Ground,
        Hidden, KnownAs, Lamp, Model, Moulding, Murk, Parallax, Particles, Patch, Place, Point,
        Profile, Region, Resting, River, Road, Row, Sky, Spot, Sprite, Static, Strewn, Terrain,
        Tilemap, View, Water, Wind,
    },
    scene::Parts as WrittenParts,
    showing::Group,
    spelt::{
        Spelt, form_of, is_as_told, is_put, is_set, is_taken, plain, written_as_spelt, written_of,
        written_with,
    },
    tiles::WrittenTiles,
    value::{Field, Kind, Step, Value},
    weather::Weather,
};

const FIELDS_THAT_TELL_A_PART: usize = 2;

type Parts = BTreeMap<&'static str, Registered>;
type PutAsTold =
    fn(&mut EntityWorldMut<'_>, &Table, Option<&Grids>) -> std::result::Result<(), Wrong>;
pub type Copies = Box<dyn FnOnce() -> Vec<(Entity, Table)> + Send>;

#[derive(Clone, Copy)]
pub struct Registered {
    pub name: &'static str,
    pub says: &'static str,
    pub fields: &'static [Field],
    pub looks: &'static [&'static str],
    pub shown: &'static [Group],
    pub(crate) steps: &'static [Step],
    pub(crate) checked: fn(&Table) -> std::result::Result<(), Wrong>,
    plain: fn(&Table) -> Option<Table>,
    pub(crate) inserted: fn(&Table, &mut EntityWorldMut<'_>) -> std::result::Result<(), Wrong>,
    pub(crate) written: fn(EntityRef<'_>) -> Option<Table>,
    form: fn(EntityRef<'_>) -> Option<Form>,
    as_told: fn(EntityRef<'_>, &Table, Option<&Grids>) -> bool,
    put_as_told: PutAsTold,
    grid: fn(EntityRef<'_>, &str) -> Option<WrittenTiles>,
    lay: fn(&mut EntityWorldMut<'_>, &str, &WrittenTiles),
    copied: fn(&mut World) -> Copies,
    every: fn(&mut World) -> Vec<Entity>,
    has: fn(EntityRef<'_>) -> bool,
    taken: fn(&mut EntityWorldMut<'_>),
    got: fn(EntityRef<'_>, &str) -> Option<Value>,
    set: fn(&mut EntityWorldMut<'_>, &str, &Value) -> Option<std::result::Result<(), Wrong>>,
    with: fn(&Table, &str, &Value) -> std::result::Result<Table, Wrong>,
    within: fn(&Table, &str) -> Option<Value>,
    stirred: fn(&mut World, &mut EntityHashSet),
}

#[derive(Clone, Resource)]
pub struct Registry {
    parts: Parts,
}

impl Registered {
    fn of<T: Part>() -> Self {
        Self {
            name: T::NAME,
            says: T::SAYS,
            fields: T::FIELDS,
            looks: T::LOOKS,
            shown: T::SHOWN,
            steps: T::STEPS,
            checked: |table| T::read(table).map(|_| ()),
            plain: plain::<T>,

            inserted: |table, entity| {
                is_put(entity, T::read(table)?, table);

                Ok(())
            },

            written: written_of::<T>,
            form: form_of::<T>,
            as_told: is_as_told::<T>,

            put_as_told: |entity, table, grids| {
                is_put(entity, T::read_with(table, grids)?, table);

                Ok(())
            },

            grid: |entity, field| entity.get::<T>()?.grid(field).cloned(),

            lay: |entity, field, grid| {
                if let Some(mut part) = entity.get_mut::<T>() {
                    part.lay(field, grid);
                }
            },

            copied: |world| {
                let copies = of_every::<(&T, Option<&Spelt>), _>(world, |(part, spelt)| {
                    (
                        part.clone(),
                        spelt.map(Spelt::fields_of::<T>).unwrap_or_default(),
                    )
                });

                Box::new(move || {
                    copies
                        .into_iter()
                        .map(|(entity, (part, spelt))| (entity, written_as_spelt(&part, spelt)))
                        .collect()
                })
            },

            every: |world| {
                let mut found = world.query_filtered::<Entity, (With<T>, EvenAtRest)>();

                found.iter(world).collect()
            },

            has: |entity| entity.contains::<T>(),

            taken: is_taken::<T>,

            got: |entity, field| entity.get::<T>()?.get(field),
            set: |entity, field, value| {
                let set = entity.get_mut::<T>()?.set(field, value);

                if set.is_ok() {
                    is_set::<T>(entity, field);
                }

                Some(set)
            },

            with: |table, field, value| {
                let mut part = T::read(table)?;

                part.set(field, value)?;

                Ok(written_with(&part, table, field))
            },

            within: |table, field| T::read(table).ok()?.get(field),
            stirred: stirred_among::<T>,
        }
    }

    pub fn version(&self) -> u32 {
        u32::try_from(self.steps.len())
            .unwrap_or(u32::MAX)
            .saturating_add(1)
    }

    fn has_every_field_of(&self, written: &Table) -> bool {
        written
            .keys()
            .all(|key| self.fields.iter().any(|field| field.name == key))
    }

    pub fn check(&self, written: &Table) -> std::result::Result<(), Wrong> {
        (self.checked)(written)
    }

    pub fn plain(&self, table: &Table) -> Option<Table> {
        (self.plain)(table)
    }

    pub fn with(
        &self,
        table: &Table,
        field: &str,
        value: &Value,
    ) -> std::result::Result<Table, Wrong> {
        (self.with)(table, field, value)
    }

    pub fn within(&self, table: &Table, field: &str) -> Option<Value> {
        (self.within)(table, field)
    }

    pub(crate) fn copied(&self, world: &mut World) -> Copies {
        (self.copied)(world)
    }

    pub fn every(&self, world: &mut World) -> Vec<Entity> {
        (self.every)(world)
    }

    pub(crate) fn stirred(&self, world: &mut World, stirred: &mut EntityHashSet) {
        (self.stirred)(world, stirred);
    }

    pub fn is_in(&self, entity: EntityRef<'_>) -> bool {
        (self.has)(entity)
    }

    pub fn written(&self, entity: EntityRef<'_>) -> Option<Table> {
        (self.written)(entity)
    }

    pub fn form(&self, entity: EntityRef<'_>) -> Option<Form> {
        (self.form)(entity)
    }

    pub(crate) fn is_as_told(
        &self,
        entity: EntityRef<'_>,
        table: &Table,
        grids: Option<&Grids>,
    ) -> bool {
        (self.as_told)(entity, table, grids)
    }

    pub(crate) fn put_as_told(
        &self,
        entity: &mut EntityWorldMut<'_>,
        table: &Table,
        grids: Option<&Grids>,
    ) -> std::result::Result<(), Wrong> {
        (self.put_as_told)(entity, table, grids)
    }

    pub fn put_form(
        &self,
        entity: &mut EntityWorldMut<'_>,
        form: &Form,
    ) -> std::result::Result<(), Wrong> {
        self.put_as_told(entity, &form.table, Some(&form.grids))
    }

    pub fn grid(&self, entity: EntityRef<'_>, field: &str) -> Option<WrittenTiles> {
        (self.grid)(entity, field)
    }

    pub fn lay(&self, entity: &mut EntityWorldMut<'_>, field: &str, grid: &WrittenTiles) {
        (self.lay)(entity, field, grid);
    }

    pub fn put(
        &self,
        entity: &mut EntityWorldMut<'_>,
        written: &Table,
    ) -> std::result::Result<(), Wrong> {
        (self.inserted)(written, entity)
    }

    pub fn take_from(&self, entity: &mut EntityWorldMut<'_>) {
        (self.taken)(entity);
    }

    pub fn get(&self, entity: EntityRef<'_>, field: &str) -> Option<Value> {
        (self.got)(entity, field)
    }

    pub fn set(
        &self,
        entity: &mut EntityWorldMut<'_>,
        field: &str,
        value: &Value,
    ) -> Option<std::result::Result<(), Wrong>> {
        (self.set)(entity, field, value)
    }
}

impl Default for Registry {
    fn default() -> Self {
        let empty = Self {
            parts: Parts::new(),
        };

        empty
            .with::<Place>()
            .with::<Model>()
            .with::<Static>()
            .with::<Hidden>()
            .with::<Resting>()
            .with::<KnownAs>()
            .with::<Terrain>()
            .with::<Ground>()
            .with::<Strewn>()
            .with::<Region>()
            .with::<Lamp>()
            .with::<Spot>()
            .with::<View>()
            .with::<Sky>()
            .with::<Fog>()
            .with::<Clouds>()
            .with::<Grain>()
            .with::<Murk>()
            .with::<Patch>()
            .with::<Decal>()
            .with::<Particles>()
            .with::<Effect>()
            .with::<Water>()
            .with::<River>()
            .with::<Road>()
            .with::<Row>()
            .with::<Profile>()
            .with::<Moulding>()
            .with::<Point>()
            .with::<Block>()
            .with::<Wind>()
            .with::<Weather>()
            .with::<Day>()
            .with::<Flat>()
            .with::<Parallax>()
            .with::<Sprite>()
            .with::<Flipbook>()
            .with::<FlatShape>()
            .with::<Tilemap>()
            .with::<Among>()
            .with::<Figure>()
    }
}

impl Registry {
    pub fn entities_named_in<'a>(
        &'a self,
        parts: &'a WrittenParts,
    ) -> impl Iterator<Item = (&'a str, &'a str, Id)> {
        parts
            .iter()
            .filter_map(|(name, table)| Some((self.part(name)?, table)))
            .flat_map(|(part, table)| {
                table
                    .iter()
                    .filter_map(|(key, value)| Some((key.as_str(), value.as_str()?)))
                    .flat_map(move |(key, text)| {
                        let field = part.fields.iter().find(|field| field.name == key);
                        let named = match field.map(|field| field.kind) {
                            None | Some(Kind::Entity) => vec![Id::new(text)],
                            Some(Kind::Entities) => AnyOf::read(text).each().map(Id::new).collect(),
                            Some(_) => Vec::new(),
                        };

                        named
                            .into_iter()
                            .flatten()
                            .map(move |id| (part.name, key, id))
                    })
            })
    }

    #[must_use]
    #[track_caller]
    pub fn with<T: Part>(mut self) -> Self {
        self.register::<T>()
            .unwrap_or_else(|refused| panic!("{refused}"));
        self
    }

    pub fn register<T: Part>(&mut self) -> Result<()> {
        if self.parts.contains_key(T::NAME) {
            return Err(Error::RegisteredTwice { part: T::NAME });
        }

        self.parts.insert(T::NAME, Registered::of::<T>());

        Ok(())
    }

    pub fn part(&self, name: &str) -> Option<&Registered> {
        self.parts.get(name)
    }

    pub fn parts(&self) -> impl Iterator<Item = &Registered> {
        self.parts.values()
    }

    pub(crate) fn only_part_that_could_say(&self, written: &Table) -> Option<&'static str> {
        let mut could = self
            .parts()
            .filter(|part| part.has_every_field_of(written) && (part.checked)(written).is_ok())
            .map(|part| part.name);

        could
            .next()
            .filter(|_| written.len() >= FIELDS_THAT_TELL_A_PART && could.next().is_none())
    }
}
