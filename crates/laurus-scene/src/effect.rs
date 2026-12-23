mod flows;
mod of_particles;
mod offered;
pub(crate) mod steps;
#[cfg(test)]
pub mod tests;
mod woven;

use std::collections::BTreeMap;

use toml::Table;

pub use self::{
    flows::{
        Begins, DEEPEST_LET_GO, Drawn, Flow, GIVEN_AT_ITS_BIRTH, Gives, MOST_EACH, MOST_FLOWS,
        Meeting, Others, Starts, Struck, When,
    },
    of_particles::Unsaid,
    steps::Reach,
};
use crate::{
    error::{Error, Result},
    header::{headed, is_headed_as, undated},
    nodes::{FILE, Nodes, Sort},
    value::{Step as Upgrade, Value},
};

const KIND: &str = "effect";
const NODES: &str = "nodes";
const STEPS: &[Upgrade] = &[];
const MOST_FILES: usize = 32;

pub type Given = BTreeMap<String, Value>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EffectFile {
    nodes: Nodes,
}

impl EffectFile {
    pub fn is_one(beginning: &str) -> bool {
        is_headed_as(beginning, KIND)
    }

    pub fn read(text: &str) -> Result<Self> {
        let mut table = undated(text, KIND, STEPS)?;

        let nodes = match table.remove(NODES) {
            None => Nodes::default(),
            Some(toml::Value::Table(nodes)) => Nodes::read(nodes)?,
            Some(_) => return Err(Error::NodesAreNoTable),
        };

        match table.into_iter().next() {
            Some((field, _)) => Err(Error::EffectSaysMore { field }),
            None => Ok(Self { nodes }),
        }
    }

    pub fn written(&self) -> String {
        let head = headed(KIND, STEPS);

        if self.nodes.is_empty() {
            return head;
        }

        let says = Table::from_iter([(NODES.to_owned(), self.nodes.table().into())]);

        format!("{head}\n{says}")
    }

    pub const fn of(nodes: Nodes) -> Self {
        Self { nodes }
    }

    pub const fn nodes(&self) -> &Nodes {
        &self.nodes
    }

    #[must_use]
    pub fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self {
        Self::of(self.nodes.taking_what_changed(&before.nodes, &theirs.nodes))
    }

    pub fn renamed(&self, called: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let mut renamed = self.clone();

        renamed.nodes.calls_files(&called);

        (renamed != *self).then_some(renamed)
    }

    pub fn files(&self) -> impl Iterator<Item = String> {
        self.nodes.files().into_iter()
    }
}

pub fn others_named_by<Lacks>(
    file: &str,
    nodes: &Nodes,
    mut read: impl FnMut(&str) -> std::result::Result<EffectFile, Lacks>,
) -> (Others, Vec<(String, Lacks)>) {
    let mut others = Others::new();
    let mut lacks = Vec::new();
    let mut left = nodes.effects();

    while let Some(named) = left.pop() {
        let is_known = named == file
            || others.contains_key(&named)
            || lacks.iter().any(|(lacked, _)| *lacked == named);

        if is_known || others.len() == MOST_FILES {
            continue;
        }

        match read(&named) {
            Ok(other) => {
                left.extend(other.nodes.effects());
                others.insert(named, other.nodes);
            }

            Err(lack) => lacks.push((named, lack)),
        }
    }

    (others, lacks)
}

impl Nodes {
    pub fn effects(&self) -> Vec<String> {
        self.each
            .values()
            .flat_map(|node| {
                let own = (node.is == Sort::Effect)
                    .then(|| node.text(FILE))
                    .filter(|file| !file.is_empty());

                node.within.effects().into_iter().chain(own)
            })
            .collect()
    }
}
