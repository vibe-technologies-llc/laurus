use std::collections::{BTreeMap, BTreeSet};

use toml::{Table, Value};

use crate::{
    error::{Error, Result},
    id::Id,
    registry::Registry,
    scene::{Parts, Reading, Scene, Written},
};

const KIND: &str = "save";
const VERSIONS: &str = "versions";
const WHOLE: &str = "whole";
const ENTITIES: &str = "entities";
const GONE: &str = "gone";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    whole: Parts,
    entities: BTreeMap<Id, Written>,
    gone: BTreeSet<Id>,
}

fn table_of(table: &mut Table, key: &str) -> Result<Table> {
    match table.remove(key) {
        None => Ok(Table::new()),
        Some(Value::Table(table)) => Ok(table),
        Some(_) => Err(Error::NotOfItsKind { kind: KIND }),
    }
}

impl Changes {
    pub fn speak_of(written: &Table, id: &Id) -> bool {
        written
            .get(ENTITIES)
            .and_then(Value::as_table)
            .is_some_and(|entities| entities.contains_key(id.as_str()))
    }

    pub fn between(before: &Scene, after: &Scene) -> Self {
        Self {
            whole: after.whole.clone(),
            entities: after
                .entities
                .iter()
                .filter(|(id, written)| before.entities.get(id) != Some(written))
                .map(|(id, written)| (id.clone(), written.clone()))
                .collect(),
            gone: before
                .entities
                .keys()
                .filter(|id| !after.entities.contains_key(id))
                .cloned()
                .collect(),
        }
    }

    pub const fn whole(&self) -> &Parts {
        &self.whole
    }

    pub const fn entities(&self) -> &BTreeMap<Id, Written> {
        &self.entities
    }

    pub const fn gone(&self) -> &BTreeSet<Id> {
        &self.gone
    }

    #[must_use]
    pub fn with_whole(self, whole: Parts) -> Self {
        Self { whole, ..self }
    }

    #[must_use]
    pub fn called_anew(self, anew: impl Fn(&Id) -> Id, after: &Scene) -> Self {
        Self {
            whole: self.whole,
            entities: self
                .entities
                .into_iter()
                .map(|(id, written)| {
                    let id = anew(&id);
                    let written = after.entities.get(&id).cloned().unwrap_or(written);

                    (id, written)
                })
                .collect(),
            gone: self.gone.iter().map(anew).collect(),
        }
    }

    pub fn made_to(self, mut scene: Scene) -> Result<Scene> {
        scene.whole = self.whole;
        scene.entities.retain(|id, _| !self.gone.contains(id));
        scene.entities.extend(self.entities);

        let held: BTreeSet<Id> = scene.entities.keys().cloned().collect();

        for written in scene.entities.values_mut() {
            written.parent = written.parent.take().filter(|parent| held.contains(parent));
        }

        scene.is_a_forest()?;

        Ok(scene)
    }

    pub fn read(mut table: Table, registry: &Registry) -> Result<Self> {
        let reading = Reading::of(registry, table_of(&mut table, VERSIONS)?, KIND)?;
        let whole = table_of(&mut table, WHOLE)?;
        let entities = table_of(&mut table, ENTITIES)?;
        let gone = match table.remove(GONE) {
            None => Vec::new(),
            Some(Value::Array(gone)) => gone,
            Some(_) => return Err(Error::NotOfItsKind { kind: KIND }),
        };

        Ok(Self {
            whole: whole
                .into_iter()
                .map(|(name, written)| Ok((name.clone(), reading.part(KIND, &name, written)?)))
                .collect::<Result<_>>()?,
            entities: entities
                .into_iter()
                .map(|(key, written)| reading.entity(&key, written))
                .collect::<Result<_>>()?,
            gone: gone
                .iter()
                .map(|id| {
                    let text = id.as_str().unwrap_or_default();

                    Id::new(text).ok_or_else(|| Error::NotAnId {
                        text: text.to_owned(),
                    })
                })
                .collect::<Result<_>>()?,
        })
    }

    pub fn written(&self, registry: &Registry) -> Table {
        let versions: Table = self
            .entities
            .values()
            .map(|written| &written.parts)
            .chain([&self.whole])
            .flat_map(Parts::keys)
            .filter_map(|name| registry.part(name))
            .map(|part| (part.name.to_owned(), part.version().into()))
            .collect();

        Table::from_iter([
            (
                GONE.to_owned(),
                Value::Array(self.gone.iter().map(|id| id.as_str().into()).collect()),
            ),
            (VERSIONS.to_owned(), Value::Table(versions)),
            (
                WHOLE.to_owned(),
                Value::Table(
                    self.whole
                        .iter()
                        .map(|(name, table)| (name.clone(), Value::Table(table.clone())))
                        .collect(),
                ),
            ),
            (
                ENTITIES.to_owned(),
                Value::Table(
                    self.entities
                        .iter()
                        .map(|(id, written)| (id.to_string(), Value::Table(written.as_table())))
                        .collect(),
                ),
            ),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::Changes;
    use crate::{
        id::Id,
        parts::{Lamp, Place},
        registry::Registry,
        scene::{Scene, Written},
    };

    fn id(text: &str) -> Id {
        Id::new(text).expect("an id")
    }

    fn at(x: f64) -> Written {
        Written::default().with(&Place {
            at: [x, 0.0, 0.0],
            ..Place::default()
        })
    }

    fn scene(entities: &[(&str, Written)]) -> Scene {
        Scene {
            entities: entities
                .iter()
                .map(|(name, written)| (id(name), written.clone()))
                .collect(),
            ..Scene::default()
        }
    }

    #[test]
    fn what_changed_is_read_again_and_made_to_the_scene_as_it_is_now() {
        let registry = Registry::default();
        let hung = |x| Written {
            parent: Some(id("hook")),
            ..at(x)
        };
        let before = scene(&[
            ("box", at(0.0)),
            ("gone", at(0.0)),
            ("hook", at(1.0)),
            ("hut/lamp", hung(2.0)),
        ]);
        let after = scene(&[
            (
                "box",
                Written {
                    order: Some(id("i")),
                    ..at(5.0)
                },
            ),
            ("hook", at(1.0)),
            ("hut/lamp", hung(3.0).with(&Lamp::default())),
            ("made-1", at(7.0)),
        ]);

        let changes = Changes::between(&before, &after);
        let again = Changes::read(changes.written(&registry), &registry).expect("changes");

        assert_eq!(again, changes);
        assert_eq!(again.clone().made_to(before).expect("a scene"), after);

        let newer = scene(&[("box", at(0.0)), ("gone", at(0.0)), ("tree", at(9.0))]);
        let made = again.made_to(newer).expect("a scene");

        assert_eq!(made.entities.len(), 4);
        assert_eq!(made.entities[&id("hut/lamp")].parent, None);
        assert!(made.entities.contains_key(&id("tree")));
        assert_eq!(made.entities[&id("box")], after.entities[&id("box")]);
    }
}
