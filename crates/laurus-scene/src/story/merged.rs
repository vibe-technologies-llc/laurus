use std::collections::{BTreeMap, BTreeSet};

use toml::Table;

use super::{CastFile, Node, Person, StoryFile};
use crate::id::Id;

fn says_together(mine: &Table, before: &Table, theirs: &Table) -> Table {
    let mut together = mine.clone();
    let fields: BTreeSet<&String> = before.keys().chain(theirs.keys()).collect();

    for field in fields {
        match (before.get(field), theirs.get(field)) {
            (was, is) if was == is => {}

            (_, Some(is)) => {
                together.insert(field.clone(), is.clone());
            }

            (_, None) => {
                together.remove(field);
            }
        }
    }

    together
}

fn each_together<Each: Clone + PartialEq>(
    mine: &BTreeMap<Id, Each>,
    before: &BTreeMap<Id, Each>,
    theirs: &BTreeMap<Id, Each>,
    both: impl Fn(&Each, &Each, &Each) -> Each,
) -> BTreeMap<Id, Each> {
    let mut together = mine.clone();
    let ids: BTreeSet<&Id> = before.keys().chain(theirs.keys()).collect();

    for id in ids {
        let (was, is) = (before.get(id), theirs.get(id));

        if was == is {
            continue;
        }

        let becomes = match (mine.get(id), was, is) {
            (Some(mine), Some(was), Some(is)) => Some(both(mine, was, is)),
            (_, _, is) => is.cloned(),
        };

        match becomes {
            Some(becomes) => together.insert(id.clone(), becomes),
            None => together.remove(id),
        };
    }

    together
}

impl Node {
    fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self {
        let are_of_one_kind = [self, before]
            .iter()
            .all(|node| node.does.called() == theirs.does.called());

        if !are_of_one_kind {
            return theirs.clone();
        }

        let together = says_together(&self.table(), &before.table(), &theirs.table());

        Self::read(together.into()).unwrap_or_else(|_| theirs.clone())
    }
}

impl Person {
    fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self {
        let together = says_together(&self.table(), &before.table(), &theirs.table());

        Self::read(together.into()).unwrap_or_else(|_| theirs.clone())
    }
}

impl StoryFile {
    #[must_use]
    pub fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self {
        let mut taken = self.clone();

        if theirs.cast != before.cast {
            taken.cast.clone_from(&theirs.cast);
        }

        if theirs.begins != before.begins {
            taken.begins.clone_from(&theirs.begins);
        }

        taken.nodes = each_together(
            &self.nodes,
            &before.nodes,
            &theirs.nodes,
            Node::taking_what_changed,
        );

        taken
    }
}

impl CastFile {
    #[must_use]
    pub fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self {
        Self {
            people: each_together(
                &self.people,
                &before.people,
                &theirs.people,
                Person::taking_what_changed,
            ),
        }
    }
}
