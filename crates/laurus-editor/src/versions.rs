use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fmt, fs,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, Sender, TryRecvError, channel},
    thread::{Builder, JoinHandle},
    time::Duration,
};

use laurus_git::{
    Change, Commit, Diff, Error as GitError, Fetched, Id, Kind, Lock, Look, Merged, Progress,
    Pushed, Repository, Side, Spare, Step, TakenBack, Tracks,
};
use laurus_scene::{Id as EntityId, Registry};

pub use self::{
    as_scene::{AsScene, Scenes},
    reconciled::{Reconciled, may_be_a_scene, of},
};
use crate::{
    error::{Error, Result},
    panels::free::sized,
};

mod as_scene;
mod reconciled;

const SERVER: &str = "laurus-git";
const LOOKS_EVERY: Duration = Duration::from_secs(2);
const MOST_COMMITS: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Looking,
    Reading,
    Making,
    Committing,
    Switching,
    Branching,
    Pulling,
    Pushing,
    Merging,
    ThrowingAway,
    PuttingAside,
    TakingBack,
    ForgettingAside,
    Mending,
    Renaming,
    Removing,
    Settling,
    Finishing,
    Aborting,
    Fetching,
    Tracking,
    SeekingSpare,
    Freeing,
    AskingForLocks,
    Locking,
    Unlocking,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Locks {
    #[default]
    Unasked,
    NotKept,
    Kept(BTreeMap<String, Lock>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Of {
    Working(String),
    InCommit(Id, String),
    Conflicted(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    Made(PathBuf),
    Committed {
        id: Id,
        files: usize,
    },
    Switched(String),
    Branched(String),
    Pulled(Merged),
    Pushed(Pushed),
    Merged {
        branch: String,
        merged: Merged,
    },
    ThrownAway(usize),
    PutAside(usize),
    TakenBack(TakenBack),
    ForgottenAside,
    Mended {
        id: Id,
        files: usize,
    },
    Renamed {
        from: String,
        to: String,
    },
    Removed(String),
    Unmerged {
        name: String,
        commits: usize,
    },
    Settled {
        file: String,
        side: Side,
    },
    SettledByEntity {
        file: String,
        let_go: BTreeSet<EntityId>,
    },
    Finished(Id),
    Aborted,
    Fetched(Fetched),
    Tracked(Vec<Tracks>),
    Lacking {
        files: usize,
        bytes: u64,
    },
    Spare(Spare),
    Freed(Spare),
    ToldLocks(Locks),
    Locked(String),
    Unlocked(Box<Lock>),
}

enum Asked {
    Look,
    MindLocks,
    History,
    Diff(Of, Box<Registry>),
    Reconcile(String, Box<Registry>),
    ChangedBy(Id),
    Make,
    Commit {
        files: Vec<String>,
        message: String,
        tracks: Vec<Tracks>,
    },
    SwitchTo(String),
    MakeBranch(String),
    Pull,
    Push,
    Merge(String),
    ThrowAway(Vec<String>),
    PutAside {
        files: Vec<String>,
        message: String,
    },
    TakeBack(Id),
    ForgetAside(Id),
    Mend {
        files: Vec<String>,
        message: String,
        tracks: Vec<Tracks>,
    },
    RenameBranch {
        from: String,
        to: String,
    },
    RemoveBranch {
        name: String,
        may_lose: usize,
    },
    Settle(String, Side),
    SettleAs {
        file: String,
        text: String,
        let_go: BTreeSet<EntityId>,
    },
    FinishMerge(String),
    AbortMerge,
    FetchLargeFiles,
    Track(Vec<Tracks>),
    LookForSpare,
    FreeLargeFiles,
    AskForLocks,
    Lock(String),
    Unlock {
        lock: Box<Lock>,
        by_force: bool,
    },
}

enum Told {
    Opened(Option<PathBuf>),
    Looked(Box<Look>),
    History(Vec<Commit>),
    Diff(Of, Diff, AsScene),
    Reconciled(String, Box<Reconciled>),
    ChangedBy(Id, Vec<Change>),
    Locks(Locks),
    Done(Done),
    Failed(Deed, laurus_git::Error),
    Answered,
}

struct Server {
    folder: PathBuf,
    repository: Option<Repository>,
    progress: Progress,
    keeps_no_locks: bool,
}

struct Thread {
    asks: Option<Sender<Asked>>,
    told: Receiver<Told>,
    thread: Option<JoinHandle<()>>,
    progress: Progress,
}

enum Serving {
    Nowhere,
    OnAThread(Thread),
    AtOnce(Box<Server>, VecDeque<Told>),
}

pub struct Versions {
    serving: Serving,
    progress: Progress,
    pub root: Option<PathBuf>,
    pub is_known: bool,
    pub look: Option<Look>,
    pub history: Vec<Commit>,
    pub changed_by: Option<(Id, Vec<Change>)>,
    pub diff: Option<(Of, Diff)>,
    pub as_scene: AsScene,
    pub times_diffed: u64,
    pub reconciled: Option<(String, Box<Reconciled>)>,
    pub going: Option<Deed>,
    pub locks: Locks,
    changed: BTreeMap<PathBuf, Kind>,
    waits: usize,
    looks: bool,
    times_changed: u64,
    since: Duration,
}

impl Deed {
    pub const fn can_be_stopped(self) -> bool {
        matches!(
            self,
            Self::Pulling
                | Self::Pushing
                | Self::Fetching
                | Self::Switching
                | Self::Merging
                | Self::SeekingSpare
                | Self::Freeing
                | Self::AskingForLocks
                | Self::Locking
                | Self::Unlocking
        )
    }

    pub const fn going(self) -> &'static str {
        match self {
            Self::Looking => "Looking at changes",
            Self::Reading => "Reading the history",
            Self::Making => "Making a repository",
            Self::Committing => "Committing",
            Self::Switching => "Switching branch",
            Self::Branching => "Making a branch",
            Self::Pulling => "Pulling",
            Self::Pushing => "Pushing",
            Self::Merging => "Merging",
            Self::ThrowingAway => "Throwing changes away",
            Self::PuttingAside => "Putting changes aside",
            Self::TakingBack => "Taking back what was put aside",
            Self::ForgettingAside => "Throwing away what was put aside",
            Self::Mending => "Mending the last commit",
            Self::Renaming => "Renaming a branch",
            Self::Removing => "Removing a branch",
            Self::Settling => "Settling a conflict",
            Self::Finishing => "Finishing the merge",
            Self::Aborting => "Aborting the merge",
            Self::Fetching => "Fetching large files",
            Self::Tracking => "Tracking large files",
            Self::SeekingSpare => "Looking for large files no longer needed",
            Self::Freeing => "Freeing large files",
            Self::AskingForLocks => "Asking for locks",
            Self::Locking => "Locking a file",
            Self::Unlocking => "Unlocking a file",
        }
    }
}

impl fmt::Display for Deed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Looking => "Git could not tell what changed",
            Self::Reading => "Git could not read the history",
            Self::Making => "No git repository could be made",
            Self::Committing => "Nothing was committed",
            Self::Switching => "The branch was not switched",
            Self::Branching => "No branch was made",
            Self::Pulling => "Nothing was pulled",
            Self::Pushing => "Nothing was pushed",
            Self::Merging => "Nothing was merged",
            Self::ThrowingAway => "The changes were not thrown away",
            Self::PuttingAside => "Nothing was put aside",
            Self::TakingBack => "Nothing was taken back",
            Self::ForgettingAside => "What was put aside was not thrown away",
            Self::Mending => "The last commit was not mended",
            Self::Renaming => "The branch was not renamed",
            Self::Removing => "The branch was not removed",
            Self::Settling => "The conflict was not settled",
            Self::Finishing => "The merge was not finished",
            Self::Aborting => "The merge was not aborted",
            Self::Fetching => "Not every large file was fetched",
            Self::Tracking => "Nothing more is kept by Git LFS",
            Self::SeekingSpare => "Nobody knows which large files are no longer needed",
            Self::Freeing => "Not every large file no longer needed was freed",
            Self::AskingForLocks => "Nobody knows which files are locked",
            Self::Locking => "The file was not locked",
            Self::Unlocking => "The file was not unlocked",
        })
    }
}

fn counted(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

fn commits(count: usize) -> String {
    counted(count, "commit", "commits")
}

fn large_files(count: usize) -> String {
    counted(count, "large file", "large files")
}

pub fn pattern_said(tracks: &Tracks) -> String {
    match tracks {
        Tracks::Extension(extension) => format!("*.{extension}"),
        Tracks::File(file) => file.rsplit('/').next().unwrap_or(file).to_owned(),
    }
}

fn tracks_along(
    repository: &Repository,
    files: &mut Vec<String>,
    tracks: &[Tracks],
) -> laurus_git::Result<()> {
    if tracks.is_empty() {
        return Ok(());
    }

    let attributes = repository.attributes_file();

    repository.track(tracks)?;

    if !files.contains(&attributes) {
        files.push(attributes);
    }

    Ok(())
}

fn unless_stopped(readied: laurus_git::Result<()>) -> laurus_git::Result<Option<GitError>> {
    match readied {
        Ok(()) => Ok(None),
        Err(GitError::Stopped) => Err(GitError::Stopped),
        Err(error) => Ok(Some(error)),
    }
}

fn done_but(done: Done, unfetched: Option<GitError>) -> Vec<Told> {
    std::iter::once(Told::Done(done))
        .chain(unfetched.map(|error| Told::Failed(Deed::Fetching, error)))
        .collect()
}

fn kept_for_the_remote(formatter: &mut fmt::Formatter<'_>, spare: &Spare) -> fmt::Result {
    match spare.kept_for_the_remote {
        0 => Ok(()),
        1 => formatter.write_str("; 1 more stays, since the remote does not have it"),

        count => write!(
            formatter,
            "; {count} more stay, since the remote does not have them"
        ),
    }
}

fn in_conflict(files: &[String]) -> String {
    match files.len() {
        1 => "1 file is in conflict".to_owned(),
        count => format!("{count} files are in conflict"),
    }
}

pub const fn side_named(side: Side) -> &'static str {
    match side {
        Side::Ours => "Ours",
        Side::Theirs => "Theirs",
        Side::AsEdited => "As edited",
    }
}

impl fmt::Display for Done {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Made(folder) => {
                write!(formatter, "Made a git repository in {}", folder.display())
            }

            Self::Committed { id, files: 1 } => {
                write!(formatter, "Committed 1 file as {}", id.short())
            }

            Self::Committed { id, files } => {
                write!(formatter, "Committed {files} files as {}", id.short())
            }

            Self::Switched(branch) => write!(formatter, "Switched to {branch}"),

            Self::Branched(branch) => {
                write!(formatter, "Made the branch {branch} and switched to it")
            }

            Self::Pulled(Merged::UpToDate) => formatter.write_str("Nothing to pull: up to date"),

            Self::Pulled(Merged::FastForwarded { commits: count }) => {
                write!(formatter, "Pulled {}", commits(*count))
            }

            Self::Pulled(Merged::Committed { id }) => {
                write!(formatter, "Pulled and merged as {}", id.short())
            }

            Self::Pulled(Merged::Conflicted { files }) => write!(
                formatter,
                "Pulled, and {}: settle each in the Git pane",
                in_conflict(files)
            ),

            Self::Merged {
                branch,
                merged: Merged::UpToDate,
            } => write!(formatter, "{branch} is merged already"),

            Self::Merged {
                branch,
                merged: Merged::FastForwarded { commits: count },
            } => write!(
                formatter,
                "Merged {branch} by a fast-forward of {}",
                commits(*count)
            ),

            Self::Merged {
                branch,
                merged: Merged::Committed { id },
            } => write!(formatter, "Merged {branch} as {}", id.short()),

            Self::Merged {
                branch,
                merged: Merged::Conflicted { files },
            } => write!(
                formatter,
                "Merging {branch}, {}: settle each in the Git pane",
                in_conflict(files)
            ),

            Self::ThrownAway(files) => write!(
                formatter,
                "Threw away the changes of {}",
                counted(*files, "file", "files")
            ),

            Self::PutAside(files) => write!(
                formatter,
                "Put aside the changes of {}",
                counted(*files, "file", "files")
            ),

            Self::TakenBack(TakenBack::Whole) => {
                formatter.write_str("Took back what was put aside")
            }

            Self::TakenBack(TakenBack::Conflicted { files }) => write!(
                formatter,
                "Nothing was taken back, since {} with what was committed since: it stays put aside",
                in_conflict(files)
            ),

            Self::ForgottenAside => formatter.write_str("Threw away what was put aside"),

            Self::Mended { id, files: 0 } => {
                write!(formatter, "Mended the last commit as {}", id.short())
            }

            Self::Mended { id, files } => write!(
                formatter,
                "Mended {} into the last commit as {}",
                counted(*files, "file", "files"),
                id.short()
            ),

            Self::Renamed { from, to } => {
                write!(formatter, "Renamed the branch {from} to {to}")
            }

            Self::Removed(name) => write!(formatter, "Removed the branch {name}"),

            Self::Unmerged {
                name,
                commits: count,
            } => write!(
                formatter,
                "{name} stays, since {} only it has would be lost",
                commits(*count)
            ),

            Self::Settled { file, side } => {
                write!(
                    formatter,
                    "Settled {file}: {}",
                    side_named(*side).to_lowercase()
                )
            }

            Self::SettledByEntity { file, let_go } => {
                write!(formatter, "Settled {file}: entity by entity")?;

                let let_go: Vec<&str> = let_go.iter().map(EntityId::as_str).collect();

                match let_go.as_slice() {
                    [] => Ok(()),
                    [one] => write!(formatter, "; {one} hung from what is no longer there"),

                    many => write!(
                        formatter,
                        "; {} hung from what is no longer there",
                        many.join(", ")
                    ),
                }
            }

            Self::Finished(id) => write!(formatter, "Finished the merge as {}", id.short()),
            Self::Aborted => formatter.write_str("Aborted the merge"),

            Self::Fetched(Fetched { files, bytes }) => write!(
                formatter,
                "Fetched {}, {}",
                large_files(*files),
                sized(*bytes)
            ),

            Self::Tracked(tracks) => {
                let said: Vec<String> = tracks.iter().map(pattern_said).collect();

                write!(
                    formatter,
                    "{} goes to Git LFS from the next commit on",
                    said.join(", ")
                )
            }

            Self::Lacking { files, bytes } => write!(
                formatter,
                "{} of this project, {}, not fetched yet: fetch them in the Git pane",
                large_files(*files),
                sized(*bytes)
            ),

            Self::Spare(spare) => {
                match spare.files {
                    0 => formatter.write_str("No large file can be freed")?,

                    files => write!(
                        formatter,
                        "{}, {}, can be freed in the Git pane",
                        large_files(files),
                        sized(spare.bytes)
                    )?,
                }

                kept_for_the_remote(formatter, spare)
            }

            Self::Freed(spare) => {
                write!(
                    formatter,
                    "Freed {}, {}",
                    large_files(spare.files),
                    sized(spare.bytes)
                )?;
                kept_for_the_remote(formatter, spare)
            }

            Self::ToldLocks(Locks::Unasked | Locks::NotKept) => {
                formatter.write_str("The host of this repository keeps no locks")
            }

            Self::ToldLocks(Locks::Kept(locks)) => match locks.len() {
                0 => formatter.write_str("No file is locked"),
                1 => formatter.write_str("1 file is locked"),
                count => write!(formatter, "{count} files are locked"),
            },

            Self::Locked(file) => write!(formatter, "Locked {file}"),

            Self::Unlocked(lock) if lock.is_ours => write!(formatter, "Unlocked {}", lock.file),

            Self::Unlocked(lock) => write!(
                formatter,
                "Took the lock of {} from {}",
                lock.file, lock.owner
            ),

            Self::Pushed(Pushed::UpToDate) => formatter.write_str("Nothing to push: up to date"),

            Self::Pushed(Pushed::Sent { commits: count }) => {
                write!(formatter, "Pushed {}", commits(*count))
            }
        }
    }
}

impl Locks {
    pub fn of(&self, file: &str) -> Option<&Lock> {
        match self {
            Self::Unasked | Self::NotKept => None,
            Self::Kept(locks) => locks.get(file),
        }
    }

    fn told(locks: Option<Vec<Lock>>) -> Self {
        locks.map_or(Self::NotKept, |locks| {
            Self::Kept(
                locks
                    .into_iter()
                    .map(|lock| (lock.file.clone(), lock))
                    .collect(),
            )
        })
    }
}

pub fn refuses_what_wants_a_lock(path: &Path) -> Result<()> {
    let is_read_only = fs::metadata(path).is_ok_and(|metadata| metadata.permissions().readonly());
    let wants_a_lock = is_read_only
        && path
            .parent()
            .and_then(|folder| Repository::open(folder).ok().flatten())
            .and_then(|repository| {
                let file = repository.file_of(path)?;

                repository.wants_a_lock(&file).ok()
            })
            .unwrap_or_default();

    if wants_a_lock {
        return Err(Error::WantsALock {
            path: path.to_owned(),
        });
    }

    Ok(())
}

fn compared(
    repository: &Repository,
    of: &Of,
    registry: &Registry,
) -> laurus_git::Result<(Diff, AsScene)> {
    Ok(match of {
        Of::Working(file) => {
            let diff = repository.diff(file)?;
            let contents = || repository.contents(file);

            let as_scene = AsScene::of(file, &diff, contents, registry)?;

            (diff, as_scene)
        }

        Of::InCommit(id, file) => {
            let diff = repository.diff_in(*id, file)?;
            let contents = || repository.contents_in(*id, file);

            let as_scene = AsScene::of(file, &diff, contents, registry)?;

            (diff, as_scene)
        }

        Of::Conflicted(file) => (repository.diff_in_conflict(file)?, AsScene::Not),
    })
}

impl Server {
    const fn of(folder: PathBuf, progress: Progress) -> Self {
        Self {
            folder,
            repository: None,
            progress,
            keeps_no_locks: false,
        }
    }

    fn deed_of(asked: &Asked) -> Deed {
        match asked {
            Asked::Look => Deed::Looking,

            Asked::MindLocks
            | Asked::History
            | Asked::Diff(..)
            | Asked::Reconcile(..)
            | Asked::ChangedBy(_) => Deed::Reading,

            Asked::Make => Deed::Making,
            Asked::Commit { .. } => Deed::Committing,
            Asked::SwitchTo(_) => Deed::Switching,
            Asked::MakeBranch(_) => Deed::Branching,
            Asked::Pull => Deed::Pulling,
            Asked::Push => Deed::Pushing,
            Asked::Merge(_) => Deed::Merging,
            Asked::ThrowAway(_) => Deed::ThrowingAway,
            Asked::PutAside { .. } => Deed::PuttingAside,
            Asked::TakeBack(_) => Deed::TakingBack,
            Asked::ForgetAside(_) => Deed::ForgettingAside,
            Asked::Mend { .. } => Deed::Mending,
            Asked::RenameBranch { .. } => Deed::Renaming,
            Asked::RemoveBranch { .. } => Deed::Removing,
            Asked::Settle(..) | Asked::SettleAs { .. } => Deed::Settling,
            Asked::FinishMerge(_) => Deed::Finishing,
            Asked::AbortMerge => Deed::Aborting,
            Asked::FetchLargeFiles => Deed::Fetching,
            Asked::Track(_) => Deed::Tracking,
            Asked::LookForSpare => Deed::SeekingSpare,
            Asked::FreeLargeFiles => Deed::Freeing,
            Asked::AskForLocks => Deed::AskingForLocks,
            Asked::Lock(_) => Deed::Locking,
            Asked::Unlock { .. } => Deed::Unlocking,
        }
    }

    fn opened(&mut self) -> laurus_git::Result<Option<&mut Repository>> {
        if self.repository.is_none() {
            self.repository = Repository::open(&self.folder)?;
        }

        Ok(self.repository.as_mut())
    }

    fn locks_after(&mut self, deed: Deed, told: &[Told]) -> Option<Locks> {
        let is_worth_asking = told.iter().all(|told| {
            !matches!(
                told,
                Told::Failed(_, error) if !matches!(error, GitError::LockedAlready { .. })
            )
        });
        let keeps_large_files = told.iter().any(
            |told| matches!(told, Told::Looked(look) if look.large.sorts.iter().any(|sort| sort.is_tracked)),
        );

        let is_asked = match deed {
            Deed::Locking | Deed::Unlocking => is_worth_asking,

            Deed::Pulling | Deed::Pushing => {
                is_worth_asking && keeps_large_files && !self.keeps_no_locks
            }

            _ => false,
        };

        if !is_asked {
            return None;
        }

        match self.repository.as_ref()?.locks(&self.progress) {
            Ok(locks) => {
                self.keeps_no_locks = locks.is_none();

                Some(Locks::told(locks))
            }

            Err(error) => {
                tracing::warn!(%error, "the remote would not say what is locked");

                None
            }
        }
    }

    fn answer(&mut self, asked: Asked) -> Vec<Told> {
        let deed = Self::deed_of(&asked);
        let was_open = self.repository.is_some();

        let mut told = match self.answered(asked) {
            Ok(told) => told,
            Err(error) => vec![Told::Failed(deed, error)],
        };

        if !was_open {
            let root = self
                .repository
                .as_ref()
                .map(|repository| repository.root().to_owned());

            told.insert(0, Told::Opened(root));
        }

        let looks_again = deed != Deed::Looking && deed != Deed::Reading;

        if looks_again && let Ok(Some(repository)) = self.opened() {
            match repository.looked() {
                Ok(look) => told.push(Told::Looked(Box::new(look))),
                Err(error) => told.push(Told::Failed(Deed::Looking, error)),
            }

            if matches!(
                deed,
                Deed::Committing
                    | Deed::Switching
                    | Deed::Pulling
                    | Deed::Branching
                    | Deed::Merging
                    | Deed::Mending
                    | Deed::Finishing
                    | Deed::Aborting
            ) {
                match repository.history(MOST_COMMITS) {
                    Ok(history) => told.push(Told::History(history)),
                    Err(error) => told.push(Told::Failed(Deed::Reading, error)),
                }
            }
        }

        told.extend(self.locks_after(deed, &told).map(Told::Locks));
        told.push(Told::Answered);
        told
    }

    fn answered(&mut self, asked: Asked) -> laurus_git::Result<Vec<Told>> {
        if let Asked::Make = asked {
            self.repository = Some(Repository::made(&self.folder)?);

            return Ok(vec![Told::Done(Done::Made(self.folder.clone()))]);
        }

        let progress = self.progress.clone();

        let Some(repository) = self.opened()? else {
            return Ok(Vec::new());
        };

        Ok(vec![match asked {
            Asked::Make => return Ok(Vec::new()),

            Asked::MindLocks => {
                repository.minds_every_lock();

                return Ok(Vec::new());
            }

            Asked::Look => Told::Looked(Box::new(repository.looked()?)),
            Asked::History => Told::History(repository.history(MOST_COMMITS)?),

            Asked::Diff(of, registry) => {
                let (diff, as_scene) = compared(repository, &of, &registry)?;

                Told::Diff(of, diff, as_scene)
            }

            Asked::Reconcile(file, registry) => {
                let sides = repository.sides_of(&file)?;

                Told::Reconciled(file, Box::new(Reconciled::from(&sides, &registry)))
            }

            Asked::ChangedBy(id) => Told::ChangedBy(id, repository.changed_by(id)?),

            Asked::Commit {
                mut files,
                message,
                tracks,
            } => {
                tracks_along(repository, &mut files, &tracks)?;

                let id = repository.commit_files(&files, &message)?;

                Told::Done(Done::Committed {
                    id,
                    files: files.len(),
                })
            }

            Asked::SwitchTo(branch) => {
                let unfetched = unless_stopped(repository.readies_a_switch_to(&branch, &progress))?;

                repository.switch_to(&branch)?;

                return Ok(done_but(Done::Switched(branch), unfetched));
            }

            Asked::MakeBranch(branch) => {
                repository.make_branch(&branch)?;

                Told::Done(Done::Branched(branch))
            }

            Asked::Pull => {
                let pulled = repository.pull(&progress)?;

                return Ok(done_but(
                    Done::Pulled(pulled.merged),
                    pulled.unfetched.map(|error| *error),
                ));
            }

            Asked::Push => Told::Done(Done::Pushed(repository.push(&progress)?)),

            Asked::Merge(branch) => {
                let unfetched = unless_stopped(repository.readies_a_merge_of(&branch, &progress))?;
                let merged = repository.merge_branch(&branch)?;

                return Ok(done_but(Done::Merged { branch, merged }, unfetched));
            }

            Asked::ThrowAway(files) => {
                Told::Done(Done::ThrownAway(repository.throws_away(&files)?))
            }

            Asked::PutAside { files, message } => {
                repository.puts_aside(&files, &message)?;

                Told::Done(Done::PutAside(files.len()))
            }

            Asked::TakeBack(id) => Told::Done(Done::TakenBack(repository.takes_back(id)?)),

            Asked::ForgetAside(id) => {
                repository.forgets_aside(id)?;

                Told::Done(Done::ForgottenAside)
            }

            Asked::Mend {
                mut files,
                message,
                tracks,
            } => {
                tracks_along(repository, &mut files, &tracks)?;

                let id = repository.mends(&files, &message)?;

                Told::Done(Done::Mended {
                    id,
                    files: files.len(),
                })
            }

            Asked::RenameBranch { from, to } => {
                repository.renames_branch(&from, &to)?;

                Told::Done(Done::Renamed { from, to })
            }

            Asked::RemoveBranch { name, may_lose } => {
                let commits = repository.commits_only_on(&name)?;

                if commits > may_lose {
                    Told::Done(Done::Unmerged { name, commits })
                } else {
                    repository.removes_branch(&name, may_lose)?;

                    Told::Done(Done::Removed(name))
                }
            }

            Asked::Settle(file, side) => {
                repository.settle(&file, side)?;

                Told::Done(Done::Settled { file, side })
            }

            Asked::SettleAs { file, text, let_go } => {
                repository.settle_as(&file, text.as_bytes())?;

                Told::Done(Done::SettledByEntity { file, let_go })
            }

            Asked::FinishMerge(message) => {
                Told::Done(Done::Finished(repository.finish_merge(&message)?))
            }

            Asked::AbortMerge => {
                repository.abort_merge()?;

                Told::Done(Done::Aborted)
            }

            Asked::FetchLargeFiles => {
                Told::Done(Done::Fetched(repository.fetch_large_files(&progress)?))
            }

            Asked::Track(tracks) => {
                repository.track(&tracks)?;

                Told::Done(Done::Tracked(tracks))
            }

            Asked::LookForSpare => {
                Told::Done(Done::Spare(repository.spare_large_files(&progress)?))
            }

            Asked::FreeLargeFiles => {
                Told::Done(Done::Freed(repository.frees_large_files(&progress)?))
            }

            Asked::AskForLocks => {
                let locks = repository.locks(&progress)?;

                self.keeps_no_locks = locks.is_none();

                Told::Done(Done::ToldLocks(Locks::told(locks)))
            }

            Asked::Lock(file) => Told::Done(Done::Locked(repository.lock(&file, &progress)?.file)),

            Asked::Unlock { lock, by_force } => {
                repository.unlock(&lock, by_force, &progress)?;

                Told::Done(Done::Unlocked(lock))
            }
        }])
    }
}

impl Thread {
    fn started(folder: PathBuf, progress: Progress) -> Result<Self> {
        let (asks, asked) = channel::<Asked>();
        let (tells, told) = channel();
        let stopping = progress.clone();

        let thread = Builder::new()
            .name(SERVER.to_owned())
            .spawn(move || {
                let mut server = Server::of(folder, progress);

                for asked in asked {
                    for told in server.answer(asked) {
                        if tells.send(told).is_err() {
                            return;
                        }
                    }
                }
            })
            .map_err(|source| Error::GitNotStarted { source })?;

        Ok(Self {
            asks: Some(asks),
            told,
            thread: Some(thread),
            progress: stopping,
        })
    }
}

impl Drop for Thread {
    fn drop(&mut self) {
        self.asks = None;
        self.progress.stops();

        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

impl Default for Versions {
    fn default() -> Self {
        Self {
            serving: Serving::Nowhere,
            progress: Progress::default(),
            root: None,
            is_known: false,
            look: None,
            history: Vec::new(),
            changed_by: None,
            diff: None,
            as_scene: AsScene::Not,
            times_diffed: 0,
            reconciled: None,
            going: None,
            locks: Locks::Unasked,
            changed: BTreeMap::new(),
            waits: 0,
            looks: false,
            times_changed: 0,
            since: Duration::ZERO,
        }
    }
}

impl Versions {
    pub fn of(folder: &Path, at_once: bool) -> Result<Self> {
        let progress = Progress::default();
        let folder = std::path::absolute(folder).unwrap_or_else(|_| folder.to_owned());

        let serving = if at_once {
            Serving::AtOnce(
                Box::new(Server::of(folder, progress.clone())),
                VecDeque::new(),
            )
        } else {
            Serving::OnAThread(Thread::started(folder, progress.clone())?)
        };

        let mut versions = Self {
            serving,
            progress,
            ..Self::default()
        };

        versions.looks_again();
        versions.asks(Asked::History);
        versions.asks(Asked::MindLocks);

        Ok(versions)
    }

    #[cfg(test)]
    pub fn is_waiting(&self) -> bool {
        self.waits > 0
    }

    pub fn is_a_repository(&self) -> bool {
        self.root.is_some()
    }

    pub fn steps(&self) -> Vec<Step> {
        self.progress.steps()
    }

    pub fn kind_of(&self, path: &Path) -> Option<Kind> {
        if self.changed.is_empty() {
            return None;
        }

        let path = std::path::absolute(path).ok()?;

        self.changed.get(&path).copied()
    }

    pub fn file_of(&self, path: &Path) -> Option<String> {
        let path = std::path::absolute(path).ok()?;
        let within = path.strip_prefix(self.root.as_ref()?).ok()?;

        within
            .iter()
            .map(|part| part.to_str())
            .collect::<Option<Vec<_>>>()
            .map(|parts| parts.join("/"))
    }

    pub fn lock_of(&self, path: &Path) -> Option<&Lock> {
        match &self.locks {
            Locks::Kept(locks) if !locks.is_empty() => locks.get(&self.file_of(path)?),
            Locks::Unasked | Locks::NotKept | Locks::Kept(_) => None,
        }
    }

    pub fn may_lock(&self) -> bool {
        self.locks != Locks::NotKept
            && self
                .look
                .as_ref()
                .is_some_and(|look| look.tracking.is_some())
    }

    pub fn looks_again(&mut self) {
        self.times_changed += 1;
        self.looks_at_what_changed();
    }

    pub const fn times_changed(&self) -> u64 {
        self.times_changed
    }

    fn looks_at_what_changed(&mut self) {
        if !self.looks && !matches!(self.serving, Serving::Nowhere) {
            self.looks = true;
            self.asks(Asked::Look);
        }
    }

    pub fn follows(&mut self, passed: Duration, is_seen: bool) {
        self.since += passed;

        if is_seen && self.since >= LOOKS_EVERY {
            self.looks_at_what_changed();
        }
    }

    pub fn shows(&mut self, of: Of, registry: &Registry) {
        if self.diff.as_ref().is_none_or(|(shown, _)| *shown != of) {
            self.diff = None;
            self.asks(Asked::Diff(of, Box::new(registry.clone())));
        }
    }

    pub fn reconciles(&mut self, file: &str, registry: &Registry) {
        if self
            .reconciled
            .as_ref()
            .is_none_or(|(shown, _)| shown != file)
        {
            self.reconciled = None;
            self.asks(Asked::Reconcile(
                file.to_owned(),
                Box::new(registry.clone()),
            ));
        }
    }

    pub fn shows_the_changes_of(&mut self, id: Id) {
        if self
            .changed_by
            .as_ref()
            .is_none_or(|(shown, _)| *shown != id)
        {
            self.changed_by = None;
            self.diff = None;
            self.asks(Asked::ChangedBy(id));
        }
    }

    pub fn makes_a_repository(&mut self) {
        self.does(Deed::Making, Asked::Make);
    }

    pub fn commits(&mut self, files: Vec<String>, message: String, tracks: Vec<Tracks>) {
        self.does(
            Deed::Committing,
            Asked::Commit {
                files,
                message,
                tracks,
            },
        );
    }

    pub fn fetches_large_files(&mut self) {
        self.does(Deed::Fetching, Asked::FetchLargeFiles);
    }

    pub fn tracks(&mut self, tracks: Vec<Tracks>) {
        self.does(Deed::Tracking, Asked::Track(tracks));
    }

    pub fn seeks_spare_large_files(&mut self) {
        self.does(Deed::SeekingSpare, Asked::LookForSpare);
    }

    pub fn frees_large_files(&mut self) {
        self.does(Deed::Freeing, Asked::FreeLargeFiles);
    }

    pub fn asks_for_locks(&mut self) {
        self.does(Deed::AskingForLocks, Asked::AskForLocks);
    }

    pub fn locks(&mut self, file: String) {
        self.does(Deed::Locking, Asked::Lock(file));
    }

    pub fn unlocks(&mut self, lock: Box<Lock>) {
        let by_force = false;

        self.does(Deed::Unlocking, Asked::Unlock { lock, by_force });
    }

    pub fn takes_the_lock_away(&mut self, lock: Box<Lock>) {
        let by_force = true;

        self.does(Deed::Unlocking, Asked::Unlock { lock, by_force });
    }

    pub fn stops(&self) {
        if self.going.is_some_and(Deed::can_be_stopped) {
            self.progress.stops();
        }
    }

    pub fn switches_to(&mut self, branch: String) {
        self.does(Deed::Switching, Asked::SwitchTo(branch));
    }

    pub fn makes_a_branch(&mut self, branch: String) {
        self.does(Deed::Branching, Asked::MakeBranch(branch));
    }

    pub fn pulls(&mut self) {
        self.does(Deed::Pulling, Asked::Pull);
    }

    pub fn pushes(&mut self) {
        self.does(Deed::Pushing, Asked::Push);
    }

    pub fn merges(&mut self, branch: String) {
        self.does(Deed::Merging, Asked::Merge(branch));
    }

    pub fn throws_away(&mut self, files: Vec<String>) {
        self.does(Deed::ThrowingAway, Asked::ThrowAway(files));
    }

    pub fn puts_aside(&mut self, files: Vec<String>, message: String) {
        self.does(Deed::PuttingAside, Asked::PutAside { files, message });
    }

    pub fn takes_back(&mut self, id: Id) {
        self.does(Deed::TakingBack, Asked::TakeBack(id));
    }

    pub fn forgets_aside(&mut self, id: Id) {
        self.does(Deed::ForgettingAside, Asked::ForgetAside(id));
    }

    pub fn mends(&mut self, files: Vec<String>, message: String, tracks: Vec<Tracks>) {
        self.does(
            Deed::Mending,
            Asked::Mend {
                files,
                message,
                tracks,
            },
        );
    }

    pub fn renames_a_branch(&mut self, from: String, to: String) {
        self.does(Deed::Renaming, Asked::RenameBranch { from, to });
    }

    pub fn removes_a_branch(&mut self, name: String, may_lose: usize) {
        self.does(Deed::Removing, Asked::RemoveBranch { name, may_lose });
    }

    pub fn settles(&mut self, file: String, side: Side) {
        self.does(Deed::Settling, Asked::Settle(file, side));
    }

    pub fn settles_as(&mut self, file: String, text: String, let_go: BTreeSet<EntityId>) {
        self.does(Deed::Settling, Asked::SettleAs { file, text, let_go });
    }

    pub fn finishes_the_merge(&mut self, message: String) {
        self.does(Deed::Finishing, Asked::FinishMerge(message));
    }

    pub fn aborts_the_merge(&mut self) {
        self.does(Deed::Aborting, Asked::AbortMerge);
    }

    fn does(&mut self, deed: Deed, asked: Asked) {
        if self.going.is_none() && !matches!(self.serving, Serving::Nowhere) {
            self.going = Some(deed);
            self.progress.starts_over();
            self.asks(asked);
        }
    }

    fn asks(&mut self, asked: Asked) {
        let is_asked = match &mut self.serving {
            Serving::Nowhere => false,

            Serving::OnAThread(thread) => thread
                .asks
                .as_ref()
                .is_some_and(|asks| asks.send(asked).is_ok()),

            Serving::AtOnce(server, told) => {
                told.extend(server.answer(asked));

                true
            }
        };

        if is_asked {
            self.waits += 1;
        }
    }

    fn told(&mut self) -> Option<Result<Told>> {
        match &mut self.serving {
            Serving::Nowhere => None,
            Serving::AtOnce(_, told) => told.pop_front().map(Ok),

            Serving::OnAThread(thread) => match thread.told.try_recv() {
                Ok(told) => Some(Ok(told)),
                Err(TryRecvError::Empty) => None,

                Err(TryRecvError::Disconnected) => {
                    self.serving = Serving::Nowhere;
                    self.waits = 0;
                    self.going = None;

                    Some(Err(Error::GitStopped))
                }
            },
        }
    }

    pub fn hears(&mut self) -> Vec<Result<Done>> {
        let mut heard = Vec::new();

        while let Some(told) = self.told() {
            let told = match told {
                Ok(told) => told,

                Err(error) => {
                    heard.push(Err(error));

                    continue;
                }
            };

            match told {
                Told::Opened(root) => {
                    self.root = root;
                    self.is_known = true;
                }

                Told::Answered => self.waits = self.waits.saturating_sub(1),

                Told::Looked(look) => {
                    self.looks = false;
                    self.since = Duration::ZERO;

                    let missing = &look.large.missing;

                    if self.look.is_none() && !missing.is_empty() {
                        heard.push(Ok(Done::Lacking {
                            files: missing.len(),
                            bytes: missing.iter().map(|missing| missing.bytes).sum(),
                        }));
                    }

                    self.takes_in(*look);
                }

                Told::History(history) => self.history = history,

                Told::Diff(of, diff, as_scene) => {
                    self.diff = Some((of, diff));
                    self.as_scene = as_scene;
                    self.times_diffed += 1;
                }

                Told::Reconciled(file, reconciled) => self.reconciled = Some((file, reconciled)),
                Told::ChangedBy(id, changes) => self.changed_by = Some((id, changes)),

                Told::Locks(locks) => self.locks = locks,

                Told::Done(done) => {
                    self.going = None;

                    if let Done::ToldLocks(locks) = &done {
                        self.locks = locks.clone();
                    }

                    heard.push(Ok(done));
                }

                Told::Failed(deed, source) => {
                    if deed == Deed::Looking {
                        self.looks = false;
                        self.since = Duration::ZERO;
                    }

                    if self.going == Some(deed) {
                        self.going = None;
                    }

                    heard.push(Err(Error::Versioning {
                        deed,
                        source: Box::new(source),
                    }));
                }
            }
        }

        heard
    }

    fn takes_in(&mut self, look: Look) {
        let root = self.root.clone().unwrap_or_default();

        self.changed = look
            .changes
            .iter()
            .map(|change| (root.join(&change.file), change.kind))
            .collect();

        if let Some((Of::Working(file), _)) = &self.diff
            && !look.changes.iter().any(|change| change.file == *file)
        {
            self.diff = None;
        }

        let merging = |look: &Look| look.merging.as_ref().map(|merging| merging.theirs);
        let is_another_merge = self.look.as_ref().and_then(merging) != merging(&look);
        let is_settled = |file: &String| {
            is_another_merge
                || !look
                    .merging
                    .as_ref()
                    .is_some_and(|merging| merging.conflicts.contains(file))
        };

        if let Some((Of::Conflicted(file), _)) = &self.diff
            && is_settled(file)
        {
            self.diff = None;
        }

        if let Some((file, _)) = &self.reconciled
            && is_settled(file)
        {
            self.reconciled = None;
        }

        self.look = Some(look);
    }
}
