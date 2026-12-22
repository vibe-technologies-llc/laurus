use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::component::Component;

use crate::{
    id::{Id, WITHIN},
    scene::{Scene, Written},
};

const LETTERS_IT_MAY_END_IN: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
const FIRST_LETTER: u8 = b'-';

#[derive(Clone, Debug, PartialEq, Eq, Component)]
pub struct Order(pub Id);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Finds {
    WhatItHasFirst,
    AllAnew,
}

#[derive(Clone)]
struct Stood {
    id: Id,
    by: Id,
    is_moved: bool,
}

fn letters_between(lower: Option<u8>, upper: Option<u8>) -> &'static [u8] {
    let from = lower.map_or(0, |lower| {
        LETTERS_IT_MAY_END_IN.partition_point(|letter| *letter <= lower)
    });
    let to = upper.map_or(LETTERS_IT_MAY_END_IN.len(), |upper| {
        LETTERS_IT_MAY_END_IN.partition_point(|letter| *letter < upper)
    });

    LETTERS_IT_MAY_END_IN.get(from..to).unwrap_or_default()
}

fn text_between(lower: Option<&[u8]>, upper: Option<&[u8]>) -> Option<String> {
    let is_before_the_first = lower.is_none() && upper.is_some();
    let is_after_the_last = lower.is_some() && upper.is_none();

    let mut lower = lower.unwrap_or_default();
    let mut upper = upper;
    let mut found = String::new();

    loop {
        let low = lower.first().copied();
        let high = match upper {
            Some(upper) => Some(*upper.first()?),
            None => None,
        };

        if let (Some(low), Some(high), Some(rest)) = (low, high, upper)
            && low == high
        {
            found.push(char::from(low));
            lower = &lower[1..];
            upper = Some(&rest[1..]);

            continue;
        }

        let free = letters_between(low, high);
        let letter = if is_before_the_first {
            free.last()
        } else if is_after_the_last {
            free.first()
        } else {
            free.get(free.len() / 2)
        };

        if let Some(letter) = letter {
            found.push(char::from(*letter));

            return Some(found);
        }

        let begins_the_upper = high.filter(|high| {
            LETTERS_IT_MAY_END_IN.contains(high) && upper.is_some_and(|upper| upper.len() > 1)
        });

        if let Some(high) = begins_the_upper {
            found.push(char::from(high));

            return Some(found);
        }

        if let Some(low) = low {
            found.push(char::from(low));
            lower = &lower[1..];
            upper = None;
        } else {
            upper = upper
                .filter(|upper| upper.first() == Some(&FIRST_LETTER))
                .map(|upper| &upper[1..]);
            found.push(char::from(FIRST_LETTER));
        }
    }
}

fn between(lower: Option<&Id>, upper: Option<&Id>) -> Option<Id> {
    let is_in_order = lower.zip(upper).is_none_or(|(lower, upper)| lower < upper);

    if !is_in_order {
        return None;
    }

    let scope = match (lower, upper) {
        (Some(one), None) | (None, Some(one)) => one
            .around()
            .next()
            .map(|around| format!("{around}{WITHIN}"))
            .unwrap_or_default(),
        _ => String::new(),
    };
    let within = |id: &Id| id.as_str().as_bytes()[scope.len()..].to_vec();
    let [lower, upper] = [lower, upper].map(|bound| bound.map(within));

    let text = text_between(lower.as_deref(), upper.as_deref())?;

    Id::new(&format!("{scope}{text}"))
}

impl Stood {
    fn stands_between(&self, lower: Option<&Id>, upper: Option<&Id>, finds: Finds) -> Option<Id> {
        let fits = |by: &&Id| {
            finds == Finds::WhatItHasFirst
                && lower.is_none_or(|lower| lower < *by)
                && upper.is_none_or(|upper| *by < upper)
        };
        let liked = if self.is_moved {
            [&self.id, &self.by]
        } else {
            [&self.by, &self.id]
        };

        liked
            .into_iter()
            .find(fits)
            .cloned()
            .or_else(|| between(lower, upper))
    }
}

fn stood_between(
    run: &[Stood],
    lower: Option<&Id>,
    upper: Option<&Id>,
    finds: Finds,
) -> Option<Vec<Id>> {
    let (before, rest) = run.split_at(run.len() / 2);
    let Some((middle, after)) = rest.split_first() else {
        return Some(Vec::new());
    };

    let by = middle.stands_between(lower, upper, finds)?;
    let mut stood = stood_between(before, lower, Some(&by), finds)?;
    let after = stood_between(after, Some(&by), upper, finds)?;

    stood.push(by);
    stood.extend(after);

    Some(stood)
}

fn past_the_moved(all: &[Stood], from: usize) -> usize {
    all.iter()
        .skip(from)
        .position(|one| !one.is_moved)
        .map_or(all.len(), |moved| from + moved)
}

fn makes_room(all: &mut [Stood], from: usize) -> usize {
    let ends = past_the_moved(all, from);
    let mut reach = 0;

    let (window, stood) = loop {
        let is_all = reach >= all.len();
        let windows = if is_all {
            [0..all.len(), 0..all.len()]
        } else {
            [
                from..past_the_moved(all, ends + reach),
                from.saturating_sub(reach)..ends,
            ]
        };

        let found = [Finds::WhatItHasFirst, Finds::AllAnew]
            .into_iter()
            .flat_map(|finds| windows.iter().map(move |window| (finds, window)))
            .find_map(|(finds, window)| {
                let lower = window.start.checked_sub(1).map(|before| &all[before].by);
                let upper = all.get(window.end).map(|after| &after.by);

                Some((
                    window.clone(),
                    stood_between(&all[window.clone()], lower, upper, finds)?,
                ))
            });

        match found {
            Some(found) => break found,
            None if is_all => return all.len(),
            None => reach += (reach / 2).max(1),
        }
    };
    let goes_on_at = window.end;

    for (one, by) in all[window].iter_mut().zip(stood) {
        one.by = by;
        one.is_moved = false;
    }

    goes_on_at
}

impl Order {
    pub fn stands_by<'a>(order: Option<&'a Self>, id: &'a Id) -> [&'a Id; 2] {
        [order.map_or(id, |Self(order)| order), id]
    }
}

impl Written {
    pub fn stands_by<'a>(&'a self, id: &'a Id) -> [&'a Id; 2] {
        [self.order.as_ref().unwrap_or(id), id]
    }
}

impl Scene {
    fn stands_by<'a>(&'a self, id: &'a Id) -> [&'a Id; 2] {
        self.entities
            .get(id)
            .map_or([id, id], |written| written.stands_by(id))
    }

    pub fn children(&self) -> BTreeMap<Option<&Id>, Vec<&Id>> {
        let mut children: BTreeMap<Option<&Id>, Vec<&Id>> = BTreeMap::new();
        let mut in_order: BTreeSet<Option<&Id>> = BTreeSet::new();

        for (id, written) in &self.entities {
            let under = written.parent.as_ref();

            children.entry(under).or_default().push(id);

            if written.order.is_some() {
                in_order.insert(under);
            }
        }

        for under in in_order {
            if let Some(siblings) = children.get_mut(&under) {
                siblings.sort_by_cached_key(|id| self.stands_by(id));
            }
        }

        children
    }

    pub fn siblings(&self, under: Option<&Id>) -> Vec<Id> {
        let mut siblings: Vec<[&Id; 2]> = self
            .entities
            .iter()
            .filter(|(_, written)| written.parent.as_ref() == under)
            .map(|(id, written)| written.stands_by(id))
            .collect();

        siblings.sort_unstable();
        siblings.into_iter().map(|[_, id]| id.clone()).collect()
    }

    pub fn is_ordered(&self, siblings: &[Id]) -> bool {
        siblings.iter().any(|id| {
            self.entities
                .get(id)
                .is_some_and(|written| written.order.is_some())
        })
    }

    pub fn stand_in(&self, sequence: &[Id]) -> bool {
        sequence.is_sorted_by(|one, other| self.stands_by(one) < self.stands_by(other))
    }

    pub fn orders_to_stand_in(
        &self,
        sequence: &[Id],
        moved: &BTreeSet<Id>,
    ) -> Vec<(Id, Option<Id>)> {
        let mut all: Vec<Stood> = sequence
            .iter()
            .map(|id| Stood {
                id: id.clone(),
                by: self.stands_by(id)[0].clone(),
                is_moved: moved.contains(id),
            })
            .collect();
        let mut at = 0;

        while at < all.len() {
            at = if all[at].is_moved {
                makes_room(&mut all, at)
            } else {
                at + 1
            };
        }

        all.into_iter()
            .filter(|one| *self.stands_by(&one.id)[0] != one.by)
            .map(|one| {
                let order = (one.by != one.id).then_some(one.by);

                (one.id, order)
            })
            .collect()
    }

    pub fn takes_orders(&mut self, orders: Vec<(Id, Option<Id>)>) {
        for (id, order) in orders {
            if let Some(written) = self.entities.get_mut(&id) {
                written.order = order;
            }
        }
    }
}

#[cfg(test)]
mod tests;
