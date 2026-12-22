use std::collections::{BTreeMap, BTreeSet};

use laurus_scene::{Id, Scene};

use super::{Document, Editing};

pub const PUTS_IN_ORDER: &str = "put in order";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Among {
    #[default]
    ByItsId,
    Before(Id),
    After(Id),
    Last,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toward {
    TheFirst,
    TheLast,
}

fn sequence_with(scene: &Scene, moved: &[Id], under: Option<&Id>, among: &Among) -> Vec<Id> {
    let is_moved: BTreeSet<&Id> = moved.iter().collect();
    let mut siblings = scene.siblings(under);

    let place_of = |id: &Id| siblings.iter().position(|sibling| sibling == id);

    let up_to = match among {
        Among::Before(id) => place_of(id),
        Among::After(id) => place_of(id).map(|place| place + 1),
        Among::ByItsId | Among::Last => None,
    }
    .unwrap_or(siblings.len());

    let at = siblings[..up_to]
        .iter()
        .filter(|sibling| !is_moved.contains(sibling))
        .count();

    siblings.retain(|sibling| !is_moved.contains(sibling));
    siblings.splice(at..at, moved.iter().cloned());

    siblings
}

fn a_step_on(sequence: &mut [Id], moved: &BTreeSet<Id>, toward: Toward) {
    let passes = |here: &Id, there: &Id| moved.contains(here) && !moved.contains(there);

    match toward {
        Toward::TheFirst => {
            for at in 1..sequence.len() {
                if passes(&sequence[at], &sequence[at - 1]) {
                    sequence.swap(at, at - 1);
                }
            }
        }

        Toward::TheLast => {
            for at in (1..sequence.len()).rev() {
                if passes(&sequence[at - 1], &sequence[at]) {
                    sequence.swap(at, at - 1);
                }
            }
        }
    }
}

pub fn sequences_in_order(scene: &Scene, holds: impl Fn(&Id) -> bool) -> Vec<Vec<Id>> {
    scene
        .children()
        .into_values()
        .filter(|siblings| siblings.iter().any(|id| holds(id)))
        .map(|siblings| siblings.into_iter().cloned().collect::<Vec<_>>())
        .filter(|siblings| scene.is_ordered(siblings))
        .collect()
}

pub fn stand_alone_in(scene: &mut Scene, sequence: &[Id]) {
    if !scene.is_ordered(sequence) {
        return;
    }

    let all: BTreeSet<Id> = sequence.iter().cloned().collect();

    scene.takes_orders(sequence.iter().map(|id| (id.clone(), None)).collect());
    scene.takes_orders(scene.orders_to_stand_in(sequence, &all));
}

impl Editing<'_> {
    fn takes_orders(&mut self, orders: Vec<(Id, Option<Id>)>) {
        for (id, order) in orders {
            if let Some(written) = self.entity(&id) {
                written.order = order;
            }
        }
    }

    pub fn stands_among(&mut self, moved: &[Id], under: Option<&Id>, among: &Among) {
        let orders = if *among == Among::ByItsId {
            moved.iter().map(|id| (id.clone(), None)).collect()
        } else {
            let sequence = sequence_with(self.scene, moved, under, among);

            self.scene
                .orders_to_stand_in(&sequence, &moved.iter().cloned().collect())
        };

        self.takes_orders(orders);
    }

    pub fn keeps_in_order(&mut self, sequences: Vec<Vec<Id>>, moved: &BTreeSet<Id>) {
        for sequence in sequences {
            if !self.scene.stand_in(&sequence) {
                self.takes_orders(self.scene.orders_to_stand_in(&sequence, moved));
            }
        }
    }
}

impl Document {
    fn stands_along(&self, id: &Id) -> Vec<[&Id; 2]> {
        let entities = &self.scene.entities;

        let mut along = Vec::new();
        let mut next = entities.get_key_value(id);

        while let Some((id, written)) = next {
            along.push(written.stands_by(id));
            next = written
                .parent
                .as_ref()
                .and_then(|parent| entities.get_key_value(parent));
        }

        along.reverse();
        along
    }

    pub fn as_they_stand(&self, mut ids: Vec<Id>) -> Vec<Id> {
        ids.sort_by_cached_key(|id| self.stands_along(id));
        ids
    }

    pub fn stand_already(&self, ids: &BTreeSet<Id>, under: Option<&Id>, among: &Among) -> bool {
        let entities = &self.scene.entities;
        let tops: BTreeSet<Id> = self.outermost(ids).into_iter().collect();

        if tops.iter().any(|id| self.parent(id) != under) {
            return false;
        }

        let stands_by = |id: &Id| {
            entities
                .get_key_value(id)
                .map(|(id, written)| written.stands_by(id))
        };
        let stood = || tops.iter().filter_map(stands_by);
        let (Some(first), Some(last)) = (stood().min(), stood().max()) else {
            return true;
        };

        let beside = match among {
            Among::ByItsId => return true,
            Among::Last => None,

            Among::Before(beside) | Among::After(beside) => {
                stands_by(beside).filter(|_| self.parent(beside) == under)
            }
        };
        let (from, to) = match (among, beside) {
            (Among::Before(_), Some(beside)) => (first, Some(last.max(beside))),
            (Among::After(_), Some(beside)) => (first.min(beside), Some(last)),
            _ => (first, None),
        };
        let is_on_the_right_side = beside.is_none_or(|beside| {
            tops.contains(beside[1])
                || if matches!(among, Among::Before(_)) {
                    last < beside
                } else {
                    beside < first
                }
        });

        is_on_the_right_side
            && !entities
                .iter()
                .filter(|(_, written)| written.parent.as_ref() == under)
                .map(|(id, written)| written.stands_by(id))
                .any(|by| from < by && to.is_none_or(|to| by < to) && !tops.contains(by[1]))
    }

    pub fn moves_among_its_siblings(&mut self, chosen: &BTreeSet<Id>, toward: Toward) {
        let mut hung: BTreeMap<Option<Id>, BTreeSet<Id>> = BTreeMap::new();

        for id in self.outermost(chosen) {
            if self.scene.entities.contains_key(&id) {
                hung.entry(self.parent(&id).cloned())
                    .or_default()
                    .insert(id);
            }
        }

        let orders: Vec<_> = hung
            .into_iter()
            .flat_map(|(under, moved)| {
                let stood = self.scene.siblings(under.as_ref());
                let mut sequence = stood.clone();

                a_step_on(&mut sequence, &moved, toward);

                if sequence == stood {
                    Vec::new()
                } else {
                    self.scene.orders_to_stand_in(&sequence, &moved)
                }
            })
            .collect();

        self.edit(PUTS_IN_ORDER, None, |editing| editing.takes_orders(orders));
    }
}
