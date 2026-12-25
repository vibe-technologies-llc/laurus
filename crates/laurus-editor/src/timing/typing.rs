use std::collections::BTreeSet;

use laurus_runtime::{Lane, Moment};
use laurus_scene::{Id, Keyed, Keys, Parts, Value};

use super::{SETS_A_KEY, changed, exact, found, keying::with_a_key, kind_of, puts};
use crate::document::{Document, Hand};

#[derive(Clone, Debug)]
struct Drives {
    of: Option<Id>,
    part: String,
    field: String,
    lane: Id,
    keys: Keys,
    is: Value,
}

#[derive(Clone, Debug)]
pub struct AtTheMoment {
    pub at: f64,
    drives: Vec<Drives>,
}

fn value_of(document: &Document, parts: &Parts, part: &str, field: &str) -> Option<Value> {
    document
        .registry()
        .part(part)?
        .within(parts.get(part)?, field)
}

impl AtTheMoment {
    pub fn of(document: &Document, moment: &Moment, chosen: &BTreeSet<Id>) -> Self {
        let scene = document.scene();
        let at = exact(moment.seconds);
        let mut drives: Vec<Drives> = Vec::new();

        for (lane, written) in &scene.entities {
            if written.parent.as_ref() != Some(&moment.cutscene) {
                continue;
            }

            let driven = written.part::<Lane>().and_then(|said| {
                let (of, parts) = if said.of.is_empty() {
                    (None, chosen.is_empty().then_some(&scene.whole)?)
                } else {
                    let (of, written) = found(document, lane, &said.of)?;

                    (chosen.contains(&of).then_some(of), &written.parts)
                };

                if of.is_none() && !chosen.is_empty() {
                    return None;
                }

                let (part, field) = said.sets.split_once('.')?;
                let keys = Keys::read(&said.keys).ok()?;

                let of_the_scene = || {
                    value_of(document, parts, part, field).filter(|value| *value != Value::Nothing)
                };
                let kind = kind_of(document, &said.sets);

                let is = keys
                    .held_at(at, kind)
                    .map(|is| is.value())
                    .or_else(of_the_scene)
                    .or_else(|| Some(keys.get(0)?.is.value()))?;

                parts.contains_key(part).then(|| Drives {
                    of,
                    part: part.to_owned(),
                    field: field.to_owned(),
                    lane: lane.clone(),
                    keys,
                    is,
                })
            });

            if let Some(driven) = driven {
                drives.retain(|drives| {
                    (&drives.of, &drives.part, &drives.field)
                        != (&driven.of, &driven.part, &driven.field)
                });
                drives.push(driven);
            }
        }

        Self { at, drives }
    }

    pub const fn drives_nothing(&self) -> bool {
        self.drives.is_empty()
    }

    fn driving(&self, part: &str, field: &str) -> impl Iterator<Item = &Drives> {
        self.drives
            .iter()
            .filter(move |drives| drives.part == part && drives.field == field)
    }

    pub fn lane_of(&self, part: &str, field: &str) -> Option<&Id> {
        self.driving(part, field).map(|drives| &drives.lane).next()
    }

    pub fn as_it_has(&self, document: &Document, of: Option<&Id>, parts: &Parts) -> Parts {
        let mut parts = parts.clone();

        for drives in self.drives.iter().filter(|drives| drives.of.as_ref() == of) {
            let has = document
                .registry()
                .part(&drives.part)
                .zip(parts.get(&drives.part))
                .and_then(|(known, table)| known.with(table, &drives.field, &drives.is).ok());

            if let Some(table) = has {
                parts.insert(drives.part.clone(), table);
            }
        }

        parts
    }

    pub fn is_typed(
        &self,
        document: &mut Document,
        chosen: &BTreeSet<Id>,
        (part, field, value): (&str, &str, &Value),
        (at, hand): (f64, Hand),
    ) -> bool {
        let Some(is) = Keyed::of(value).filter(|_| self.lane_of(part, field).is_some()) else {
            return false;
        };
        let keyed = self.driving(part, field).filter_map(|drives| {
            let written = document.scene().entities.get(&drives.lane)?;

            Some((
                drives.lane.clone(),
                with_a_key(written, &drives.keys, at, is.clone())?,
            ))
        });

        let is_driven = |id: &&Id| {
            self.driving(part, field)
                .any(|drives| drives.of.as_ref() == Some(id))
        };
        let said = chosen.iter().filter(|id| !is_driven(id)).filter_map(|id| {
            Some((
                id.clone(),
                changed(document, id, part, &[(field, value.clone())])?,
            ))
        });

        let all = keyed.chain(said).collect();

        puts(document, SETS_A_KEY, Some(hand), all);

        true
    }
}

#[cfg(test)]
mod tests;
