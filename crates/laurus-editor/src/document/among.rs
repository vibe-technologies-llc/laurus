use std::collections::{BTreeMap, BTreeSet};

use laurus_scene::{Id, Scene, Written};
use toml::Value;

use super::{Document, Editing};

const PANEL: &str = "panel";
const RANK: &str = "rank";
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

type Ranks = Vec<(Id, Option<Value>)>;

fn number_of(rank: Option<&Value>) -> f64 {
    rank.and_then(|rank| {
        rank.as_float()
            .or_else(|| rank.as_integer().map(|rank| rank as f64))
    })
    .unwrap_or_default()
}

fn rank_of<'a>(scene: &'a Scene, id: &Id) -> Option<Option<&'a Value>> {
    let panel = scene.entities.get(id)?.parts.get(PANEL)?;

    Some(panel.get(RANK))
}

fn ranks_as_of(scene: &Scene, beside: impl IntoIterator<Item = (Id, Id)>) -> Ranks {
    beside
        .into_iter()
        .filter_map(|(id, neighbour)| {
            let (held, taken) = (rank_of(scene, &id)?, rank_of(scene, &neighbour)?);

            let differs = number_of(held).total_cmp(&number_of(taken)).is_ne();

            differs.then(|| (id, taken.cloned()))
        })
        .collect()
}

fn ranks_among(scene: &Scene, sequence: &[Id], moved: &[Id], among: &Among) -> Ranks {
    let stays = |id: &&Id| !moved.contains(id) && rank_of(scene, id).is_some();
    let first = sequence.iter().position(|id| moved.contains(id));
    let (before, after) = sequence.split_at(first.unwrap_or(sequence.len()));

    let nearest_before = || before.iter().rfind(stays);
    let nearest_after = || after.iter().find(stays);

    let neighbour = match among {
        Among::ByItsId => None,
        Among::Before(_) => nearest_after().or_else(nearest_before),
        Among::After(_) => nearest_before().or_else(nearest_after),

        Among::Last => sequence.iter().filter(stays).max_by(|one, other| {
            let number = |id: &Id| number_of(rank_of(scene, id).flatten());

            number(one).total_cmp(&number(other))
        }),
    };

    let beside = neighbour
        .into_iter()
        .flat_map(|neighbour| moved.iter().map(|id| (id.clone(), neighbour.clone())));

    ranks_as_of(scene, beside)
}

fn ranks_beside(scene: &Scene, moved: &[Id], under: Option<&Id>) -> Ranks {
    let siblings = scene.siblings(under);
    let stays = |id: &&Id| !moved.contains(id) && rank_of(scene, id).is_some();

    let beside = moved.iter().filter_map(|id| {
        let at = siblings.iter().position(|sibling| sibling == id)?;
        let (before, after) = siblings.split_at(at);

        let neighbour = before
            .iter()
            .rfind(stays)
            .or_else(|| after.iter().find(stays))?;

        Some((id.clone(), neighbour.clone()))
    });

    ranks_as_of(scene, beside)
}

fn ranks_of_a_step(scene: &Scene, stood: &[Id], sequence: &[Id], moved: &BTreeSet<Id>) -> Ranks {
    let place_in = |among: &[Id], id: &Id| among.iter().position(|other| other == id);

    let beside = moved.iter().filter_map(|id| {
        let (from, to) = (place_in(stood, id)?, place_in(sequence, id)?);

        let passed = sequence
            .iter()
            .enumerate()
            .filter(|(_, other)| !moved.contains(*other) && rank_of(scene, other).is_some())
            .filter(|(at, other)| {
                place_in(stood, other).is_some_and(|stood| (stood < from) != (*at < to))
            })
            .min_by_key(|(at, _)| at.abs_diff(to));

        passed.map(|(_, passed)| (id.clone(), passed.clone()))
    });

    ranks_as_of(scene, beside)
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

    fn takes_ranks(&mut self, ranks: Ranks) {
        for (id, rank) in ranks {
            let panel = self
                .entity(&id)
                .and_then(|written: &mut Written| written.parts.get_mut(PANEL));

            match (panel, rank) {
                (Some(panel), Some(rank)) => _ = panel.insert(RANK.to_owned(), rank),
                (Some(panel), None) => _ = panel.remove(RANK),
                (None, _) => {}
            }
        }
    }

    pub fn stands_among(&mut self, moved: &[Id], under: Option<&Id>, among: &Among) {
        if *among == Among::ByItsId {
            self.takes_orders(moved.iter().map(|id| (id.clone(), None)).collect());

            return;
        }

        let sequence = sequence_with(self.scene, moved, under, among);
        let orders = self
            .scene
            .orders_to_stand_in(&sequence, &moved.iter().cloned().collect());
        let ranks = ranks_among(self.scene, &sequence, moved, among);

        self.takes_orders(orders);
        self.takes_ranks(ranks);
    }

    pub fn hangs_by_its_id(&mut self, moved: &[Id], under: Option<&Id>) {
        self.stands_among(moved, under, &Among::ByItsId);

        let ranks = ranks_beside(self.scene, moved, under);

        self.takes_ranks(ranks);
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

        let would_take_another_rank = || {
            let tops = self.as_they_stand(tops.iter().cloned().collect());
            let sequence = sequence_with(&self.scene, &tops, under, among);

            !ranks_among(&self.scene, &sequence, &tops, among).is_empty()
        };

        is_on_the_right_side
            && !would_take_another_rank()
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

        let mut orders = Vec::new();
        let mut ranks = Vec::new();

        for (under, moved) in hung {
            let stood = self.scene.siblings(under.as_ref());
            let mut sequence = stood.clone();

            a_step_on(&mut sequence, &moved, toward);

            if sequence != stood {
                orders.extend(self.scene.orders_to_stand_in(&sequence, &moved));
                ranks.extend(ranks_of_a_step(&self.scene, &stood, &sequence, &moved));
            }
        }

        self.edit(PUTS_IN_ORDER, None, |editing| {
            editing.takes_orders(orders);
            editing.takes_ranks(ranks);
        });
    }
}
