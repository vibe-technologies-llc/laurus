use std::{fs, path::PathBuf};

use gix::{
    ObjectId,
    bstr::ByteSlice,
    config::Source,
    refs::{
        FullName, Target,
        transaction::{Change, LogChange, PreviousValue, RefEdit, RefLog},
    },
};

use crate::{
    BRANCHES, Head, Repository, carries_large_files_itself,
    error::{Doing, Done, Error, Result},
    moving::written_through,
    short,
};

const HEAD: &str = "HEAD";
const REMOTE_BRANCHES: &str = "refs/remotes/";
const SECTION: &str = "branch";

fn nests(one: &str, other: &str) -> bool {
    let holds = |folder: &str, file: &str| {
        file.strip_prefix(folder)
            .is_some_and(|rest| rest.starts_with('/'))
    };

    holds(one, other) || holds(other, one)
}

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

    pub fn renames_branch(&mut self, from: &str, to: &str) -> Result<()> {
        let old = branch_named(from)?;
        let new = branch_named(to)?;

        if self.merging_head()?.is_some() {
            return Err(Error::MergeUnderway);
        }

        let branches = self.branches()?;
        let is_stood_on = self.head()?.branch() == Some(from);
        let exists = branches.iter().any(|known| known == from);

        if !exists && !is_stood_on {
            return Err(Error::NoSuchBranch {
                name: from.to_owned(),
            });
        }

        if from == to || branches.iter().any(|known| known == to) {
            return Err(Error::BranchExists {
                name: to.to_owned(),
            });
        }

        if let Some(name) = branches.iter().find(|known| nests(known, to)) {
            return Err(Error::BranchInTheWay { name: name.clone() });
        }

        self.stands_on_no_other(from)?;

        let mut config = self.local_config()?;

        if exists {
            self.moves_the_reference(&old, &new, is_stood_on)?;
        } else {
            self.points_the_head_at(new, &format!("Branch: renamed {from} to {to}"))?;
        }

        if config
            .rename_section(SECTION, Some(from.into()), SECTION, Some(to.into()))
            .is_ok()
        {
            self.keeps_local_config(&config)?;
        }

        self.reads_its_configuration_again()
    }

    fn moves_the_reference(&self, old: &FullName, new: &FullName, is_stood_on: bool) -> Result<()> {
        let tip = self.tip_of(old)?.ok_or_else(|| Error::NoSuchBranch {
            name: short(old.as_bstr()),
        })?;
        let said = format!("Branch: renamed {old} to {new}");

        let [log, moved] = [old, new].map(|name| {
            self.git
                .common_dir()
                .join("logs")
                .join(name.as_bstr().to_str_lossy().as_ref())
        });

        if let Ok(kept) = fs::read(&log) {
            if let Some(folder) = moved.parent() {
                fs::create_dir_all(folder).map_err(|source| Error::Write {
                    path: folder.to_owned(),
                    source,
                })?;
            }

            written_through(&moved, &kept, false)?;
        }

        self.git
            .reference(new.clone(), tip, PreviousValue::MustNotExist, said.as_str())
            .doing(Doing::MovingAReference)?;

        if is_stood_on {
            self.points_the_head_at(new.clone(), &said)?;
        }

        self.takes_the_reference_away(old.clone(), tip)
    }

    fn takes_the_reference_away(&self, name: FullName, tip: ObjectId) -> Result<()> {
        self.git
            .edit_reference(RefEdit {
                change: Change::Delete {
                    expected: PreviousValue::MustExistAndMatch(tip.into()),
                    log: RefLog::AndReference,
                },
                name,
                deref: false,
            })
            .doing(Doing::MovingAReference)?;

        Ok(())
    }

    pub fn commits_only_on(&self, name: &str) -> Result<usize> {
        let branch = branch_named(name)?;
        let tip = self.tip_of(&branch)?.ok_or_else(|| Error::NoSuchBranch {
            name: name.to_owned(),
        })?;

        let references = self.git.references().doing(Doing::ListingBranches)?;
        let mut others = Vec::new();

        for reference in references.all().doing(Doing::ListingBranches)? {
            let mut reference = reference.doing(Doing::ListingBranches)?;

            let full = reference.name().as_bstr().to_owned();
            let is_a_branch = full.starts_with(BRANCHES.as_bytes())
                || full.starts_with(REMOTE_BRANCHES.as_bytes());

            if is_a_branch && full != branch.as_bstr() {
                others.push(
                    reference
                        .peel_to_id()
                        .doing(Doing::ReadingHistory)?
                        .detach(),
                );
            }
        }

        let walk = self
            .git
            .rev_walk([tip])
            .with_hidden(others)
            .all()
            .doing(Doing::ReadingHistory)?;

        walk.map(|info| info.map(drop).doing(Doing::ReadingHistory))
            .try_fold(0, |count, info| info.map(|()| count + 1))
    }

    pub fn removes_branch(&mut self, name: &str, may_lose: usize) -> Result<()> {
        let branch = branch_named(name)?;

        if self.merging_head()?.is_some() {
            return Err(Error::MergeUnderway);
        }

        if self.head()?.branch() == Some(name) {
            return Err(Error::StandsOnIt {
                name: name.to_owned(),
            });
        }

        let tip = self.tip_of(&branch)?.ok_or_else(|| Error::NoSuchBranch {
            name: name.to_owned(),
        })?;

        self.stands_on_no_other(name)?;

        let commits = self.commits_only_on(name)?;

        if commits > may_lose {
            return Err(Error::WouldLose {
                name: name.to_owned(),
                commits,
            });
        }

        let mut config = self.local_config()?;

        self.takes_the_reference_away(branch, tip)?;

        let mut is_said_of = false;

        while config.remove_section(SECTION, Some(name.into())).is_some() {
            is_said_of = true;
        }

        if is_said_of {
            self.keeps_local_config(&config)?;
        }

        self.reads_its_configuration_again()
    }

    fn stands_on_no_other(&self, name: &str) -> Result<()> {
        let here = self.git.git_dir().to_owned();

        for git in self
            .git
            .worktrees_including_main()
            .doing(Doing::ReadingTheHead)?
        {
            let git = git.doing(Doing::ReadingTheHead)?;

            if git.git_dir() == here {
                continue;
            }

            let head = git.head().doing(Doing::ReadingTheHead)?;

            if head
                .referent_name()
                .is_some_and(|stood| short(stood.as_bstr()) == name)
            {
                return Err(Error::CheckedOutElsewhere {
                    name: name.to_owned(),
                });
            }
        }

        Ok(())
    }

    fn local_config_path(&self) -> PathBuf {
        self.git.common_dir().join("config")
    }

    fn local_config(&self) -> Result<gix::config::File> {
        gix::config::File::from_path_no_includes(self.local_config_path(), Source::Local)
            .doing(Doing::ReadingTheConfiguration)
    }

    fn keeps_local_config(&self, config: &gix::config::File) -> Result<()> {
        written_through(
            &self.local_config_path(),
            config.to_bstring().as_slice(),
            false,
        )
    }

    fn reads_its_configuration_again(&mut self) -> Result<()> {
        self.git.reload().doing(Doing::ReadingTheConfiguration)?;

        carries_large_files_itself(&mut self.git)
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
