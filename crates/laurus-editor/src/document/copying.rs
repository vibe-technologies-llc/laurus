use std::collections::{BTreeMap, BTreeSet};

use laurus_scene::{
    AnyOf, CopiedPart, Form, Id, Kind, Parts, Piece, Registered, Said, Written, names_anew_in,
};
use toml::Table;

use super::{Document, PARTS_OF_THE_WHOLE};
use crate::error::{Error, Result};

const PASTES: &str = "paste a part";
const PUTS_BACK: &str = "put back as made";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pasted {
    pub part: &'static str,
    pub onto: usize,
    pub left_out: Vec<Id>,
    pub unsaid: BTreeSet<Id>,
}

enum AsMade {
    AsThePrefabGivesIt { placed: Id, pieces: Vec<Piece> },
    AsTheEngineHasIt,
}

impl Document {
    pub fn copied_part(&self, id: Option<&Id>, part: &str) -> Option<String> {
        let table = match id {
            Some(id) => self.scene.entities.get(id)?.form(part)?.as_text(),
            None => self.scene.whole.get(part)?.clone(),
        };
        let copied = CopiedPart {
            name: part.to_owned(),
            table,
        };

        Some(copied.written(&self.registry))
    }

    pub fn pastes_part(&mut self, ids: &BTreeSet<Id>, text: &str) -> Result<Pasted> {
        let copied =
            CopiedPart::read(text, &self.registry).map_err(|source| Error::PastingAPart {
                source: Box::new(source),
            })?;
        let Some(known) = self.registry.part(&copied.name).copied() else {
            return Err(Error::NoSuchPart { name: copied.name });
        };

        let is_of_the_whole = PARTS_OF_THE_WHOLE.contains(&known.name);

        if ids.is_empty() && !is_of_the_whole {
            return Err(Error::PartOfAnEntity { part: known.name });
        }

        let mut pasted = Pasted {
            part: known.name,
            onto: 0,
            left_out: Vec::new(),
            unsaid: BTreeSet::new(),
        };
        let mut takes: Vec<(Option<Id>, Table)> = Vec::new();

        if ids.is_empty() {
            let table = self.as_said_to(None, &known, &copied.table, &mut pasted.unsaid);

            takes.push((None, table));
        }

        for id in ids {
            if is_of_the_whole {
                pasted.left_out.push(id.clone());
            } else if self.scene.entities.contains_key(id) {
                let table = self.as_said_to(Some(id), &known, &copied.table, &mut pasted.unsaid);

                takes.push((Some(id.clone()), table));
            }
        }

        pasted.onto = takes.len();

        self.edit(PASTES, None, |editing| {
            for (id, table) in takes {
                let Some(id) = id else {
                    editing.whole().insert(known.name.to_owned(), table);
                    continue;
                };

                if let Some(written) = editing.entity(&id) {
                    written.holds(known.name, Some(Form::of_text(table)));
                }
            }
        });

        Ok(pasted)
    }

    fn as_said_to(
        &self,
        asking: Option<&Id>,
        known: &Registered,
        table: &Table,
        unsaid: &mut BTreeSet<Id>,
    ) -> Table {
        let mut table = table.clone();
        let naming = known
            .fields
            .iter()
            .filter(|field| matches!(field.kind, Kind::Entity | Kind::Entities));

        for field in naming {
            let Some(said) = table.get(field.name).and_then(toml::Value::as_str) else {
                continue;
            };

            let is_here = |id: &Id| {
                id.may_mean_to(asking)
                    .any(|meant| self.scene.entities.contains_key(&meant))
            };
            let missing: BTreeMap<String, Id> = AnyOf::read(said)
                .each()
                .filter_map(|said| Some((said.to_owned(), Id::new(said)?)))
                .filter(|(_, id)| !is_here(id))
                .collect();

            names_anew_in(&mut table, field.name, |said| {
                missing.contains_key(said).then(String::new)
            });
            unsaid.extend(missing.into_values());
        }

        table
    }

    pub fn differs_as_made(&self, ids: &BTreeSet<Id>, part: &str) -> bool {
        self.put_back_of(ids, part)
            .is_ok_and(|back| !back.is_empty())
    }

    pub fn puts_back_as_made(&mut self, ids: &BTreeSet<Id>, part: &str) -> Result<usize> {
        let back = self.put_back_of(ids, part)?;
        let put_back = back.len();
        let before = self.last_deed();

        self.as_one(|document| {
            let mut of_the_prefabs: BTreeMap<Id, Vec<Piece>> = BTreeMap::new();
            let mut of_their_own = Vec::new();

            for (id, as_made) in back {
                match as_made {
                    AsMade::AsThePrefabGivesIt { placed, pieces } => {
                        of_the_prefabs.entry(placed).or_default().extend(pieces);
                    }

                    AsMade::AsTheEngineHasIt => of_their_own.push(id),
                }
            }

            for (placed, pieces) in of_the_prefabs {
                document.takes_back_what_differs(&placed, &pieces)?.ok();
            }

            document.empties(part, of_their_own);

            Ok::<_, Error>(())
        })?;

        if self.last_deed() != before
            && let Some(deed) = self.done.back_mut()
        {
            deed.named = PUTS_BACK.into();
        }

        Ok(put_back)
    }

    fn empties(&mut self, part: &str, ids: Vec<Option<Id>>) {
        self.edit(PUTS_BACK, None, |editing| {
            for id in ids {
                let Some(id) = id else {
                    editing.whole().insert(part.to_owned(), Table::new());
                    continue;
                };

                if let Some(written) = editing.entity(&id) {
                    written.holds(part, Some(Form::default()));
                }
            }
        });
    }

    fn put_back_of(&self, ids: &BTreeSet<Id>, part: &str) -> Result<Vec<(Option<Id>, AsMade)>> {
        if ids.is_empty() {
            let differs = self
                .scene
                .whole
                .get(part)
                .is_some_and(|table| self.differs_from_the_engine(part, table));

            return Ok(differs
                .then_some((None, AsMade::AsTheEngineHasIt))
                .into_iter()
                .collect());
        }

        let mut back = Vec::new();

        for id in ids {
            if let Some(as_made) = self.how_to_put_back(id, part)? {
                back.push((Some(id.clone()), as_made));
            }
        }

        Ok(back)
    }

    fn how_to_put_back(&self, id: &Id, part: &str) -> Result<Option<AsMade>> {
        let Some(form) = self
            .scene
            .entities
            .get(id)
            .and_then(|written| written.form(part))
        else {
            return Ok(None);
        };

        let placed = self
            .scene
            .outermost_placed(id)
            .filter(|placed| placed != id);

        if let Some(placed) = placed {
            let differing = self.differing(&placed, Some(id))?;

            let Some(differs) = differing.get(id) else {
                return Ok(None);
            };

            if differs.said.as_ref().is_some_and(|said| has(said, part)) {
                let pieces: Vec<Piece> = differs
                    .says()
                    .into_iter()
                    .filter(|said| is_of(said, part))
                    .map(|said| Piece::Of(id.clone(), said))
                    .collect();

                return Ok(
                    (!pieces.is_empty()).then_some(AsMade::AsThePrefabGivesIt { placed, pieces })
                );
            }
        }

        let differs = !form.grids.0.is_empty() || self.differs_from_the_engine(part, &form.table);

        Ok(differs.then_some(AsMade::AsTheEngineHasIt))
    }

    fn differs_from_the_engine(&self, part: &str, table: &Table) -> bool {
        self.registry
            .part(part)
            .is_some_and(|known| known.plain(table) != known.plain(&Table::new()))
    }

    pub fn parts_of_what_is(&self, id: Option<&Id>) -> Vec<&'static str> {
        let held: Option<&Parts> = match id {
            Some(id) => self
                .scene
                .entities
                .get(id)
                .map(|written: &Written| &written.parts),
            None => Some(&self.scene.whole),
        };

        held.into_iter()
            .flat_map(Parts::keys)
            .filter_map(|name| Some(self.registry.part(name)?.name))
            .collect()
    }
}

fn has(said: &Written, part: &str) -> bool {
    said.parts.contains_key(part)
}

fn is_of(said: &Said, part: &str) -> bool {
    match said {
        Said::Part { part: of } | Said::Field { part: of, .. } => of == part,
        Said::Name | Said::From | Said::Parent | Said::Order | Said::Gone => false,
    }
}

#[cfg(test)]
mod tests;
