use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, mem,
};

use laurus_scene::{Id, Scene};

use crate::document::{Changed, Document, called_anew};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeptBack {
    pub hidden: BTreeSet<Id>,
    pub held: BTreeSet<Id>,
    left_out: BTreeSet<Id>,
    handed_for: BTreeSet<Id>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stays {
    Held { named: String },
    Hidden { named: String },
}

impl fmt::Display for Stays {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Held { named } => write!(
                formatter,
                "{named} is held in place; let it go in the tree to change it"
            ),
            Self::Hidden { named } => write!(
                formatter,
                "{named} is hidden in the editor; show it in the tree to change it"
            ),
        }
    }
}

fn is_under(document: &Document, id: &Id, among: &BTreeSet<Id>) -> bool {
    let entities = &document.scene().entities;
    let mut at = Some(id);

    while let Some(id) = at {
        if among.contains(id) {
            return true;
        }

        at = entities.get(id).and_then(|written| written.parent.as_ref());
    }

    false
}

fn without(scene: &Scene, changed: &BTreeSet<Id>, left_out: &BTreeSet<Id>) -> Scene {
    Scene {
        called_anew: scene.called_anew.clone(),
        whole: scene.whole.clone(),
        entities: changed
            .iter()
            .filter(|id| !left_out.contains(*id))
            .filter_map(|id| Some((id.clone(), scene.entities.get(id)?.clone())))
            .collect(),
        strays: BTreeMap::new(),
    }
}

fn turns(set: &mut BTreeSet<Id>, ids: &BTreeSet<Id>) {
    if ids.iter().all(|id| set.contains(id)) {
        set.retain(|id| !ids.contains(id));
    } else {
        set.extend(ids.iter().cloned());
    }
}

impl KeptBack {
    pub fn turns_hidden(&mut self, ids: &BTreeSet<Id>) {
        turns(&mut self.hidden, ids);
    }

    pub fn turns_held(&mut self, ids: &BTreeSet<Id>) {
        turns(&mut self.held, ids);
    }

    pub fn hides(&self, document: &Document, id: &Id) -> bool {
        !self.hidden.is_empty() && is_under(document, id, &self.hidden)
    }

    pub fn holds(&self, document: &Document, id: &Id) -> bool {
        !self.held.is_empty() && is_under(document, id, &self.held)
    }

    pub fn all_held(&self, document: &Document) -> BTreeSet<Id> {
        document.with_all_below(self.held.iter().cloned())
    }

    pub fn why_it_stays(&self, document: &Document, id: &Id) -> Option<Stays> {
        let named = || {
            document
                .scene()
                .entities
                .get(id)
                .and_then(|written| written.name.clone())
                .unwrap_or_else(|| id.to_string())
        };

        if self.hides(document, id) {
            Some(Stays::Hidden { named: named() })
        } else if self.holds(document, id) {
            Some(Stays::Held { named: named() })
        } else {
            None
        }
    }

    pub fn movable(
        &self,
        document: &Document,
        ids: impl IntoIterator<Item = Id>,
    ) -> (Vec<Id>, Option<Stays>) {
        let mut stays = None;

        let movable = ids
            .into_iter()
            .filter(|id| {
                let why = self.why_it_stays(document, id);
                let may_move = why.is_none();

                stays = stays.take().or(why);
                may_move
            })
            .collect();

        (movable, stays)
    }

    pub fn hands_over(
        &mut self,
        document: &mut Document,
        hides: bool,
    ) -> Option<(Option<Scene>, Changed)> {
        let taken = document.take_what_changed();
        let hidden = if hides {
            self.hidden.clone()
        } else {
            BTreeSet::new()
        };

        if taken.is_none() && hidden == self.handed_for {
            return None;
        }

        let left_out = if hidden.is_empty() {
            BTreeSet::new()
        } else {
            document.with_all_below(hidden.iter().cloned())
        };
        let before = mem::replace(&mut self.left_out, left_out);
        let mut changed = taken.unwrap_or_default();

        self.handed_for = hidden;
        changed
            .entities
            .extend(before.symmetric_difference(&self.left_out).cloned());

        let partly = (!self.left_out.is_empty())
            .then(|| without(document.scene(), &changed.entities, &self.left_out));

        Some((partly, changed))
    }

    pub fn is_called_anew(&mut self, [before, now]: [&Id; 2]) {
        for set in [
            &mut self.hidden,
            &mut self.held,
            &mut self.left_out,
            &mut self.handed_for,
        ] {
            *set = mem::take(set)
                .into_iter()
                .map(|id| called_anew(&id, [before, now]).unwrap_or(id))
                .collect();
        }
    }

    pub fn keeps_only(&mut self, is_there: impl Fn(&Id) -> bool) {
        self.hidden.retain(&is_there);
        self.held.retain(&is_there);
    }
}

#[cfg(test)]
mod tests;
