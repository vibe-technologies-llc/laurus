use gix::{
    ObjectId, Remote, bstr::ByteSlice, progress::Discard, refs::FullName, remote::Direction,
    url::Scheme,
};
use rustls::crypto::CryptoProvider;

use crate::{
    Head, Repository, Tracking,
    branches::branch_named,
    error::{Doing, Done, Error, Result},
    merging::Merged,
    progress::Progress,
};

const REMOTES: &str = "refs/remotes";

#[derive(Debug)]
pub struct Pulled {
    pub merged: Merged,
    pub unfetched: Option<Box<Error>>,
}

impl Repository {
    pub fn pull(&self, progress: &Progress) -> Result<Pulled> {
        if self.merging_head()?.is_some() {
            return Err(Error::MergeUnderway);
        }

        let branch = self.branch_on()?;
        let full = branch_named(&branch)?;
        let remote = self.remote_for(&full, Direction::Fetch)?;

        let fetched = self.unless_it_hangs(progress, |repository, progress| {
            repository.fetches(progress)
        });

        progress.unless_stopped()?;
        fetched?;

        let theirs = self
            .tip_of(&self.tracked_by(&full, &remote)?)?
            .ok_or_else(|| Error::NotOnTheRemote {
                branch: branch.clone(),
            })?;
        let name = remote_name(&remote);

        let unfetched = match self.readies_a_merge(theirs, Some(&remote), progress) {
            Ok(()) => None,
            Err(Error::Stopped) => return Err(Error::Stopped),
            Err(error) => Some(Box::new(error)),
        };
        let merged = self.merges(
            theirs,
            &format!("{name}/{branch}"),
            &format!("Merge branch '{branch}' of {name}"),
        )?;

        Ok(Pulled { merged, unfetched })
    }

    fn fetches(&self, progress: &Progress) -> Result<()> {
        let full = branch_named(&self.branch_on()?)?;
        let remote = self.remote_for(&full, Direction::Fetch)?;
        let url = remote.url(Direction::Fetch).ok_or(Error::NoRemote)?.clone();

        let interrupted = progress.stopping();
        let fetching = progress.step("Fetching");

        let mut connection = remote.connect(Direction::Fetch).doing(Doing::Connecting)?;

        if let Some(configured) = self.transport_options(&remote, &url)? {
            connection.set_transport_options(configured);
        }

        connection
            .with_credentials(self.answers_for(url)?)
            .prepare_fetch(Discard, Default::default())
            .doing(Doing::ShakingHands)?
            .receive(fetching, &interrupted)
            .doing(Doing::Fetching)?;

        Ok(())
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

    pub(crate) fn remote_branch_holding(&self, commit: ObjectId) -> Result<Option<String>> {
        let Head::Branch(branch) = self.head()? else {
            return Ok(None);
        };
        let full = branch_named(&branch)?;

        for direction in [Direction::Fetch, Direction::Push] {
            let remote = match self.remote_named_for(&full, direction) {
                Ok(remote) => remote,
                Err(Error::NoRemote) => continue,
                Err(error) => return Err(error),
            };
            let name = remote_name(&remote);
            let known = [
                Some(self.tracked_by(&full, &remote)?),
                FullName::try_from(format!("{REMOTES}/{name}/{branch}")).ok(),
            ];

            for known in known.into_iter().flatten() {
                let Some(there) = self.tip_of(&known)? else {
                    continue;
                };

                if there == commit
                    || self
                        .git
                        .is_ancestor(commit, there)
                        .doing(Doing::ReadingHistory)?
                {
                    let shown = known.shorten().to_str_lossy().into_owned();

                    return Ok(Some(shown));
                }
            }
        }

        Ok(None)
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

        match url.scheme {
            Scheme::File | Scheme::Ssh | Scheme::Git => Ok(remote),

            Scheme::Http | Scheme::Https => {
                speaks_tls();

                Ok(remote)
            }

            _ => Err(Error::UnreachableScheme {
                url: url.to_bstring().to_str_lossy().into_owned(),
                scheme: url.scheme.as_str().to_owned(),
            }),
        }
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

#[expect(deprecated)]
pub(crate) fn speaks_tls() {
    if CryptoProvider::get_default().is_none() {
        rustls::crypto::ring::default_provider()
            .install_default()
            .ok();
    }
}

pub(crate) fn remote_name(remote: &Remote<'_>) -> String {
    remote
        .name()
        .map(|name| name.as_bstr().to_str_lossy().into_owned())
        .unwrap_or_default()
}
