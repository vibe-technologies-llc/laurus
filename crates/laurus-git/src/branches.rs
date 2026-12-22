use gix::refs::{
    FullName, Target,
    transaction::{Change, LogChange, PreviousValue, RefEdit},
};

use crate::{
    BRANCHES, Head, Repository,
    error::{Doing, Done, Error, Result},
    short,
};

const HEAD: &str = "HEAD";

pub(crate) fn branch_named(name: &str) -> Result<FullName> {
    let refused = || Error::NotABranchName {
        name: name.to_owned(),
    };

    if name.is_empty() || name.starts_with('-') || name == HEAD {
        return Err(refused());
    }

    FullName::try_from(format!("{BRANCHES}{name}")).map_err(|_| refused())
}

impl Repository {
    pub fn branches(&self) -> Result<Vec<String>> {
        let references = self.git.references().doing(Doing::ListingBranches)?;

        let mut branches = references
            .local_branches()
            .doing(Doing::ListingBranches)?
            .map(|branch| {
                branch
                    .map(|branch| short(branch.name().as_bstr()))
                    .doing(Doing::ListingBranches)
            })
            .collect::<Result<Vec<_>>>()?;

        branches.sort();

        Ok(branches)
    }

    pub fn switch_to(&self, name: &str) -> Result<()> {
        let branch = branch_named(name)?;

        if self.head()?.branch() == Some(name) {
            return Ok(());
        }

        let target = self
            .git
            .try_find_reference(branch.as_ref())
            .doing(Doing::ListingBranches)?
            .ok_or_else(|| Error::NoSuchBranch {
                name: name.to_owned(),
            })?
            .peel_to_commit()
            .doing(Doing::ReadingHistory)?
            .tree_id()
            .doing(Doing::ReadingATree)?
            .detach();

        self.moves(self.head_tree()?, target)?;
        self.points_the_head_at(branch, &format!("checkout: moving to {name}"))?;
        self.minds_locks(None);

        Ok(())
    }

    pub fn make_branch(&self, name: &str) -> Result<()> {
        let branch = branch_named(name)?;

        if self.branches()?.iter().any(|known| known == name) {
            return Err(Error::BranchExists {
                name: name.to_owned(),
            });
        }

        if let Some(head) = self.head_commit()? {
            self.git
                .reference(
                    branch.clone(),
                    head,
                    PreviousValue::MustNotExist,
                    format!("branch: Created from {HEAD}"),
                )
                .doing(Doing::MovingAReference)?;
        }

        self.points_the_head_at(branch, &format!("checkout: moving to {name}"))
    }

    fn points_the_head_at(&self, branch: FullName, said: &str) -> Result<()> {
        let head = FullName::try_from(HEAD).map_err(|_| Error::OnNoBranch)?;

        self.git
            .edit_reference(RefEdit {
                change: Change::Update {
                    log: LogChange {
                        message: said.into(),
                        ..LogChange::default()
                    },
                    expected: PreviousValue::Any,
                    new: Target::Symbolic(branch),
                },
                name: head,
                deref: false,
            })
            .doing(Doing::MovingAReference)?;

        Ok(())
    }

    pub(crate) fn branch_on(&self) -> Result<String> {
        match self.head()? {
            Head::Branch(name) | Head::Unborn(name) => Ok(name),
            Head::Detached(_) => Err(Error::OnNoBranch),
        }
    }
}
