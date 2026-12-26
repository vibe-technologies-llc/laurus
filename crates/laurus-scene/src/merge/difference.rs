use std::collections::BTreeSet;

use super::{
    Over, SLOTS, Stand,
    compared::{Since, as_compared},
    of_the_whole,
};
use crate::{
    id::Id,
    registry::Registry,
    scene::{Scene, Written},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Became {
    Added,
    Removed,
    Changed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Delta {
    pub over: Over,
    pub before: Stand,
    pub after: Stand,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EntityDifference {
    pub id: Id,
    pub became: Became,
    pub deltas: Vec<Delta>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneDifference {
    pub whole: Vec<Delta>,
    pub called: Vec<[Id; 2]>,
    pub no_longer_called: Vec<[Id; 2]>,
    pub entities: Vec<EntityDifference>,
}

fn delta_of(before: &Written, after: &Written, over: Over) -> Delta {
    Delta {
        before: before.stand(&over),
        after: after.stand(&over),
        over,
    }
}

fn differs(delta: &Delta) -> bool {
    !delta.before.is_as(&delta.after)
}

fn deltas(before: &Written, after: &Written) -> Vec<Delta> {
    let hangs_elsewhere = differs(&delta_of(before, after, Over::Parent));

    let mut deltas: Vec<Delta> = SLOTS
        .into_iter()
        .filter(|over| !(hangs_elsewhere && *over == Over::Order))
        .map(|over| delta_of(before, after, over))
        .filter(differs)
        .collect();

    let parts: BTreeSet<&str> = [before, after]
        .into_iter()
        .flat_map(Written::parts_spoken_of)
        .collect();

    for part in parts {
        match after.part_since(before, part) {
            None => {}

            Some(Since::Whole) => {
                deltas.push(delta_of(before, after, Over::Part(part.to_owned())));
            }

            Some(Since::Fields(fields)) => {
                deltas.extend(fields.into_iter().map(|field| {
                    let over = Over::Field {
                        part: part.to_owned(),
                        field,
                    };

                    delta_of(before, after, over)
                }));
            }
        }
    }

    deltas
}

fn entity_difference(
    id: &Id,
    before: Option<&Written>,
    after: Option<&Written>,
) -> Option<EntityDifference> {
    let is_there =
        |written: Option<&Written>| written.map_or(id.is_inside(), |written| !written.is_gone);

    let became = match (is_there(before), is_there(after)) {
        (false, true) => Became::Added,
        (true, false) => Became::Removed,
        _ => Became::Changed,
    };

    let nothing = Written::default();
    let deltas = deltas(before.unwrap_or(&nothing), after.unwrap_or(&nothing));

    (became != Became::Changed || !deltas.is_empty()).then(|| EntityDifference {
        id: id.clone(),
        became,
        deltas,
    })
}

impl SceneDifference {
    pub fn between(before: &Scene, after: &Scene, registry: &Registry) -> Self {
        let [before, after] = [before, after].map(|scene| as_compared(scene, registry));

        let [whole_before, whole_after] =
            [&before, &after].map(|scene| of_the_whole(scene.whole.clone()));

        let ids: BTreeSet<&Id> = before
            .entities
            .keys()
            .chain(after.entities.keys())
            .collect();

        Self {
            whole: deltas(&whole_before, &whole_after),
            called: after.called_anew.lines_not_in(&before.called_anew),
            no_longer_called: before.called_anew.lines_not_in(&after.called_anew),
            entities: ids
                .into_iter()
                .filter_map(|id| {
                    entity_difference(id, before.entities.get(id), after.entities.get(id))
                })
                .collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.whole.is_empty()
            && self.called.is_empty()
            && self.no_longer_called.is_empty()
            && self.entities.is_empty()
    }
}

#[cfg(test)]
mod tests;
