use std::{
    mem,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, TryRecvError, channel},
    thread::{Builder, JoinHandle},
};

use laurus_asset::write_whole;

use super::{Frame, trace::traced};
use crate::error::{Error, Result};

const RECORDER: &str = "laurus-recorder";
const KIND_OF_FILE: &str = "json";

#[derive(Debug)]
struct Going {
    into: PathBuf,
    frames: usize,
    came: Receiver<laurus_asset::Result<()>>,
    thread: JoinHandle<()>,
}

#[derive(Debug)]
pub struct Finished {
    pub into: PathBuf,
    pub frames: usize,
    pub outcome: Result<()>,
}

#[derive(Debug, Default)]
pub struct Recording {
    going: Option<Going>,
}

pub fn file_for(asked: &Path) -> PathBuf {
    let is_of_the_kind = asked
        .extension()
        .is_some_and(|found| found.eq_ignore_ascii_case(KIND_OF_FILE));

    if is_of_the_kind {
        return asked.to_owned();
    }

    let mut named = asked.as_os_str().to_owned();

    named.push(".");
    named.push(KIND_OF_FILE);

    PathBuf::from(named)
}

pub fn writes(frames: &[Frame], into: &Path) -> Result<()> {
    if frames.is_empty() {
        return Err(Error::NothingRecorded);
    }

    write_whole(into, &[traced(frames).as_bytes()]).map_err(|source| Error::SavingARecording {
        into: into.to_owned(),
        source,
    })
}

impl Recording {
    pub fn begins(&mut self, frames: Vec<Frame>, into: PathBuf) -> Result<()> {
        if let Some(going) = &self.going {
            return Err(Error::RecordingGoes {
                into: going.into.clone(),
            });
        }

        if frames.is_empty() {
            return Err(Error::NothingRecorded);
        }

        let (says, came) = channel();
        let goes_into = into.clone();
        let many = frames.len();

        let thread = Builder::new()
            .name(RECORDER.to_owned())
            .spawn(move || {
                let trace = traced(&frames);

                says.send(write_whole(&goes_into, &[trace.as_bytes()])).ok();
            })
            .map_err(|source| Error::RecorderNotStarted { source })?;

        self.going = Some(Going {
            into,
            frames: many,
            came,
            thread,
        });

        Ok(())
    }

    pub fn finishes(&mut self) -> Option<Finished> {
        let going = self.going.as_ref()?;

        let outcome = match going.came.try_recv() {
            Ok(done) => done.map_err(|source| Error::SavingARecording {
                into: going.into.clone(),
                source,
            }),

            Err(TryRecvError::Empty) => return None,

            Err(TryRecvError::Disconnected) => Err(Error::RecorderStopped {
                into: going.into.clone(),
            }),
        };

        let Going {
            into,
            frames,
            thread,
            ..
        } = mem::take(&mut self.going)?;

        thread.join().ok();

        Some(Finished {
            into,
            frames,
            outcome,
        })
    }
}
