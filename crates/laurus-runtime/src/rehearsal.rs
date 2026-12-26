mod fell;
pub mod handed;
mod playing;
mod reached;
pub mod scratch;
mod side_by_side;
pub mod tape;

use std::{
    collections::BTreeSet,
    fs,
    num::NonZeroUsize,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::Duration,
};

use laurus_script::{Case, Outcome, Scripts, Trials, Verb, Where, files_used_by};

pub use self::{
    fell::Fell,
    reached::{ReachedByTests, ReachedFile, share_reached},
};
use self::{
    playing::{LONGEST_CASE, Playing, Staged},
    reached::{Gathered, Tallies},
    scratch::Scratch,
    side_by_side::{Turn, threads_the_machine_allows},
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
    counts: bool,
    gathered: Gathered,
    threads: NonZeroUsize,
}

#[derive(Debug)]
pub struct Rehearsed {
    pub file: String,
    pub case: Option<String>,
    pub seconds: f64,
    pub printed: Vec<String>,
    pub came: Came,
}

#[derive(Debug)]
pub enum Came {
    Held,
    PassedOver(String),
    Fell(Fell),
}

impl Came {
    pub const fn fell(&self) -> Option<&Fell> {
        match self {
            Self::Held | Self::PassedOver(_) => None,
            Self::Fell(fell) => Some(fell),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Stops(Arc<AtomicBool>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TestsChosen {
    All,
    Named(String),
    File(String),
    Case { file: String, case: String },
}

pub enum TestTurn<'a> {
    Begins { file: &'a str, case: &'a str },
    Played(&'a Rehearsed),
}

#[derive(Debug)]
pub struct Listed {
    pub file: String,
    pub cases: std::result::Result<Vec<Case>, Fell>,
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

impl Stops {
    pub fn asks(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_asked(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

impl TestsChosen {
    fn takes_the_file(&self, file: &str) -> bool {
        match self {
            Self::All => true,
            Self::Named(name) => is_named(file, name),
            Self::File(meant) | Self::Case { file: meant, .. } => meant == file,
        }
    }

    fn takes_the_case(&self, of_the_file: bool, case: &str) -> bool {
        match self {
            Self::All | Self::File(_) => of_the_file,
            Self::Named(name) => of_the_file || name == case,
            Self::Case { case: meant, .. } => of_the_file && meant == case,
        }
    }

    fn named(&self) -> Option<&str> {
        match self {
            Self::All => None,
            Self::Named(name) | Self::File(name) => Some(name),
            Self::Case { case, .. } => Some(case),
        }
    }
}

impl Rehearsed {
    fn unread(file: String, error: Error) -> Self {
        Self {
            file,
            case: None,
            seconds: 0.0,
            printed: Vec::new(),
            came: Came::Fell(Fell::NotRead { error }),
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
            counts: false,
            gathered: Gathered::default(),
            threads: threads_the_machine_allows(),
        })
    }

    #[must_use]
    pub fn in_frames_of(mut self, frame: Duration) -> Self {
        self.frame = frame;
        self
    }

    #[must_use]
    pub const fn on_threads(mut self, threads: NonZeroUsize) -> Self {
        self.threads = threads;
        self
    }

    #[must_use]
    pub const fn counting_what_is_reached(mut self) -> Self {
        self.counts = true;
        self
    }

    pub fn scratch_folder(&self) -> &Path {
        self.scratch.folder()
    }

    pub fn reached(&self) -> Option<ReachedByTests> {
        self.counts.then(|| self.gathered.told_of(&self.opened))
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

    fn stages(&self, read: &Read, stops: &Stops) -> Result<Staged> {
        let scene = match read.trials.scene() {
            Some(scene) => read.roots.found(&scene)?,
            None => self.opened.first_scene()?,
        };
        let number = self.begun.fetch_add(1, Ordering::Relaxed);

        let screen = read
            .trials
            .screen()
            .map_err(|source| Error::Script { source })?;
        let longest = read
            .trials
            .longest(LONGEST_CASE)
            .map_err(|source| Error::Script { source })?
            .unwrap_or(LONGEST_CASE);

        Ok(Staged {
            screen,
            longest,
            chance: None,
            scene,
            beside_the_test: read.roots.clone(),
            folders: Folders {
                settings: self.scratch.path(SETTINGS).join(number.to_string()),
                saves: self.scratch.path(SAVES).join(number.to_string()),
                ..self.folders.clone()
            },
            makes: self.makes.clone(),
            frame: self.frame,
            stops: stops.clone(),
            tallies: self.counts.then(Tallies::default),
        })
    }

    fn tries(&self, read: &Read, case: &str, stops: &Stops) -> Rehearsed {
        let rehearsed = |seconds, printed, came| Rehearsed {
            file: read.file.clone(),
            case: Some(case.to_owned()),
            seconds,
            printed,
            came,
        };

        let staged = self.stages(read, stops);
        let tallies = staged
            .as_ref()
            .ok()
            .and_then(|staged| staged.tallies.clone());
        let gathers = || {
            if let Some(tallies) = &tallies {
                self.gathered.takes(tallies, &self.folders.sources);
            }
        };

        let playing = match staged.and_then(Playing::begun) {
            Ok(playing) => playing,

            Err(error) => {
                gathers();

                return rehearsed(0.0, Vec::new(), Came::Fell(Fell::NotBegun { error }));
            }
        };
        let went_wrong = playing.went_wrong();

        if let Some(fell) = went_wrong.lock().take() {
            gathers();

            return rehearsed(0.0, Vec::new(), Came::Fell(fell));
        }

        let (tried, playing) = read.trials.tries(case, Box::new(playing));

        let came = match (went_wrong.lock().take(), tried.outcome) {
            (Some(fell), _) => Came::Fell(fell),
            (None, Outcome::Held) => Came::Held,
            (None, Outcome::PassedOver(why)) => Came::PassedOver(why),
            (None, Outcome::Missed(missed)) => Came::Fell(Fell::Missed(missed)),

            (None, Outcome::WentWrong { error, seconds }) => Came::Fell(Fell::OfAScript {
                line: read.trials.line_of(&error),
                error,
                seconds,
            }),
        };
        let came = match came {
            Came::Fell(fell) if tried.is_before_the_case => Came::Fell(Fell::BeforeTheCase {
                fell: Box::new(fell),
            }),

            other => other,
        };

        gathers();

        rehearsed(playing.seconds(), tried.printed, came)
    }

    fn verbs(&self) -> Result<Vec<Verb>> {
        Ok(self
            .makes
            .another()?
            .world
            .resource::<Scripts>()
            .verbs()
            .to_vec())
    }

    pub fn listed(&self) -> Result<Vec<Listed>> {
        let verbs = self.verbs()?;

        Ok(self
            .files()?
            .into_iter()
            .map(|file| {
                let cases = self
                    .read(&file, &verbs)
                    .map(|read| read.trials.cases().to_vec())
                    .map_err(|error| Fell::NotRead { error });

                Listed { file, cases }
            })
            .collect())
    }

    pub fn written_in(&self, rehearsed: &Rehearsed) -> Option<(PathBuf, Where)> {
        let (file, at) = rehearsed.came.fell()?.stands_at()?;
        let test = self.opened.folder.join(&rehearsed.file);

        Some((self.roots_of(&test).found(file).ok()?, at))
    }

    pub fn plays(
        &self,
        named: Option<&str>,
        mut tells: impl FnMut(&Rehearsed),
    ) -> Result<Vec<Rehearsed>> {
        let chosen = named.map_or(TestsChosen::All, |name| TestsChosen::Named(name.to_owned()));

        self.plays_chosen(&chosen, &Stops::default(), |turn| {
            if let TestTurn::Played(rehearsed) = turn {
                tells(rehearsed);
            }
        })
    }

    pub fn plays_chosen(
        &self,
        chosen: &TestsChosen,
        stops: &Stops,
        mut tells: impl FnMut(TestTurn<'_>),
    ) -> Result<Vec<Rehearsed>> {
        let verbs = self.verbs()?;
        let mut turns = Vec::new();
        let mut unread_besides = Vec::new();

        for file in self.files()? {
            if stops.is_asked() {
                return Ok(Vec::new());
            }

            let is_the_file_meant = chosen.takes_the_file(&file);

            let read = match self.read(&file, &verbs) {
                Ok(read) => read,

                Err(error) if is_the_file_meant => {
                    turns.push(Turn::Unread(Rehearsed::unread(file, error)));

                    continue;
                }

                Err(error) => {
                    unread_besides.push(Rehearsed::unread(file, error));

                    continue;
                }
            };

            turns.extend(
                read.trials
                    .cases()
                    .iter()
                    .filter(|case| chosen.takes_the_case(is_the_file_meant, &case.name))
                    .map(|case| Turn::Case {
                        file: file.clone(),
                        case: case.name.clone(),
                    }),
            );
        }

        let mut all = self.takes_turns(turns, &verbs, stops, &mut tells)?;

        if stops.is_asked() {
            return Ok(all);
        }

        if all.is_empty() {
            unread_besides
                .iter()
                .for_each(|unread| tells(TestTurn::Played(unread)));
            all = unread_besides;
        }

        if all.is_empty() {
            return Err(match chosen.named() {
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
