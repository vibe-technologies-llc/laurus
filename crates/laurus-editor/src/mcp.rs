mod changing;
mod effects;
#[cfg(test)]
mod fuzzed;
mod given;
mod ground;
mod hands;
mod held;
mod lowering;
mod modding;
mod nodes;
mod refusal;
mod running;
mod seeing;
mod speaking;
mod stories;
mod telling;
mod tools;
mod values;
mod wire;

use std::{
    collections::HashMap,
    fs::File,
    io::{self, BufRead, BufReader, Write},
    os::fd::AsFd as _,
    path::Path,
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel},
    },
    thread::Builder,
    time::Duration,
};

use laurus_runtime::Folders;
use parking_lot::Mutex;
use rustix::stdio::dup2_stdout;
use serde_json::Value;

pub use self::{
    ground::Ground,
    held::Halt,
    refusal::Refusal,
    running::{Ran, Run},
};
use self::{
    held::Held,
    speaking::Speaking,
    wire::{
        Broken, Code, Failure, Line, MOST_BYTES_OF_A_MESSAGE, Message, Misread, Request, RequestId,
        next_line, read,
    },
};
use crate::{
    error::{Error, Result},
    log::Messages,
};

const MOST_WAITING: usize = 16;
const IDLE: Duration = Duration::from_secs(120);
const READER: &str = "laurus-mcp";

type Halts = Arc<Mutex<HashMap<RequestId, Halt>>>;

enum Heard {
    Asked(Request, Halt),
    Broken(Broken),
    AskedTwice(RequestId),
}

fn heard_in(line: &[u8], halts: &Halts) -> Option<Heard> {
    match read(line) {
        Ok(Message::AsksForNothing) => None,
        Err(broken) => Some(Heard::Broken(broken)),

        Ok(Message::Cancels(id)) => {
            if let Some(halt) = halts.lock().get(&id) {
                halt.asks();
            }

            None
        }

        Ok(Message::Asks(request)) => {
            let mut halts = halts.lock();

            if halts.contains_key(&request.id) {
                return Some(Heard::AskedTwice(request.id));
            }

            let halt = Halt::default();

            halts.insert(request.id.clone(), halt.clone());

            Some(Heard::Asked(request, halt))
        }
    }
}

fn listens(mut from: impl BufRead, to: &SyncSender<Heard>, halts: &Halts) {
    loop {
        let heard = match next_line(&mut from, MOST_BYTES_OF_A_MESSAGE) {
            Ok(None) => return,

            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "what is asked can no longer be read"
                );

                return;
            }

            Ok(Some(Line::TooLong)) => Some(Heard::Broken(Broken {
                id: None,
                misread: Misread::TooLong {
                    most: MOST_BYTES_OF_A_MESSAGE,
                },
            })),

            Ok(Some(Line::Whole(line))) if line.trim_ascii().is_empty() => None,
            Ok(Some(Line::Whole(line))) => heard_in(&line, halts),
        };

        if let Some(heard) = heard
            && to.send(heard).is_err()
        {
            return;
        }
    }
}

fn says(to: &mut impl Write, message: &Value) -> Result<()> {
    writeln!(to, "{message}")
        .and_then(|()| to.flush())
        .map_err(|source| Error::Answering { source })
}

fn answers(
    speaking: &mut Speaking,
    asked: &Receiver<Heard>,
    halts: &Halts,
    mut to: impl Write,
) -> Result<()> {
    loop {
        let heard = match asked.recv_timeout(IDLE) {
            Ok(heard) => heard,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),

            Err(RecvTimeoutError::Timeout) => {
                speaking.held.seeing.lets_go();

                continue;
            }
        };

        match heard {
            Heard::Broken(Broken { id, misread }) => {
                says(&mut to, &wire::failure(id.as_ref(), &misread.into()))?;
            }

            Heard::AskedTwice(id) => says(
                &mut to,
                &wire::failure(
                    Some(&id),
                    &Failure {
                        code: Code::NoRequest,
                        says: "a request with this id is still being answered".to_owned(),
                        data: None,
                    },
                ),
            )?,

            Heard::Asked(request, halt) => {
                let answers = speaking.answers(&request, &halt);

                halts.lock().remove(&request.id);

                for answer in answers {
                    says(&mut to, &answer)?;
                }
            }
        }
    }
}

fn output_kept_for_answers() -> Result<File> {
    let keeping = |source| Error::KeepingTheOutput { source };
    let ours = io::stdout().as_fd().try_clone_to_owned().map_err(keeping)?;

    dup2_stdout(io::stderr()).map_err(|errno| keeping(errno.into()))?;

    Ok(File::from(ours))
}

pub fn served(messages: Messages, project: &Path, over: Option<&Path>) -> Result<()> {
    let to = output_kept_for_answers()?;
    let folders = Folders::of_this_person().map_err(|source| Error::Runtime {
        source: Box::new(source),
    })?;
    let mut speaking = Speaking::over(Held::over(project, over, folders, messages)?);

    let halts = Halts::default();
    let (tell, asked) = sync_channel(MOST_WAITING);
    let told_of = Arc::clone(&halts);

    Builder::new()
        .name(READER.to_owned())
        .spawn(move || listens(BufReader::new(io::stdin()), &tell, &told_of))
        .map_err(|source| Error::ReaderNotStarted { source })?;

    let went = answers(&mut speaking, &asked, &halts, to);

    for scene in speaking.held.unsaved() {
        tracing::warn!(scene, "nobody saved what was changed, so it is gone");
    }

    went
}
