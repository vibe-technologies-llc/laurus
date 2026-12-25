use std::collections::BTreeMap;

use laurus_runtime::Held;
use laurus_scene::{Id, Part as _, Parts, Place, Registered, Registry, Scene, Value, Written};

use super::{Document, tidied};
use crate::error::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hung {
    AsWritten,
    FromAnother(Option<Id>),
    FromWhatTheSceneLacks(Option<Id>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Beside {
    pub hung: Hung,
    pub variables: BTreeMap<String, Value>,
    before: Written,
    now: Written,
}

fn hung(scene: &Scene, id: &Id, before: &Written, held: &Held) -> Hung {
    let parent = &held.written.parent;

    if held.hangs_from_the_nameless {
        return Hung::FromWhatTheSceneLacks(None);
    }

    if *parent == before.parent {
        return Hung::AsWritten;
    }

    let mut above = parent.as_ref();
    let mut depth = 0;

    while let Some(one) = above {
        let Some(written) = scene.entities.get(one).filter(|_| one != id) else {
            return Hung::FromWhatTheSceneLacks(parent.clone());
        };

        depth += 1;

        if depth > laurus_scene::DEEPEST {
            return Hung::FromWhatTheSceneLacks(parent.clone());
        }

        above = written.parent.as_ref();
    }

    Hung::FromAnother(parent.clone())
}

fn parts_now(registry: &Registry, before: &Parts, held: Parts) -> Parts {
    held.into_iter()
        .map(|(name, held)| {
            let same = before.get(&name).filter(|before| {
                registry
                    .part(&name)
                    .and_then(|part| part.plain(before))
                    .is_some_and(|plain| plain == held)
            });
            let table = same.cloned().unwrap_or(held);

            (name, table)
        })
        .collect()
}

impl Beside {
    fn of(document: &Document, id: &Id, held: Held, is_held_by_a_joint: bool) -> Option<Self> {
        let before = document.scene.entities.get(id)?.clone();
        let hung = hung(&document.scene, id, &before, &held);
        let Held {
            written: mut held,
            variables,
            ..
        } = held;

        if let (Some(was), Some(is)) = (before.part::<Place>(), held.part::<Place>()) {
            held.put(&tidied(&was, &is));
        }

        if is_held_by_a_joint || matches!(hung, Hung::FromWhatTheSceneLacks(_)) {
            match before.parts.get(Place::NAME) {
                Some(place) => held.parts.insert(Place::NAME.to_owned(), place.clone()),
                None => held.parts.remove(Place::NAME),
            };
        }

        Some(Self {
            now: Written {
                name: held.name,
                parent: match &hung {
                    Hung::FromAnother(parent) => parent.clone(),
                    Hung::AsWritten | Hung::FromWhatTheSceneLacks(_) => before.parent.clone(),
                },
                parts: parts_now(&document.registry, &before.parts, held.parts),
                ..before.clone()
            },
            hung,
            variables,
            before,
        })
    }

    fn of_the_whole(document: &Document, held: Parts) -> Self {
        let before = Written {
            parts: document.scene.whole.clone(),
            ..Written::default()
        };

        Self {
            hung: Hung::AsWritten,
            variables: BTreeMap::new(),
            now: Written {
                parts: parts_now(&document.registry, &before.parts, held),
                ..Written::default()
            },
            before,
        }
    }

    pub fn differs(&self) -> bool {
        self.before != self.now
    }

    pub fn named(&self) -> Option<Option<&str>> {
        (self.before.name != self.now.name).then_some(self.now.name.as_deref())
    }

    fn may_be_taken_alone(&self, part: &str) -> bool {
        part != Place::NAME || self.hung == Hung::AsWritten
    }

    pub fn field(&self, part: &Registered, field: &str) -> Option<Value> {
        if !self.may_be_taken_alone(part.name) {
            return None;
        }

        let before = part.within(self.before.parts.get(part.name)?, field);
        let now = part.within(self.now.parts.get(part.name)?, field)?;

        (before.as_ref() != Some(&now)).then_some(now)
    }

    pub fn fields_that_differ(&self, part: &Registered) -> usize {
        part.fields
            .iter()
            .filter(|field| self.field(part, field.name).is_some())
            .count()
    }

    pub fn is_gone(&self, part: &str) -> bool {
        self.before.parts.contains_key(part) && !self.now.parts.contains_key(part)
    }

    pub fn added(&self) -> impl Iterator<Item = &str> {
        self.now
            .parts
            .keys()
            .filter(|part| !self.before.parts.contains_key(*part))
            .map(String::as_str)
    }

    pub fn with_the_field(&self, part: &Registered, field: &str, value: &Value) -> Option<Written> {
        let table = part
            .with(self.before.parts.get(part.name)?, field, value)
            .ok()?;
        let mut written = self.before.clone();

        written.parts.insert(part.name.to_owned(), table);

        Some(written)
    }

    pub fn with_the_part(&self, part: &str) -> Written {
        let mut written = self.before.clone();

        match self.now.parts.get(part) {
            Some(table) => written.parts.insert(part.to_owned(), table.clone()),
            None => written.parts.remove(part),
        };

        written
    }

    pub fn with_everything(&self) -> Written {
        self.now.clone()
    }
}

impl Document {
    pub fn beside(&self, id: &Id, held: Held, is_held_by_a_joint: bool) -> Option<Beside> {
        Beside::of(self, id, held, is_held_by_a_joint)
    }

    pub fn beside_the_whole(&self, held: Parts) -> Beside {
        Beside::of_the_whole(self, held)
    }

    pub fn keeps(&mut self, kept: impl IntoIterator<Item = (Option<Id>, Written)>) -> Result<()> {
        self.taking_from_the_game(|document| {
            document.edit("keep what the game has", None, |editing| {
                for (id, written) in kept {
                    match id {
                        Some(id) => editing.put(&id, written),
                        None => *editing.whole() = written.parts,
                    }
                }
            });
        });

        self.scene.is_a_forest().map_err(|source| {
            self.undo();
            self.forgets_what_was_undone();

            Error::Runtime {
                source: Box::new(laurus_runtime::Error::Placing { source }),
            }
        })
    }
}
