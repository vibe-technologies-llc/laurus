mod fell;
mod playing;
pub mod scratch;
pub mod tape;

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

use laurus_script::{Outcome, Scripts, Trials, Verb, files_used_by};

pub use self::fell::Fell;
use self::{
    playing::{Playing, Staged},
    scratch::Scratch,
};
use crate::{
    course::Makes,
    error::{Error, Result},
    game::STEP,
    gathered::named_within,
    project::Opened,
    roots::Roots,
    scripts::ScriptFiles,
    stage::Folders,
    watch::Watcher,
};

pub const SCRIPT: &str = "rhai";
const DEEPEST: usize = 16;
const SAVES: &str = "saves";
const SETTINGS: &str = "settings";

pub struct Rehearsal {
    opened: Opened,
    folders: Folders,
    makes: Makes,
    frame: Duration,
    begun: AtomicU32,
    scratch: Scratch,
}

#[derive(Debug)]
pub struct Rehearsed {
    pub file: String,
    pub case: Option<String>,
    pub seconds: f64,
    pub printed: Vec<String>,
    pub fell: Option<Fell>,
}

struct Read {
    file: String,
    roots: Roots,
    trials: Trials,
}

fn scripts_in(folder: &Path, deep: usize, all: &mut Vec<PathBuf>) -> Result<()> {
    let reading = |source| Error::ReadingAFolder {
        path: folder.to_owned(),
        source,
    };

    for entry in fs::read_dir(folder).map_err(reading)? {
        let entry = entry.map_err(reading)?;
        let path = entry.path();
        let is = entry.file_type().map_err(reading)?;

        if is.is_dir() && deep > 0 {
            scripts_in(&path, deep - 1, all)?;
        } else if is.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension == SCRIPT)
        {
            all.push(path);
        }
    }

    Ok(())
}

fn is_named(file: &str, name: &str) -> bool {
    let is_its_stem = Path::new(file).file_stem().is_some_and(|stem| stem == name);

    file == name || is_its_stem
}

impl Rehearsed {
    fn unread(file: String, error: Error) -> Self {
        Self {
            file,
            case: None,
            seconds: 0.0,
            printed: Vec::new(),
            fell: Some(Fell::NotRead { error }),
        }
    }
}

impl Rehearsal {
    pub fn of(opened: Opened, folders: &Folders, makes: impl Into<Makes>) -> Result<Self> {
        let scratch = Scratch::made()?;

        Ok(Self {
            opened,
            folders: Folders {
                settings: scratch.path(SETTINGS),
                saves: scratch.path(SAVES),
                ..folders.clone()
            },
            makes: makes.into(),
            frame: STEP,
            begun: AtomicU32::new(0),
            scratch,
        })
    }

    #[must_use]
    pub fn in_frames_of(mut self, frame: Duration) -> Self {
        self.frame = frame;
        self
    }

    fn roots_of(&self, test: &Path) -> Roots {
        Roots::of(test, Some(&self.opened), &self.folders.sources)
    }

    fn used_by(&self, test: &Path) -> BTreeSet<PathBuf> {
        let roots = self.roots_of(test);

        fs::read_to_string(test)
            .map(|text| files_used_by(&text))
            .unwrap_or_default()
            .iter()
            .filter_map(|file| roots.found(file).ok())
            .collect()
    }

    pub fn files(&self) -> Result<Vec<String>> {
        let folder = self.opened.tests();
        let mut found = Vec::new();

        if folder.is_dir() {
            scripts_in(&folder, DEEPEST, &mut found)?;
        }

        let help_others: BTreeSet<PathBuf> =
            found.iter().flat_map(|test| self.used_by(test)).collect();

        found.retain(|path| !help_others.contains(path));
        found.sort();

        Ok(found
            .iter()
            .filter_map(|path| named_within(&self.opened.folder, path))
            .collect())
    }

    fn read(&self, file: &str, verbs: &[Verb]) -> Result<Read> {
        let roots = self.roots_of(&self.opened.folder.join(file));
        let files = ScriptFiles::within(roots.clone(), &Watcher::default());

        files.text(file)?;

        let trials = Trials::read(verbs, file, files.with_all_they_use([file]))
            .map_err(|source| Error::Script { source })?;

        Ok(Read {
            file: file.to_owned(),
            roots,
            trials,
        })
    }

    fn stages(&self, read: &Read) -> Result<Staged> {
        let scene = match read.trials.scene() {
            Some(scene) => read.roots.found(&scene)?,
            None => self.opened.first_scene()?,
        };
        let number = self.begun.fetch_add(1, Ordering::Relaxed);

        Ok(Staged {
            scene,
            beside_the_test: read.roots.clone(),
            folders: Folders {
                saves: self.scratch.path(SAVES).join(number.to_string()),
                ..self.folders.clone()
            },
            makes: self.makes.clone(),
            frame: self.frame,
        })
    }

    fn tries(&self, read: &Read, case: &str) -> Rehearsed {
        let rehearsed = |seconds, printed, fell| Rehearsed {
            file: read.file.clone(),
            case: Some(case.to_owned()),
            seconds,
            printed,
            fell,
        };

        let playing = match self.stages(read).and_then(Playing::begun) {
            Ok(playing) => playing,
            Err(error) => return rehearsed(0.0, Vec::new(), Some(Fell::NotBegun { error })),
        };
        let went_wrong = playing.went_wrong();

        let (tried, playing) = if went_wrong.lock().is_some() {
            return rehearsed(0.0, Vec::new(), went_wrong.lock().take());
        } else {
            read.trials.tries(case, Box::new(playing))
        };

        let fell = went_wrong.lock().take().or(match tried.outcome {
            Outcome::Held => None,
            Outcome::Missed(missed) => Some(Fell::Missed(missed)),

            Outcome::WentWrong { error, seconds } => Some(Fell::OfAScript {
                line: read.trials.line_of(&error),
                error,
                seconds,
            }),
        });

        rehearsed(playing.seconds(), tried.printed, fell)
    }

    pub fn plays(
        &self,
        named: Option<&str>,
        mut tells: impl FnMut(&Rehearsed),
    ) -> Result<Vec<Rehearsed>> {
        let verbs = self
            .makes
            .another()?
            .world
            .resource::<Scripts>()
            .verbs()
            .to_vec();
        let mut all = Vec::new();
        let mut unread_besides = Vec::new();

        for file in self.files()? {
            let is_the_file_meant = named.is_none_or(|name| is_named(&file, name));

            let read = match self.read(&file, &verbs) {
                Ok(read) => read,

                Err(error) if is_the_file_meant => {
                    let unread = Rehearsed::unread(file, error);

                    tells(&unread);
                    all.push(unread);

                    continue;
                }

                Err(error) => {
                    unread_besides.push(Rehearsed::unread(file, error));

                    continue;
                }
            };

            let cases = read
                .trials
                .cases()
                .iter()
                .filter(|case| is_the_file_meant || named == Some(case.name.as_str()));

            for case in cases {
                let rehearsed = self.tries(&read, &case.name);

                tells(&rehearsed);
                all.push(rehearsed);
            }
        }

        if all.is_empty() {
            unread_besides.iter().for_each(&mut tells);
            all = unread_besides;
        }

        if all.is_empty() {
            return Err(match named {
                Some(name) => Error::NoSuchTest {
                    name: name.to_owned(),
                },
                None => Error::NoTests {
                    folder: self.opened.tests(),
                },
            });
        }

        Ok(all)
    }
}
