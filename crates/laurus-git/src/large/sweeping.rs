use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fs,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use gix::{ObjectId, bstr::ByteSlice, remote::Direction};

use crate::{
    Repository,
    branches::branch_named,
    error::{Doing, Done, Error, Result},
    large::{
        pointer::{Oid, Pointer},
        store::Store,
    },
    progress::Progress,
    pulling::remote_name,
};

const STASHED: &str = "refs/stash";
const DAYS_A_BRANCH_IS_RECENT: (&str, i64) = ("lfs.fetchrecentrefsdays", 7);
const DAYS_BEYOND: (&str, i64) = ("lfs.pruneoffsetdays", 3);
const SECONDS_A_DAY: u64 = 86_400;
const MOST_DAYS: i64 = 36_500;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spare {
    pub files: usize,
    pub bytes: u64,
    pub kept_for_the_remote: usize,
}

struct Lying {
    path: PathBuf,
    bytes: u64,
    modified: SystemTime,
}

#[derive(Default)]
struct Needs {
    seen: HashSet<ObjectId>,
    named: BTreeSet<Pointer>,
}

struct Found {
    freed: Vec<Lying>,
    kept_for_the_remote: usize,
}

impl Store {
    fn objects(&self) -> BTreeMap<Oid, Lying> {
        self.lying_in(&self.objects_folder(), 2)
            .into_iter()
            .filter_map(|lying| {
                let oid = Oid::read(lying.path.file_name()?.to_str()?)?;

                (self.path_of(&oid) == lying.path).then_some((oid, lying))
            })
            .collect()
    }

    fn leftovers(&self) -> Vec<Lying> {
        self.folders_of_leftovers()
            .iter()
            .flat_map(|folder| self.lying_in(folder, 0))
            .collect()
    }

    fn lying_in(&self, folder: &std::path::Path, deeper: usize) -> Vec<Lying> {
        let mut lying = Vec::new();

        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();

            match entry.metadata() {
                Ok(metadata) if metadata.is_file() => lying.push(Lying {
                    path,
                    bytes: metadata.len(),
                    modified: metadata.modified().unwrap_or_else(|_| SystemTime::now()),
                }),

                Ok(metadata) if metadata.is_dir() && deeper > 0 => {
                    lying.extend(self.lying_in(&path, deeper - 1));
                }

                _ => {}
            }
        }

        lying
    }
}

impl Repository {
    fn kept_since(&self) -> SystemTime {
        let config = self.git.config_snapshot();
        let days: i64 = [DAYS_A_BRANCH_IS_RECENT, DAYS_BEYOND]
            .map(|(key, unsaid)| config.integer(key).unwrap_or(unsaid).clamp(0, MOST_DAYS))
            .iter()
            .sum();

        SystemTime::now()
            .checked_sub(Duration::from_secs(days.unsigned_abs() * SECONDS_A_DAY))
            .unwrap_or(UNIX_EPOCH)
    }

    fn names_in(&self, tree: ObjectId, needs: &mut Needs) -> Result<()> {
        let mut left = vec![tree];

        while let Some(tree) = left.pop() {
            if !needs.seen.insert(tree) {
                continue;
            }

            let tree = self.git.find_tree(tree).doing(Doing::ReadingATree)?;

            for entry in tree.iter() {
                let entry = entry.doing(Doing::ReadingATree)?;
                let (mode, id) = (entry.mode(), entry.object_id());

                if mode.is_tree() {
                    left.push(id);
                } else if mode.is_blob()
                    && needs.seen.insert(id)
                    && let Some(pointer) = self.pointer_of(id)?
                {
                    needs.named.insert(pointer);
                }
            }
        }

        Ok(())
    }

    fn names_in_the_index_of(&self, git: &gix::Repository, needs: &mut Needs) -> Result<()> {
        let index = git.index_or_empty().doing(Doing::ReadingTheIndex)?;

        for entry in index.entries() {
            if entry
                .mode
                .to_tree_entry_mode()
                .is_some_and(|mode| mode.is_blob())
                && let Some(pointer) = self.pointer_of(entry.id)?
            {
                needs.named.insert(pointer);
            }
        }

        Ok(())
    }

    fn stashed(&self) -> Result<Vec<ObjectId>> {
        let Some(stash) = self
            .git
            .try_find_reference(STASHED)
            .doing(Doing::ReadingHistory)?
        else {
            return Ok(Vec::new());
        };

        let mut log = stash.log_iter();

        let lines = log
            .all()
            .map_err(gix::Error::from_error)
            .doing(Doing::ReadingHistory)?;

        lines
            .into_iter()
            .flatten()
            .map(|line| {
                line.map(|line| line.new_oid())
                    .map_err(gix::Error::from_error)
                    .doing(Doing::ReadingHistory)
            })
            .collect()
    }

    fn stood_on_since(&self, since: i64) -> Result<Vec<ObjectId>> {
        let head = self.git.head().doing(Doing::ReadingTheHead)?;

        let mut log = head.log_iter();

        let lines = log
            .all()
            .map_err(gix::Error::from_error)
            .doing(Doing::ReadingHistory)?;

        let mut stood_on = Vec::new();

        for line in lines.into_iter().flatten() {
            let line = line
                .map_err(gix::Error::from_error)
                .doing(Doing::ReadingHistory)?;

            if line.signature.seconds() >= since {
                stood_on.extend([line.previous_oid(), line.new_oid()]);
            }
        }

        stood_on.retain(|id| !id.is_null() && self.git.has_object(*id));

        Ok(stood_on)
    }

    fn tips_of(&self, prefix: &str) -> Result<Vec<ObjectId>> {
        self.git
            .references()
            .doing(Doing::ListingBranches)?
            .prefixed(prefix.as_bytes().as_bstr())
            .doing(Doing::ListingBranches)?
            .map(|reference| {
                let mut reference = reference.doing(Doing::ListingBranches)?;

                Ok(reference
                    .peel_to_id()
                    .doing(Doing::ReadingHistory)?
                    .object()
                    .doing(Doing::ReadingHistory)?
                    .try_into_commit()
                    .ok()
                    .map(|commit| commit.id))
            })
            .filter_map(Result::transpose)
            .collect()
    }

    fn commits_of(
        &self,
        tips: &[ObjectId],
        hidden: &[ObjectId],
        progress: &Progress,
        mut takes: impl FnMut(&gix::Commit<'_>) -> Result<()>,
    ) -> Result<()> {
        let walk = self
            .git
            .rev_walk(tips.iter().copied())
            .with_hidden(hidden.iter().copied())
            .all()
            .doing(Doing::ReadingHistory)?;

        for info in walk {
            progress.unless_stopped()?;

            let commit = info
                .and_then(|info| info.object())
                .doing(Doing::ReadingHistory)?;

            takes(&commit)?;
        }

        Ok(())
    }

    fn found(&self, progress: &Progress) -> Result<Found> {
        let step = progress.step("Looking for large files no longer needed");

        step.init(None, None);

        let store = self.store();
        let since = self.kept_since();
        let since_seconds = since
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() as i64);
        let is_old = |lying: &Lying| lying.modified < since;

        let mut lying = store.objects();
        let mut freed: Vec<Lying> = store.leftovers().into_iter().filter(is_old).collect();

        lying.retain(|_, lying| is_old(lying));

        if lying.is_empty() {
            return Ok(Found {
                freed,
                kept_for_the_remote: 0,
            });
        }

        let remote = match self.branch_on().and_then(|branch| branch_named(&branch)) {
            Ok(branch) => match self.remote_for(&branch, Direction::Fetch) {
                Ok(remote) => Some((remote, branch)),
                Err(Error::NoRemote) => None,
                Err(error) => return Err(error),
            },

            Err(_) => None,
        };
        let known_there = match &remote {
            Some((remote, _)) => self.tips_of(&format!("refs/remotes/{}/", remote_name(remote)))?,
            None => Vec::new(),
        };

        let mut needs = Needs::default();
        let mut here = self.tips_of("refs/heads/")?;

        here.extend(self.stashed()?);
        here.extend(self.stood_on_since(since_seconds)?);
        here.extend(self.merging_head()?);

        for git in self
            .git
            .worktrees_including_main()
            .doing(Doing::ReadingTheHead)?
        {
            let git = git.doing(Doing::ReadingTheHead)?;

            here.extend(git.head_id().ok().map(gix::Id::detach));
            self.names_in_the_index_of(&git, &mut needs)?;
        }

        for tip in &here {
            let commit = self.git.find_commit(*tip).doing(Doing::ReadingHistory)?;

            self.names_in(
                commit.tree_id().doing(Doing::ReadingATree)?.detach(),
                &mut needs,
            )?;
        }

        let takes = |commit: &gix::Commit<'_>, needs: &mut Needs| {
            step.inc();
            self.names_in(commit.tree_id().doing(Doing::ReadingATree)?.detach(), needs)
        };

        self.commits_of(&here, &known_there, progress, |commit| {
            takes(commit, &mut needs)
        })?;

        let mut everywhere = here;

        everywhere.extend(self.tips_of("refs/")?);

        self.commits_of(&everywhere, &[], progress, |commit| {
            if commit.time().doing(Doing::ReadingHistory)?.seconds >= since_seconds {
                takes(commit, &mut needs)
            } else {
                Ok(())
            }
        })?;

        for pointer in &needs.named {
            lying.remove(&pointer.oid);
        }

        if lying.is_empty() {
            return Ok(Found {
                freed,
                kept_for_the_remote: 0,
            });
        }

        needs.named.clear();
        self.commits_of(&everywhere, &[], progress, |commit| {
            takes(commit, &mut needs)
        })?;

        let named: Vec<Pointer> = needs
            .named
            .iter()
            .filter(|pointer| lying.contains_key(&pointer.oid))
            .copied()
            .collect();
        let lacked = match &remote {
            Some((remote, branch)) => {
                self.lacked_by(remote, &named, &branch.as_bstr().to_str_lossy(), progress)?
            }

            None => named,
        };

        for pointer in &lacked {
            lying.remove(&pointer.oid);
        }

        freed.extend(lying.into_values());

        Ok(Found {
            freed,
            kept_for_the_remote: lacked.len(),
        })
    }

    pub fn spare_large_files(&self, progress: &Progress) -> Result<Spare> {
        let found = self.found(progress)?;

        Ok(Spare {
            files: found.freed.len(),
            bytes: found.freed.iter().map(|lying| lying.bytes).sum(),
            kept_for_the_remote: found.kept_for_the_remote,
        })
    }

    pub fn frees_large_files(&self, progress: &Progress) -> Result<Spare> {
        let found = self.found(progress)?;
        let mut spare = Spare {
            kept_for_the_remote: found.kept_for_the_remote,
            ..Spare::default()
        };

        for lying in found.freed {
            progress.unless_stopped()?;

            fs::remove_file(&lying.path).map_err(|source| Error::Write {
                path: lying.path.clone(),
                source,
            })?;
            spare.files += 1;
            spare.bytes += lying.bytes;

            for folder in lying.path.ancestors().skip(1).take(2) {
                if fs::remove_dir(folder).is_err() {
                    break;
                }
            }
        }

        Ok(spare)
    }
}
