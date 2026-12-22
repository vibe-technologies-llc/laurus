use std::{collections::BTreeSet, fmt};

use gix::{bstr::ByteSlice, remote::Direction};
use reqwest::{Method, StatusCode};
use serde::{Deserialize, Serialize};

use crate::{
    Repository,
    branches::branch_named,
    committing::leads_out,
    error::{Error, Result},
    large::{
        batch::{Bound, Branch, worded},
        caller::{Caller, Reached, beside, spoken},
        door::elsewhere,
        reach::{Errand, Load, host_of},
    },
    progress::Progress,
};

const LOCKS: &str = "locks";
const VERIFIES: &str = "locks/verify";
const UNLOCKS: &str = "unlock";
const MOST_BYTES_OF_AN_ANSWER: u64 = 8 << 20;
const MOST_PAGES: usize = 200;
const MOST_LETTERS_OF_A_NAME: usize = 120;
const MOST_LETTERS_OF_AN_ID: usize = 256;
const MOST_LETTERS_OF_A_FILE: usize = 4096;
const TELL_OF_NO_LOCKS: [StatusCode; 4] = [
    StatusCode::NOT_FOUND,
    StatusCode::METHOD_NOT_ALLOWED,
    StatusCode::GONE,
    StatusCode::NOT_IMPLEMENTED,
];

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Owner(Option<String>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lock {
    pub id: String,
    pub file: String,
    pub owner: Owner,
    pub since: Option<String>,
    pub is_ours: bool,
}

struct Listed {
    locks: Vec<Lock>,
    is_told_whose: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Page {
    pub locks: Vec<Lock>,
    pub next: Option<String>,
}

#[derive(Deserialize)]
struct Named {
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct Said {
    id: String,
    path: String,
    #[serde(default)]
    locked_at: Option<String>,
    #[serde(default)]
    owner: Option<Named>,
}

#[derive(Deserialize)]
struct Verified {
    #[serde(default)]
    ours: Option<Vec<Said>>,
    #[serde(default)]
    theirs: Option<Vec<Said>>,
    #[serde(default)]
    locks: Option<Vec<Said>>,
    #[serde(default)]
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
struct Answered {
    #[serde(default)]
    lock: Option<Said>,
}

#[derive(Serialize)]
struct Verifying<'a> {
    #[serde(rename = "ref")]
    branch: Branch<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cursor: Option<&'a str>,
}

#[derive(Serialize)]
struct Locking<'a> {
    path: &'a str,
    #[serde(rename = "ref")]
    branch: Branch<'a>,
}

#[derive(Serialize)]
struct Unlocking<'a> {
    force: bool,
    #[serde(rename = "ref")]
    branch: Branch<'a>,
}

struct Asking<'going, 'repository> {
    caller: &'going mut Caller<'repository>,
    branch: &'going str,
}

impl Owner {
    pub fn name(&self) -> Option<&str> {
        self.0.as_deref()
    }

    fn said(name: &str) -> Self {
        let name: String = name
            .chars()
            .filter(|letter| !letter.is_control())
            .take(MOST_LETTERS_OF_A_NAME)
            .collect();
        let name = name.trim();

        Self((!name.is_empty()).then(|| name.to_owned()))
    }
}

impl fmt::Display for Owner {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name().unwrap_or("someone the host does not name"))
    }
}

fn is_an_id(id: &str) -> bool {
    (1..=MOST_LETTERS_OF_AN_ID).contains(&id.len())
        && id != "."
        && id != ".."
        && !id.chars().any(char::is_control)
}

fn read(said: Said, is_ours: bool) -> Option<Lock> {
    let is_a_file = (1..=MOST_LETTERS_OF_A_FILE).contains(&said.path.len())
        && !said.path.chars().any(char::is_control)
        && !leads_out(&said.path);

    (is_a_file && is_an_id(&said.id)).then(|| Lock {
        id: said.id,
        file: said.path,
        owner: said
            .owner
            .map(|owner| Owner::said(&owner.name))
            .unwrap_or_default(),
        since: said.locked_at.map(|since| {
            since
                .chars()
                .filter(|letter| !letter.is_control())
                .take(MOST_LETTERS_OF_A_NAME)
                .collect()
        }),
        is_ours,
    })
}

fn unreadable(source: serde_json::Error) -> Error {
    Error::UnreadableAnswer {
        source: Box::new(source),
    }
}

pub(crate) fn page_of(bytes: &[u8]) -> Result<Page> {
    let said: Verified = serde_json::from_slice(bytes).map_err(unreadable)?;

    let ours = said.ours.into_iter().flatten().map(|lock| (lock, true));
    let theirs = said
        .theirs
        .into_iter()
        .chain(said.locks)
        .flatten()
        .map(|lock| (lock, false));

    Ok(Page {
        locks: ours
            .chain(theirs)
            .filter_map(|(lock, is_ours)| read(lock, is_ours))
            .collect(),
        next: said.next_cursor.filter(|next| !next.is_empty()),
    })
}

pub(crate) fn lock_in(bytes: &[u8], is_ours: bool) -> Result<Option<Lock>> {
    let said: Answered = serde_json::from_slice(bytes).map_err(unreadable)?;

    Ok(said.lock.and_then(|lock| read(lock, is_ours)))
}

impl Asking<'_, '_> {
    fn turned(&self, status: StatusCode) -> Error {
        Error::Turned {
            host: host_of(self.caller.line.home()),
            status: status.as_u16(),
        }
    }

    fn has_none(&self) -> Error {
        Error::NoLocks {
            host: host_of(self.caller.line.home()),
        }
    }

    fn posts(&mut self, path: &str, words: &[u8]) -> Result<(StatusCode, Vec<u8>)> {
        self.caller.says(
            |line| {
                Ok(Errand {
                    method: Method::POST,
                    address: beside(line, path)?,
                    headers: spoken(),
                    load: Load::Words(words.to_vec()),
                })
            },
            MOST_BYTES_OF_AN_ANSWER,
        )
    }

    fn lists(&mut self, cursor: Option<&str>) -> Result<(StatusCode, Vec<u8>)> {
        let branch = self.branch;

        self.caller.says(
            |line| {
                let mut address = beside(line, LOCKS)?;

                address
                    .query_pairs_mut()
                    .append_pair("refspec", branch)
                    .extend_pairs(cursor.map(|cursor| ("cursor", cursor)));

                Ok(Errand {
                    method: Method::GET,
                    address,
                    headers: spoken(),
                    load: Load::Nothing,
                })
            },
            MOST_BYTES_OF_AN_ANSWER,
        )
    }

    fn verified(&mut self, cursor: Option<&str>) -> Result<(StatusCode, Vec<u8>)> {
        let words = worded(&Verifying {
            branch: Branch { name: self.branch },
            cursor,
        })?;

        self.posts(VERIFIES, &words)
    }

    fn all(&mut self) -> Result<Option<Listed>> {
        let mut locks: Vec<Lock> = Vec::new();
        let mut cursor: Option<String> = None;
        let mut may_verify = true;

        for page in 0..MOST_PAGES {
            let (status, said) = if may_verify {
                self.verified(cursor.as_deref())?
            } else {
                self.lists(cursor.as_deref())?
            };

            if may_verify && page == 0 && status == StatusCode::FORBIDDEN {
                may_verify = false;

                continue;
            }

            if TELL_OF_NO_LOCKS.contains(&status) {
                return Ok(None);
            }

            if !status.is_success() {
                return Err(self.turned(status));
            }

            let Page { locks: more, next } = page_of(&said)?;

            locks.extend(more);

            if next.is_none() || next == cursor {
                break;
            }

            cursor = next;
        }

        locks.sort_by(|one, other| one.file.cmp(&other.file));

        Ok(Some(Listed {
            locks,
            is_told_whose: may_verify,
        }))
    }

    fn locks(&mut self, file: &str) -> Result<Lock> {
        let words = worded(&Locking {
            path: file,
            branch: Branch { name: self.branch },
        })?;
        let (status, said) = self.posts(LOCKS, &words)?;

        if TELL_OF_NO_LOCKS.contains(&status) {
            return Err(self.has_none());
        }

        if status == StatusCode::CONFLICT {
            return Err(Error::LockedAlready {
                file: file.to_owned(),
                owner: lock_in(&said, false)?
                    .map(|lock| lock.owner)
                    .unwrap_or_default(),
            });
        }

        if !status.is_success() {
            return Err(self.turned(status));
        }

        lock_in(&said, true)?
            .filter(|lock| lock.file == file)
            .ok_or_else(|| Error::AnotherLock {
                file: file.to_owned(),
            })
    }

    fn unlocks(&mut self, lock: &Lock, by_force: bool) -> Result<()> {
        let mut path = beside(&self.caller.line, LOCKS)?;

        path.path_segments_mut()
            .map_err(|()| elsewhere(&lock.id))?
            .push(&lock.id)
            .push(UNLOCKS);

        let words = worded(&Unlocking {
            force: by_force,
            branch: Branch { name: self.branch },
        })?;
        let (status, _) = self.caller.says(
            |_| {
                Ok(Errand {
                    method: Method::POST,
                    address: path.clone(),
                    headers: spoken(),
                    load: Load::Words(words.clone()),
                })
            },
            MOST_BYTES_OF_AN_ANSWER,
        )?;

        if status.is_success() || status == StatusCode::NOT_FOUND {
            Ok(())
        } else {
            Err(self.turned(status))
        }
    }
}

impl Repository {
    fn asks_for_locks<T>(
        &self,
        progress: &Progress,
        asks: impl FnOnce(&mut Asking<'_, '_>) -> Result<T>,
    ) -> Result<Option<T>> {
        let branch = branch_named(&self.branch_on()?)?;
        let remote = self.remote_for(&branch, Direction::Push)?;
        let step = progress.step("Asking for locks");

        step.init(None, None);

        let Reached::Web(mut caller) = self.reaches(&remote, Bound::There, progress)? else {
            return Ok(None);
        };
        let answer = asks(&mut Asking {
            caller: &mut caller,
            branch: &branch.as_bstr().to_str_lossy(),
        })?;

        caller.is_served()?;

        Ok(Some(answer))
    }

    pub fn locks(&self, progress: &Progress) -> Result<Option<Vec<Lock>>> {
        let listed = self
            .asks_for_locks(progress, |asking| asking.all())?
            .flatten();

        if let Some(listed) = &listed
            && listed.is_told_whose
        {
            self.hears_which_locks_are_held(&listed.locks);
        }

        Ok(listed.map(|listed| listed.locks))
    }

    pub fn lock(&self, file: &str, progress: &Progress) -> Result<Lock> {
        if leads_out(file) {
            return Err(Error::LeadsOut {
                file: file.to_owned(),
            });
        }

        let lock = self
            .asks_for_locks(progress, |asking| asking.locks(file))?
            .ok_or(Error::NoLocksInAFolder)?;

        self.was_locked(&lock.file);

        Ok(lock)
    }

    pub fn unlock(&self, lock: &Lock, by_force: bool, progress: &Progress) -> Result<()> {
        if !lock.is_ours && !by_force {
            return Err(Error::LockedAlready {
                file: lock.file.clone(),
                owner: lock.owner.clone(),
            });
        }

        self.asks_for_locks(progress, |asking| asking.unlocks(lock, by_force))?
            .ok_or(Error::NoLocksInAFolder)?;
        self.was_unlocked(&lock.file);

        Ok(())
    }
}

pub(crate) fn unless_locked_by_others(
    reached: &mut Reached<'_>,
    branch: &str,
    touched: &BTreeSet<String>,
) -> Result<()> {
    let Reached::Web(caller) = reached else {
        return Ok(());
    };

    let locks = match (Asking { caller, branch }).all() {
        Ok(listed) => listed.map(|listed| listed.locks).unwrap_or_default(),
        Err(error @ (Error::Stopped | Error::Unknown { .. })) => return Err(error),

        Err(error) => {
            tracing::warn!(%error, "the remote would not say what is locked");

            return Ok(());
        }
    };

    match locks
        .into_iter()
        .find(|lock| !lock.is_ours && touched.contains(&lock.file))
    {
        Some(lock) => Err(Error::LockedAlready {
            file: lock.file,
            owner: lock.owner,
        }),
        None => Ok(()),
    }
}
