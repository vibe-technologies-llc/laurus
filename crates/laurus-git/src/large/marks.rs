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
const LOCKABLE: &str = "lockable";
const SET_TO: &[u8] = b"true";

pub(crate) struct Marks<'repository> {
    stack: AttributeStack<'repository>,
    found: Outcome,
}

impl Marks<'_> {
    fn looks_at(&mut self, file: &str) -> Result<()> {
        let Self { stack, found } = self;
        let named = stack
            .at_entry(file, None)
            .map_err(gix::Error::from_error)
            .doing(Doing::ReadingAttributes)?;

        named.matching_attributes(found);

        Ok(())
    }

    pub(crate) fn is_large(&mut self, file: &str) -> Result<bool> {
        self.looks_at(file)?;

        Ok(self.found.iter_selected().any(|said| {
            said.assignment.name.as_str() == ATTRIBUTE
                && matches!(said.assignment.state, StateRef::Value(value) if value.as_bstr() == LARGE)
        }))
    }

    pub(crate) fn is_lockable(&mut self, file: &str) -> Result<bool> {
        self.looks_at(file)?;

        Ok(self.found.iter_selected().any(|said| {
            said.assignment.name.as_str() == LOCKABLE
                && match said.assignment.state {
                    StateRef::Set => true,
                    StateRef::Value(value) => value.as_bstr() == SET_TO,
                    StateRef::Unset | StateRef::Unspecified => false,
                }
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
        let found = stack.selected_attribute_matches([ATTRIBUTE, LOCKABLE]);

        Ok(Marks { stack, found })
    }
}
