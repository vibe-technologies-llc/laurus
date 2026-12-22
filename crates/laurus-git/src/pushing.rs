use std::io::Write;

use gix::{
    ObjectId, Url,
    bstr::ByteSlice,
    credentials::{helper::Action, protocol::Outcome},
    hash::Kind as Hash,
    parallel::InOrderIter,
    prompt::Mode,
    protocol::{
        handshake::Ref,
        transport::{
            Protocol, Service,
            client::{
                MessageKind, WriteMode,
                blocking_io::{ExtendedBufRead, ReadlineBufRead, Transport, connect},
            },
        },
    },
    refs::{FullName, transaction::PreviousValue},
    remote::Direction,
    url::Scheme,
};
use gix_pack::data::{
    Version,
    output::{
        bytes::FromEntriesIter,
        count::{self, objects::ObjectExpansion},
        entry::{iter_from_counts, iter_from_counts::Options as Packing},
    },
};

use crate::{
    Repository,
    branches::branch_named,
    error::{Doing, Done, Error, Refusal, Result},
    progress::Progress,
    pulling::remote_name,
};

const UNPACKED: &str = "unpack ok";
const TAKEN: &str = "ok ";
const NOT_TAKEN: &str = "ng ";
const REPORTS: &str = "report-status";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pushed {
    UpToDate,
    Sent { commits: usize },
}

pub(crate) type Answers = Box<dyn FnMut(Action) -> gix::Result<Option<Outcome>>>;

pub(crate) fn answers_of(git: &gix::Repository, url: Url) -> Result<Answers> {
    let (mut cascade, _, mut prompt) = git
        .config_snapshot()
        .credential_helpers(url)
        .doing(Doing::ReadingTheConfiguration)?;

    if prompt.askpass.is_none() {
        prompt.mode = Mode::Disable;
    }

    Ok(Box::new(move |action| {
        cascade.invoke(action, prompt.clone())
    }))
}

fn foreign(error: impl std::error::Error + Send + Sync + 'static) -> gix::Error {
    gix::Error::from_error(error)
}

fn tip_named<'a>(refs: &'a [Ref], name: &FullName) -> Option<&'a ObjectId> {
    refs.iter().find_map(|reference| match reference {
        Ref::Direct {
            full_ref_name,
            object,
        }
        | Ref::Peeled {
            full_ref_name,
            object,
            ..
        }
        | Ref::Symbolic {
            full_ref_name,
            object,
            ..
        } if full_ref_name == name.as_bstr() => Some(object),
        _ => None,
    })
}

fn tips(refs: &[Ref]) -> impl Iterator<Item = ObjectId> + '_ {
    refs.iter().filter_map(|reference| match reference {
        Ref::Direct { object, .. } | Ref::Peeled { object, .. } | Ref::Symbolic { object, .. } => {
            Some(*object)
        }

        Ref::Unborn { .. } => None,
    })
}

impl Repository {
    pub fn push(&self, progress: &Progress) -> Result<Pushed> {
        self.unless_it_hangs(progress, |repository, progress| repository.sends(progress))
    }

    fn sends(&self, progress: &Progress) -> Result<Pushed> {
        let branch = self.branch_on()?;
        let full = branch_named(&branch)?;
        let ours = self.head_commit()?.ok_or(Error::NoCommits)?;
        let remote = self.remote_for(&full, Direction::Push)?;

        let (url, _) = remote
            .sanitized_url_and_version(Direction::Push)
            .doing(Doing::Connecting)?;
        let ssh = match url.scheme {
            Scheme::Ssh => self.git.ssh_connect_options().doing(Doing::Connecting)?,
            _ => Default::default(),
        };

        let mut transport = connect::connect(
            url.clone(),
            connect::Options {
                version: Protocol::V1,
                ssh,
                trace: false,
            },
        )
        .doing(Doing::Connecting)?;

        if let Some(configured) = self.transport_options(&remote, &url)? {
            transport.configure(&*configured).doing(Doing::Connecting)?;
        }

        let mut greeting = progress.step("Greeting the remote");

        let handshake = gix::protocol::handshake(
            &mut transport,
            Service::ReceivePack,
            self.answers_for(url)?,
            Vec::new(),
            &mut greeting,
        )
        .doing(Doing::ShakingHands)?;

        drop(greeting);

        let refs = handshake.refs.unwrap_or_default();
        let theirs = tip_named(&refs, &full).copied();
        let tracking = format!("refs/remotes/{}/{branch}", remote_name(&remote));

        if theirs == Some(ours) {
            self.tracks(&tracking, ours)?;

            return Ok(Pushed::UpToDate);
        }

        if let Some(theirs) = theirs
            && (!self.git.has_object(theirs)
                || !self
                    .git
                    .is_ancestor(theirs, ours)
                    .doing(Doing::ReadingHistory)?)
        {
            return Err(Error::BehindTheRemote { branch });
        }

        if !handshake.capabilities.contains(REPORTS) {
            return Err(Error::Unreported);
        }

        let known: Vec<ObjectId> = tips(&refs)
            .filter(|tip| self.git.has_object(*tip))
            .collect();
        let commits = self
            .git
            .rev_walk([ours])
            .with_hidden(known)
            .all()
            .doing(Doing::CountingWhatToSend)?
            .map(|info| info.map(|info| info.id).doing(Doing::CountingWhatToSend))
            .collect::<Result<Vec<_>>>()?;

        let old = theirs.unwrap_or_else(|| ObjectId::null(Hash::Sha1));
        let command = format!("{old} {ours} {full}\0{REPORTS}\n");

        self.sends_large_files(&commits, &remote, &full.as_bstr().to_str_lossy(), progress)?;

        let mut request = transport
            .request(WriteMode::Binary, MessageKind::Flush, false)
            .map_err(foreign)
            .doing(Doing::Connecting)?;

        request
            .write_all(command.as_bytes())
            .map_err(|source| Error::Sending { source })?;
        request
            .write_message(MessageKind::Flush)
            .map_err(|source| Error::Sending { source })?;

        let (mut sent, mut answer) = request.into_parts();

        let packed = self.packs(&commits, &mut sent, progress);

        progress.unless_stopped()?;
        packed?;
        sent.flush().map_err(|source| Error::Sending { source })?;
        drop(sent);

        answer.reset(Protocol::V1);
        heard(&mut answer, &full, &branch)?;
        drop(answer);

        self.tracks(&tracking, ours)?;

        Ok(Pushed::Sent {
            commits: commits.len(),
        })
    }

    pub(crate) fn answers_for(&self, url: Url) -> Result<Answers> {
        answers_of(&self.git, url)
    }

    fn tracks(&self, tracking: &str, ours: ObjectId) -> Result<()> {
        self.git
            .reference(tracking, ours, PreviousValue::Any, "update by push")
            .doing(Doing::MovingAReference)?;

        Ok(())
    }

    fn packs(&self, commits: &[ObjectId], into: &mut dyn Write, progress: &Progress) -> Result<()> {
        let interrupted = progress.stopping();
        let counting = progress.step("Counting objects");

        let mut db = self
            .git
            .objects
            .clone()
            .into_inner()
            .into_arc()
            .map_err(foreign)
            .doing(Doing::Packing)?;

        db.prevent_pack_unload();

        let (counts, _) = count::objects_unthreaded(
            &db,
            &mut commits.iter().copied().map(Ok),
            &counting,
            &interrupted,
            ObjectExpansion::TreeAdditionsComparedToAncestor,
        )
        .doing(Doing::CountingWhatToSend)?;

        drop(counting);

        let total = counts.len();
        let entries = iter_from_counts(
            counts,
            db,
            Box::new(progress.step("Compressing objects")),
            Packing {
                thread_limit: Some(1),
                ..Default::default()
            },
        )
        .doing(Doing::Packing)?;

        let ordered = InOrderIter::from(entries);
        let mut written = FromEntriesIter::new(
            ordered,
            into,
            u32::try_from(total).unwrap_or(u32::MAX),
            Version::V2,
            Hash::Sha1,
        );

        for wrote in written.by_ref() {
            wrote.doing(Doing::Packing)?;
        }

        Ok(())
    }
}

pub(crate) fn heard(answer: &mut dyn ReadlineBufRead, full: &FullName, branch: &str) -> Result<()> {
    let mut line = String::new();
    let mut is_unpacked = false;
    let mut said_of_it = None;

    loop {
        line.clear();

        let read = answer
            .readline_str(&mut line)
            .map_err(|source| Error::Answer { source })?;

        if read == 0 {
            break;
        }

        let line = line.trim_end();

        if line == UNPACKED {
            is_unpacked = true;
        } else if let Some(name) = line.strip_prefix(TAKEN)
            && name == full.as_bstr()
        {
            said_of_it = Some(Ok(()));
        } else if let Some(rest) = line.strip_prefix(NOT_TAKEN)
            && let Some((name, reason)) = rest.split_once(' ')
            && name == full.as_bstr()
        {
            tracing::warn!(reason, "the remote refused a push");
            said_of_it = Some(Err(Refusal::said(reason)));
        }
    }

    if !is_unpacked {
        return Err(Error::NotUnpacked);
    }

    match said_of_it {
        Some(Ok(())) => Ok(()),

        Some(Err(refusal)) => Err(Error::Refused {
            branch: branch.to_owned(),
            refusal,
        }),

        None => Err(Error::Unanswered {
            branch: branch.to_owned(),
        }),
    }
}
