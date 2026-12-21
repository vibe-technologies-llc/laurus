use std::sync::atomic::AtomicBool;

use gix::{
    ObjectId, Remote,
    bstr::ByteSlice,
    progress::Discard,
    refs::{FullName, transaction::PreviousValue},
    remote::Direction,
    url::Scheme,
};

use crate::{
    Repository, Tracking,
    branches::branch_named,
    error::{Doing, Done, Error, Result},
    progress::Progress,
};

const REMOTES: &str = "refs/remotes";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pulled {
    UpToDate,
    FastForwarded { commits: usize },
}

impl Repository {
    pub fn pull(&self, progress: &Progress) -> Result<Pulled> {
        let branch = self.branch_on()?;
        let full = branch_named(&branch)?;
        let remote = self.remote_for(&full, Direction::Fetch)?;

        let interrupted = AtomicBool::new(false);
        let fetching = progress.step("Fetching");

        remote
            .connect(Direction::Fetch)
            .doing(Doing::Connecting)?
            .prepare_fetch(Discard, Default::default())
            .doing(Doing::Fetching)?
            .receive(fetching, &interrupted)
            .doing(Doing::Fetching)?;

        let theirs = self
            .tip_of(&self.tracked_by(&full, &remote)?)?
            .ok_or_else(|| Error::NotOnTheRemote {
                branch: branch.clone(),
            })?;
        let ours = self.head_commit()?;

        if let Some(ours) = ours {
            if ours == theirs
                || self
                    .git
                    .is_ancestor(theirs, ours)
                    .doing(Doing::ReadingHistory)?
            {
                return Ok(Pulled::UpToDate);
            }

            if !self
                .git
                .is_ancestor(ours, theirs)
                .doing(Doing::ReadingHistory)?
            {
                let counts = self
                    .git
                    .ahead_behind_counts(ours, theirs)
                    .doing(Doing::ReadingHistory)?;

                return Err(Error::Diverged {
                    branch,
                    ours: counts.ahead,
                    theirs: counts.behind,
                });
            }
        }

        let their_tree = self
            .git
            .find_commit(theirs)
            .doing(Doing::ReadingHistory)?
            .tree_id()
            .doing(Doing::ReadingATree)?
            .detach();

        self.moves(self.head_tree()?, their_tree)?;

        let expected = ours.map_or(PreviousValue::MustNotExist, |ours| {
            PreviousValue::MustExistAndMatch(ours.into())
        });

        self.git
            .reference(full, theirs, expected, "pull: Fast-forward")
            .doing(Doing::MovingAReference)?;

        let commits = match ours {
            Some(ours) => {
                self.git
                    .ahead_behind_counts(theirs, ours)
                    .doing(Doing::ReadingHistory)?
                    .ahead
            }

            None => self.history(usize::MAX)?.len(),
        };

        Ok(Pulled::FastForwarded { commits })
    }

    pub(crate) fn tracking(&self, branch: &str) -> Result<Option<Tracking>> {
        let full = branch_named(branch)?;

        let remote = match self.remote_named_for(&full, Direction::Fetch) {
            Ok(remote) => remote,
            Err(Error::NoRemote) => return Ok(None),
            Err(error) => return Err(error),
        };

        let name = remote_name(&remote);
        let (Some(ours), Some(theirs)) = (
            self.head_commit()?,
            self.tip_of(&self.tracked_by(&full, &remote)?)?,
        ) else {
            return Ok(Some(Tracking {
                remote: name,
                ahead: 0,
                behind: 0,
            }));
        };

        let counts = self
            .git
            .ahead_behind_counts(ours, theirs)
            .doing(Doing::ReadingHistory)?;

        Ok(Some(Tracking {
            remote: name,
            ahead: counts.ahead,
            behind: counts.behind,
        }))
    }

    fn remote_named_for(&self, branch: &FullName, direction: Direction) -> Result<Remote<'_>> {
        self.git
            .branch_remote(branch.shorten(), direction)
            .or_else(|| self.git.find_default_remote(direction))
            .ok_or(Error::NoRemote)?
            .doing(Doing::FindingTheRemote)
    }

    pub(crate) fn remote_for(&self, branch: &FullName, direction: Direction) -> Result<Remote<'_>> {
        let remote = self.remote_named_for(branch, direction)?;
        let url = remote.url(direction).ok_or(Error::NoRemote)?;

        if !matches!(url.scheme, Scheme::File | Scheme::Ssh | Scheme::Git) {
            return Err(Error::UnreachableScheme {
                url: url.to_bstring().to_str_lossy().into_owned(),
                scheme: url.scheme.as_str().to_owned(),
            });
        }

        Ok(remote)
    }

    pub(crate) fn tracked_by(&self, branch: &FullName, remote: &Remote<'_>) -> Result<FullName> {
        let configured = self
            .git
            .branch_remote_tracking_ref_name(branch.as_ref(), Direction::Fetch)
            .transpose()
            .doing(Doing::ReadingTheConfiguration)?;

        if let Some(configured) = configured {
            return Ok(configured);
        }

        let short = branch.shorten().to_str_lossy();

        FullName::try_from(format!("{REMOTES}/{}/{short}", remote_name(remote))).map_err(|_| {
            Error::NotABranchName {
                name: short.into_owned(),
            }
        })
    }

    pub(crate) fn tip_of(&self, name: &FullName) -> Result<Option<ObjectId>> {
        let Some(mut reference) = self
            .git
            .try_find_reference(name.as_ref())
            .doing(Doing::ListingBranches)?
        else {
            return Ok(None);
        };

        let id = reference.peel_to_id().doing(Doing::ReadingHistory)?;

        Ok(Some(id.detach()))
    }
}

pub(crate) fn remote_name(remote: &Remote<'_>) -> String {
    remote
        .name()
        .map(|name| name.as_bstr().to_str_lossy().into_owned())
        .unwrap_or_default()
}
