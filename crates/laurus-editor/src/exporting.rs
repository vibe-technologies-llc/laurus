use std::{
    env, fs, io, mem,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{Receiver, TryRecvError, channel},
    thread::{Builder, JoinHandle},
};

use laurus_runtime::{
    Exported, Folders, GameToMod, MadeAPack, Opened, Shipping, exported_with, pack_made,
};

use crate::error::{Error, Result};

const EXPORTER: &str = "laurus-exporter";
const GAME: &str = "laurus";
const TRIED: &str = "tried";
const TRIES: &str = "--mod";
const PACK: &str = "mod.laurus";

#[derive(Debug)]
pub enum Made {
    AGame(Box<Exported>),
    AMod(Box<MadeAPack>),
    ToBeTried { program: PathBuf },
}

struct Tried {
    program: PathBuf,
    pack: PathBuf,
    runs: Child,
}

struct Going {
    into: PathBuf,
    one_file: bool,
    came: Receiver<Result<Made>>,
    lines: Receiver<String>,
    thread: JoinHandle<()>,
}

#[derive(Debug)]
pub struct Finished {
    pub into: PathBuf,
    pub one_file: bool,
    pub outcome: Result<Made>,
}

pub struct Exporting {
    program: Option<PathBuf>,
    going: Option<Going>,
    tried: Option<Tried>,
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

fn packed(folder: &Path, into: &Path, folders: &Folders) -> Result<MadeAPack> {
    pack_made(folder, None, Some(into), folders).map_err(|source| Error::PackingAMod {
        into: into.to_owned(),
        source: Box::new(source),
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
            tried: None,
        }
    }

    pub const fn is_tried(&self) -> bool {
        self.tried.is_some()
    }

    fn goes(
        &mut self,
        into: PathBuf,
        makes: impl FnOnce(&Path, &mut dyn FnMut(&str)) -> Result<Made> + Send + 'static,
    ) -> Result<()> {
        if let Some(going) = &self.going {
            return Err(Error::ExportGoes {
                into: going.into.clone(),
            });
        }

        let (says, came) = channel();
        let (says_a_line, lines) = channel();
        let goes_into = into.clone();

        let thread = Builder::new()
            .name(EXPORTER.to_owned())
            .spawn(move || {
                let made = makes(&goes_into, &mut |line| {
                    says_a_line.send(line.to_owned()).ok();
                });

                says.send(made).ok();
            })
            .map_err(stopped)?;

        self.going = Some(Going {
            into,
            one_file: false,
            came,
            lines,
            thread,
        });

        Ok(())
    }

    pub fn packs(&mut self, folder: PathBuf, into: PathBuf, folders: Folders) -> Result<()> {
        self.goes(into, move |into, _| {
            packed(&folder, into, &folders).map(|made| Made::AMod(Box::new(made)))
        })
    }

    pub fn tries(&mut self, folder: PathBuf, game: &GameToMod, folders: Folders) -> Result<()> {
        let program = game.program();

        if !program.is_file() {
            return Err(Error::NoProgramOfTheGame { path: program });
        }

        let into = folders.settings.join(TRIED).join(PACK);

        self.goes(into, move |into, _| {
            packed(&folder, into, &folders).map(|_| Made::ToBeTried { program })
        })
    }

    pub fn starts(&mut self, program: PathBuf, pack: PathBuf) -> Result<()> {
        let runs = Command::new(&program)
            .arg(TRIES)
            .arg(&pack)
            .current_dir(program.parent().unwrap_or(Path::new("/")))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .map_err(|source| {
                fs::remove_file(&pack).ok();

                Error::GameNotStarted {
                    path: program.clone(),
                    source,
                }
            })?;

        self.tried = Some(Tried {
            program,
            pack,
            runs,
        });

        Ok(())
    }

    pub fn has_ended_badly(&mut self) -> Option<PathBuf> {
        let ended = self.tried.as_mut()?.runs.try_wait().transpose()?;
        let Tried { program, pack, .. } = self.tried.take()?;

        fs::remove_file(pack).ok();

        (!ended.is_ok_and(|status| status.success())).then_some(program)
    }

    pub fn going_into(&self) -> Option<&Path> {
        self.going.as_ref().map(|going| going.into.as_path())
    }

    pub fn begins(
        &mut self,
        project: PathBuf,
        into: PathBuf,
        folders: Folders,
        shipping: Shipping,
    ) -> Result<()> {
        let program = self.program.clone().unwrap_or_default();

        if self.going.is_none() && !program.is_file() && !has_its_own_program(&project) {
            return Err(Error::NoGameToExport { path: program });
        }

        self.goes(into, move |into, says| {
            exported_with(&project, into, &folders, (&program, None), shipping, says)
                .map(|exported| Made::AGame(Box::new(exported)))
                .map_err(|source| Error::Exporting {
                    into: into.to_owned(),
                    source: Box::new(source),
                })
        })?;

        if let Some(going) = &mut self.going {
            going.one_file = shipping.one_file;
        }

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
            Ok(done) => done,

            Err(TryRecvError::Empty) => return None,

            Err(TryRecvError::Disconnected) => Err(Error::ExporterStopped {
                into: going.into.clone(),
            }),
        };

        let Going {
            into,
            one_file,
            thread,
            ..
        } = mem::take(&mut self.going)?;

        thread.join().ok();

        Some(Finished {
            into,
            one_file,
            outcome,
        })
    }
}
