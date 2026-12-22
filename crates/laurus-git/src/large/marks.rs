use gix::{
    AttributeStack,
    attrs::{StateRef, search::Outcome},
    index::State as Index,
    worktree::stack::state::attributes::Source,
};

use crate::{
    Repository,
    error::{Doing, Done, Result},
};

const ATTRIBUTE: &str = "filter";
const LARGE: &[u8] = b"lfs";

pub(crate) struct Marks<'repository> {
    stack: AttributeStack<'repository>,
    found: Outcome,
}

impl Marks<'_> {
    pub(crate) fn is_large(&mut self, file: &str) -> Result<bool> {
        let Self { stack, found } = self;
        let named = stack
            .at_entry(file, None)
            .map_err(gix::Error::from_error)
            .doing(Doing::ReadingAttributes)?;

        named.matching_attributes(found);

        Ok(found.iter_selected().any(|said| {
            matches!(said.assignment.state, StateRef::Value(value) if value.as_bstr() == LARGE)
        }))
    }
}

impl Repository {
    pub(crate) fn marks_on_disk(&self, index: &Index) -> Result<Marks<'_>> {
        self.marks_from(index, Source::WorktreeThenIdMapping)
    }

    pub(crate) fn marks_within(&self, index: &Index) -> Result<Marks<'_>> {
        self.marks_from(index, Source::IdMapping)
    }

    fn marks_from(&self, index: &Index, source: Source) -> Result<Marks<'_>> {
        let stack = self
            .git
            .attributes_only(index, source)
            .doing(Doing::ReadingAttributes)?;
        let found = stack.selected_attribute_matches([ATTRIBUTE]);

        Ok(Marks { stack, found })
    }
}
