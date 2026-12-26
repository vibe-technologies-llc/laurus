use std::{fmt, io, path::PathBuf};

use crate::large::{Broken, Oid, Owner};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    Opening,
    Making,
    LookingAtChanges,
    ReadingTheHead,
    ReadingATree,
    ReadingABlob,
    WritingABlob,
    WritingATree,
    Committing,
    ReadingTheIndex,
    WritingTheIndex,
    ReadingHistory,
    ComparingTrees,
    ListingBranches,
    MovingAReference,
    ReadingTheConfiguration,
    FindingTheRemote,
    Connecting,
    ShakingHands,
    Fetching,
    CountingWhatToSend,
    Packing,
    Merging,
    ReadingAttributes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NotAFastForward,
    FetchFirst,
    Declined,
    Unexplained,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("git failed while {doing}")]
    Git {
        doing: Doing,
        #[source]
        source: Box<gix::Error>,
    },
    #[error("{} could not be read", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} could not be written", path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is held by another program at work on the repository", path.display())]
    Locked { path: PathBuf },
    #[error("{} is no folder inside the repository", folder.display())]
    OutsideTheRepository { folder: PathBuf },
    #[error("{file} leads out of the repository's folder, so it was not written")]
    LeadsOut { file: String },
    #[error("there is no author to commit as: set user.name and user.email in git's configuration")]
    NoAuthor,
    #[error("nothing was chosen to commit")]
    NothingChosen,
    #[error("a commit needs a message")]
    NoMessage,
    #[error("what was chosen has no change to commit")]
    NothingChanged,
    #[error("there is no commit yet")]
    NoCommits,
    #[error("no commit is named {id}")]
    NoSuchCommit { id: String },
    #[error("no branch is named {name}")]
    NoSuchBranch { name: String },
    #[error("a branch named {name} is there already")]
    BranchExists { name: String },
    #[error("{name} cannot name a branch")]
    NotABranchName { name: String },
    #[error("the head is on no branch")]
    OnNoBranch,
    #[error("{count} files have changes not committed: commit them first")]
    Uncommitted { count: usize },
    #[error("{file} is not in git and would be written over: move it first")]
    WouldWriteOver { file: String },
    #[error("{file} is not of this project, so it was left as it is")]
    OutsideTheProject { file: String },
    #[error("the last commit is a merge, which is not mended")]
    MendsAMerge,
    #[error("the last commit is on {branch} already: mending it would need a forced push")]
    OnTheRemote { branch: String },
    #[error("the last commit would be left with no change")]
    LeftEmpty,
    #[error("nothing put aside is named {id}")]
    NotPutAside { id: String },
    #[error("the branch {name} is in the way of that name")]
    BranchInTheWay { name: String },
    #[error("the project stands on {name}: switch to another branch first")]
    StandsOnIt { name: String },
    #[error("another working folder of the repository stands on {name}")]
    CheckedOutElsewhere { name: String },
    #[error("removing {name} would lose {commits} commits that are on no other branch")]
    WouldLose { name: String, commits: usize },
    #[error("the repository has no remote to reach")]
    NoRemote,
    #[error("{url} is reached over {scheme}, which is not built: folders, ssh, git and http are")]
    UnreachableScheme { url: String, scheme: String },
    #[error("the remote has no branch {branch}")]
    NotOnTheRemote { branch: String },
    #[error("a merge is underway: finish it or abort it first")]
    MergeUnderway,
    #[error("no merge is underway")]
    NotMerging,
    #[error("{file} is not in conflict")]
    NotConflicted { file: String },
    #[error("{count} files are still in conflict: settle each first")]
    Unsettled { count: usize },
    #[error("the remote's {branch} has commits not pulled yet: pull first")]
    BehindTheRemote { branch: String },
    #[error("the remote refused {branch} ({refusal})")]
    Refused { branch: String, refusal: Refusal },
    #[error("the remote could not take what was sent in")]
    NotUnpacked,
    #[error("the remote said nothing of {branch}")]
    Unanswered { branch: String },
    #[error("the remote does not report what it did with a push")]
    Unreported,
    #[error("what was pushed could not be sent")]
    Sending {
        #[source]
        source: io::Error,
    },
    #[error("what the remote answered a push could not be read")]
    Answer {
        #[source]
        source: io::Error,
    },
    #[error("stopped")]
    Stopped,
    #[error("{} stands for a large file and is broken", path.display())]
    BrokenPointer {
        path: PathBuf,
        #[source]
        reason: Broken,
    },
    #[error(
        "{file} would go to Git LFS by a rule that is not committed: choose .gitattributes too"
    )]
    NotTrackedInTheCommit { file: String },
    #[error(
        "the remote does not have {count} of the large files: whoever made them has to push them"
    )]
    LackedByTheRemote { count: usize },
    #[error("{count} of the large files to send are not here: fetch them first")]
    LackedHere { count: usize },
    #[error("a large file came with {came} bytes where {promised} were promised ({oid})")]
    AnotherLength { oid: Oid, promised: u64, came: u64 },
    #[error("a large file came as something else than was promised ({oid})")]
    AnotherDigest { oid: Oid },
    #[error("{file} is locked by {owner}: ask them to unlock it")]
    LockedAlready { file: String, owner: Owner },
    #[error("{host} keeps no locks on files")]
    NoLocks { host: String },
    #[error("a remote that is a folder keeps no locks on files")]
    NoLocksInAFolder,
    #[error("the remote says it locked something else than {file}")]
    AnotherLock { file: String },
    #[error("{address} is not where large files may come from")]
    LeadsElsewhere { address: String },
    #[error("{host} keeps no large files that it tells of over ssh")]
    NoLargeFilesOverSsh { host: String },
    #[error("ssh could not be started")]
    NoSsh {
        #[source]
        source: io::Error,
    },
    #[error("what is asked of the remote about large files could not be put in words")]
    Unsayable {
        #[source]
        source: Box<serde_json::Error>,
    },
    #[error("what the remote says of large files could not be read")]
    UnreadableAnswer {
        #[source]
        source: Box<serde_json::Error>,
    },
    #[error("the remote carries large files by {transfer}, which is not built")]
    AnotherTransfer { transfer: String },
    #[error("the remote names large files by {algorithm}, which is not built")]
    AnotherAlgorithm { algorithm: String },
    #[error("the remote says {said} bytes of a large file of {asked} ({oid})")]
    AnotherSize { oid: Oid, asked: u64, said: u64 },
    #[error("the remote tells of a large file nobody asked for")]
    NeverAskedFor,
    #[error("the remote says nothing of a large file it was asked for ({oid})")]
    LeftUnsaid { oid: Oid },
    #[error("the remote asks for more headers than are sent for a large file ({oid})")]
    TooManyHeaders { oid: Oid },
    #[error("the remote asks for a header that is none, {name:?}")]
    NotAHeader { name: String },
    #[error(
        "{host} asks who you are, and no credential helper of git's could say it to its liking"
    )]
    Unknown { host: String },
    #[error("{host} refused a large file with status {status}")]
    Turned { host: String, status: u16 },
    #[error("{host} could not be reached")]
    Unreached {
        host: String,
        #[source]
        source: Box<reqwest::Error>,
    },
    #[error("{host} stopped answering")]
    Silent { host: String },
    #[error("{host} sends on to nowhere")]
    SentOnToNowhere { host: String },
    #[error("{host} sends on without end")]
    SentOnWithoutEnd { host: String },
    #[error("{host} says more than the {most} bytes that were asked for")]
    TooLong { host: String, most: u64 },
    #[error("{} holds no certificate that can be used", path.display())]
    NotACertificate {
        path: PathBuf,
        #[source]
        source: Box<reqwest::Error>,
    },
    #[error("the proxy in git's configuration is none that can be gone through")]
    NotAProxy {
        #[source]
        source: Box<reqwest::Error>,
    },
    #[error("nothing could be made to reach the remote with")]
    NoClient {
        #[source]
        source: Box<reqwest::Error>,
    },
    #[error("nothing could be made to wait for the remote with")]
    NoRuntime {
        #[source]
        source: io::Error,
    },
    #[error("no thread could be started to reach the remote on")]
    NoThread {
        #[source]
        source: io::Error,
    },
    #[error("carrying a large file was cut short")]
    CutShort {
        #[source]
        source: tokio::task::JoinError,
    },
}

impl fmt::Display for Doing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Opening => "opening the repository",
            Self::Making => "making a repository",
            Self::LookingAtChanges => "looking at what changed",
            Self::ReadingTheHead => "reading the head",
            Self::ReadingATree => "reading a tree",
            Self::ReadingABlob => "reading a file's contents",
            Self::WritingABlob => "writing a file's contents",
            Self::WritingATree => "writing a tree",
            Self::Committing => "committing",
            Self::ReadingTheIndex => "reading the index",
            Self::WritingTheIndex => "writing the index",
            Self::ReadingHistory => "reading the history",
            Self::ComparingTrees => "comparing two trees",
            Self::ListingBranches => "listing the branches",
            Self::MovingAReference => "moving a reference",
            Self::ReadingTheConfiguration => "reading the configuration",
            Self::FindingTheRemote => "finding the remote",
            Self::Connecting => "connecting to the remote",
            Self::ShakingHands => "greeting the remote",
            Self::Fetching => "fetching",
            Self::CountingWhatToSend => "counting what to send",
            Self::Packing => "packing what to send",
            Self::Merging => "merging",
            Self::ReadingAttributes => "reading the attributes of files",
        })
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotAFastForward => "not a fast-forward: pull first",
            Self::FetchFirst => "it has commits not pulled yet: pull first",
            Self::Declined => "a hook of the remote declined it",
            Self::Unexplained => "it did not say why",
        })
    }
}

impl Refusal {
    pub(crate) fn said(reason: &str) -> Self {
        if reason.contains("non-fast-forward") {
            Self::NotAFastForward
        } else if reason.contains("fetch first") {
            Self::FetchFirst
        } else if reason.contains("declined") {
            Self::Declined
        } else {
            Self::Unexplained
        }
    }
}

pub(crate) trait Done<T> {
    fn doing(self, doing: Doing) -> Result<T>;
}

impl<T> Done<T> for std::result::Result<T, gix::Error> {
    fn doing(self, doing: Doing) -> Result<T> {
        self.map_err(|source| Error::Git {
            doing,
            source: Box::new(source),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128, "{}", size_of::<Error>());
    }
}
