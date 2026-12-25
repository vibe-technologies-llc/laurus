use std::{
    env, io, mem,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, TryRecvError, channel},
    thread::{Builder, JoinHandle},
};

use laurus_runtime::{Exported, Folders, Layout, Opened, exported_with};

use crate::error::{Error, Result};

const EXPORTER: &str = "laurus-exporter";
const GAME: &str = "laurus";

struct Going {
    into: PathBuf,
    came: Receiver<laurus_runtime::Result<Exported>>,
    lines: Receiver<String>,
    thread: JoinHandle<()>,
}

#[derive(Debug)]
pub struct Finished {
    pub into: PathBuf,
    pub outcome: Result<Exported>,
}

pub struct Exporting {
    program: Option<PathBuf>,
    going: Option<Going>,
}

fn game_beside_the_editor() -> Option<PathBuf> {
    let editor = env::current_exe().ok()?;

    Some(
        editor
            .parent()?
            .join(format!("{GAME}{}", env::consts::EXE_SUFFIX)),
    )
}

fn has_its_own_program(project: &Path) -> bool {
    Opened::at(project).is_ok_and(|opened| {
        opened.project.program.is_some() || opened.project.program_package.is_some()
    })
}

fn stopped(source: io::Error) -> Error {
    Error::ExporterNotStarted { source }
}

impl Default for Exporting {
    fn default() -> Self {
        Self::of(game_beside_the_editor())
    }
}

impl Exporting {
    pub const fn of(program: Option<PathBuf>) -> Self {
        Self {
            program,
            going: None,
        }
    }

    pub fn going_into(&self) -> Option<&Path> {
        self.going.as_ref().map(|going| going.into.as_path())
    }

    pub fn begins(&mut self, project: PathBuf, into: PathBuf, folders: Folders) -> Result<()> {
        if let Some(going) = &self.going {
            return Err(Error::ExportGoes {
                into: going.into.clone(),
            });
        }

        let program = self.program.clone().unwrap_or_default();

        if !program.is_file() && !has_its_own_program(&project) {
            return Err(Error::NoGameToExport { path: program });
        }

        let (says, came) = channel();
        let (says_a_line, lines) = channel();
        let goes_into = into.clone();

        let thread = Builder::new()
            .name(EXPORTER.to_owned())
            .spawn(move || {
                let done = exported_with(
                    &project,
                    &goes_into,
                    &folders,
                    (&program, None),
                    Layout::Kept,
                    &mut |line| {
                        says_a_line.send(line.to_owned()).ok();
                    },
                );

                says.send(done).ok();
            })
            .map_err(stopped)?;

        self.going = Some(Going {
            into,
            came,
            lines,
            thread,
        });

        Ok(())
    }

    pub fn said(&self) -> Vec<String> {
        self.going
            .iter()
            .flat_map(|going| going.lines.try_iter())
            .collect()
    }

    pub fn finishes(&mut self) -> Option<Finished> {
        let going = self.going.as_ref()?;

        let outcome = match going.came.try_recv() {
            Ok(done) => done.map_err(|source| Error::Exporting {
                into: going.into.clone(),
                source: Box::new(source),
            }),

            Err(TryRecvError::Empty) => return None,

            Err(TryRecvError::Disconnected) => Err(Error::ExporterStopped {
                into: going.into.clone(),
            }),
        };

        let Going { into, thread, .. } = mem::take(&mut self.going)?;

        thread.join().ok();

        Some(Finished { into, outcome })
    }
}
