use std::{fmt, io, path::PathBuf};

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
