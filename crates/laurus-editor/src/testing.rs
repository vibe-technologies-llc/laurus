use std::{
    collections::{BTreeMap, BTreeSet},
    fs, mem,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, Sender, TryRecvError, channel},
    thread::Builder,
};

use laurus_runtime::{
    Came, Folders, Game, Opened, ReachedByTests, Rehearsal, Rehearsed, Stops, TestTurn, TestsChosen,
};

use crate::{
    checking::AsItStands,
    error::{Error, Result},
};

const TESTER: &str = "laurus-tester";

pub type Key = (String, Option<String>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    pub path: PathBuf,
    pub line: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Held,
    PassedOver,
    Fallen,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub how: How,
    pub seconds: f64,
    pub said: Vec<String>,
    pub spot: Option<Spot>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    pub name: String,
    pub spot: Spot,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TestFile {
    pub file: String,
    pub path: PathBuf,
    pub cases: Vec<Case>,
    pub unread: Option<Outcome>,
}

#[derive(Clone, Debug)]
pub struct Now {
    pub as_it_stands: AsItStands,
    pub folders: Folders,
}

enum Told {
    Listed(Vec<TestFile>),
    Begins(Key),
    Played(Key, Outcome),
    Reached(ReachedByTests),
    Done(laurus_runtime::Result<()>),
}

struct Going {
    of: AsItStands,
    stops: Stops,
    came: Receiver<Told>,
}

struct Known {
    of: AsItStands,
    is: Result<Vec<TestFile>>,
}

#[derive(Default)]
pub struct Testing {
    is_wanted: bool,
    now: Option<Now>,
    listing: Option<Going>,
    known: Option<Known>,
    run: Option<Going>,
    running: BTreeSet<Key>,
    outcomes: BTreeMap<Key, Outcome>,
    failed: Option<Error>,
    pub counts: bool,
    reached: Option<ReachedByTests>,
    revision: u64,
}

impl Drop for Going {
    fn drop(&mut self) {
        self.stops.asks();
    }
}

fn said_of(rehearsed: &Rehearsed) -> Vec<String> {
    let printed = rehearsed.printed.iter().map(|line| format!("said {line}"));
    let came = match &rehearsed.came {
        Came::Held => String::new(),
        Came::PassedOver(why) => format!("passed over: {why}"),
        Came::Fell(fell) => fell.to_string(),
    };
    let came: Vec<String> = came.lines().map(str::to_owned).collect();

    printed
        .chain(came)
        .filter(|line| !line.trim().is_empty())
        .collect()
}

fn outcome_of(rehearsal: &Rehearsal, rehearsed: &Rehearsed) -> Outcome {
    Outcome {
        how: match rehearsed.came {
            Came::Held => How::Held,
            Came::PassedOver(_) => How::PassedOver,
            Came::Fell(_) => How::Fallen,
        },
        seconds: rehearsed.seconds,
        said: said_of(rehearsed),
        spot: rehearsal.written_in(rehearsed).map(|(path, at)| Spot {
            path,
            line: at.line,
        }),
    }
}

fn lists(rehearsal: &Rehearsal, opened: &Opened) -> laurus_runtime::Result<Vec<TestFile>> {
    Ok(rehearsal
        .listed()?
        .into_iter()
        .map(|listed| {
            let path = opened.folder.join(&listed.file);
            let file = listed.file;

            match listed.cases {
                Ok(cases) => TestFile {
                    cases: cases
                        .into_iter()
                        .map(|case| Case {
                            name: case.name,
                            spot: Spot {
                                path: path.clone(),
                                line: case.line,
                            },
                        })
                        .collect(),
                    unread: None,
                    file,
                    path,
                },

                Err(fell) => {
                    let rehearsed = Rehearsed {
                        file: file.clone(),
                        case: None,
                        seconds: 0.0,
                        printed: Vec::new(),
                        came: Came::Fell(fell),
                    };

                    TestFile {
                        cases: Vec::new(),
                        unread: Some(outcome_of(rehearsal, &rehearsed)),
                        file,
                        path,
                    }
                }
            }
        })
        .collect())
}

fn rehearsed_at(now: &Now) -> laurus_runtime::Result<(Rehearsal, Opened)> {
    let opened = Opened::at(&now.as_it_stands.place)?;
    let rehearsal = Rehearsal::of(opened.clone(), &now.folders, || Ok(Game::default()))?;

    Ok((rehearsal, opened))
}

fn begun(
    now: &Now,
    works: impl FnOnce(Now, &Stops, &Sender<Told>) -> laurus_runtime::Result<()> + Send + 'static,
) -> Result<Going> {
    let (says, came) = channel();
    let stops = Stops::default();
    let (of, now, asked) = (now.as_it_stands.clone(), now.clone(), stops.clone());

    Builder::new()
        .name(TESTER.to_owned())
        .spawn(move || {
            let went = works(now, &asked, &says);

            says.send(Told::Done(went)).ok();
        })
        .map_err(|source| Error::TesterNotStarted { source })?;

    Ok(Going { of, stops, came })
}

fn failure(of: &AsItStands, source: laurus_runtime::Error) -> Error {
    Error::Testing {
        place: of.place.clone(),
        source: Box::new(source),
    }
}

impl Testing {
    pub const fn is_looked_at(&mut self) {
        self.is_wanted = true;
    }

    pub fn follows(&mut self, now: Option<Now>) {
        let is_wanted = mem::take(&mut self.is_wanted);
        let is_elsewhere = |of: &AsItStands| {
            now.as_ref().is_none_or(|now| {
                (&now.as_it_stands.place, &now.as_it_stands.folders) != (&of.place, &of.folders)
            })
        };

        if self
            .known
            .as_ref()
            .is_some_and(|known| is_elsewhere(&known.of))
        {
            self.known = None;
            self.outcomes.clear();
            self.failed = None;
            self.reached = None;
            self.revision += 1;
        }

        if self
            .listing
            .as_ref()
            .is_some_and(|listing| is_elsewhere(&listing.of))
        {
            self.listing = None;
        }

        if self.run.as_ref().is_some_and(|run| is_elsewhere(&run.of)) {
            self.stops();
            self.outcomes.clear();
        }

        self.now = now;
        self.hears_the_listing();
        self.hears_the_run();

        if is_wanted && !self.is_as_it_stands() && self.listing.is_none() {
            self.begins_listing();
        }
    }

    fn begins_listing(&mut self) {
        let Some(now) = self.now.clone() else {
            return;
        };

        let begins = begun(&now, |now, _, says| {
            let (rehearsal, opened) = rehearsed_at(&now)?;

            let listed = lists(&rehearsal, &opened)?;

            says.send(Told::Listed(listed)).ok();

            Ok(())
        });

        match begins {
            Ok(going) => self.listing = Some(going),
            Err(error) => self.knows(now.as_it_stands, Err(error)),
        }
    }

    pub fn runs(&mut self, chosen: TestsChosen) {
        self.stops();
        self.failed = None;

        let Some(now) = self.now.clone() else {
            return;
        };

        self.outcomes.retain(|(file, case), _| match &chosen {
            TestsChosen::All => false,
            TestsChosen::Named(_) => true,
            TestsChosen::File(meant) => meant != file,
            TestsChosen::Case {
                file: meant,
                case: one,
            } => meant != file || case.as_ref() != Some(one),
        });
        self.reached = None;
        self.revision += 1;

        let counts = self.counts;
        let begins = begun(&now, move |now, stops, says| {
            let (mut rehearsal, _) = rehearsed_at(&now)?;

            if counts {
                rehearsal = rehearsal.counting_what_is_reached();
            }

            rehearsal.plays_chosen(&chosen, stops, |turn| {
                let told = match turn {
                    TestTurn::Begins { file, case } => {
                        Told::Begins((file.to_owned(), Some(case.to_owned())))
                    }

                    TestTurn::Played(rehearsed) => Told::Played(
                        (rehearsed.file.clone(), rehearsed.case.clone()),
                        outcome_of(&rehearsal, rehearsed),
                    ),
                };

                says.send(told).ok();
            })?;

            if let Some(reached) = rehearsal.reached() {
                says.send(Told::Reached(reached)).ok();
            }

            Ok(())
        });

        match begins {
            Ok(going) => self.run = Some(going),
            Err(error) => self.failed = Some(error),
        }
    }

    pub fn stops(&mut self) {
        self.run = None;
        self.running.clear();
        self.revision += 1;
    }

    fn hears_the_listing(&mut self) {
        let Some(listing) = &self.listing else {
            return;
        };

        let mut listed = None;

        let is = loop {
            match listing.came.try_recv() {
                Ok(Told::Listed(files)) => listed = Some(files),

                Ok(Told::Done(went)) => {
                    break went
                        .map(|()| listed.unwrap_or_default())
                        .map_err(|source| failure(&listing.of, source));
                }

                Ok(Told::Begins(_) | Told::Played(..) | Told::Reached(_)) => {}
                Err(TryRecvError::Empty) => return,

                Err(TryRecvError::Disconnected) => {
                    break Err(Error::TesterStopped {
                        place: listing.of.place.clone(),
                    });
                }
            }
        };

        let of = listing.of.clone();

        self.listing = None;
        self.knows(of, is);
    }

    fn knows(&mut self, of: AsItStands, is: Result<Vec<TestFile>>) {
        self.known = Some(Known { of, is });
        self.revision += 1;
    }

    fn hears_the_run(&mut self) {
        let Some(run) = &self.run else {
            return;
        };

        let ended = loop {
            match run.came.try_recv() {
                Ok(Told::Begins(key)) => {
                    self.running.insert(key);
                    self.revision += 1;
                }

                Ok(Told::Played(key, outcome)) => {
                    self.running.remove(&key);
                    self.outcomes.insert(key, outcome);
                    self.revision += 1;
                }

                Ok(Told::Listed(_)) => {}

                Ok(Told::Reached(reached)) => {
                    self.reached = Some(reached);
                    self.revision += 1;
                }

                Ok(Told::Done(went)) => {
                    break went.map_err(|source| failure(&run.of, source)).err();
                }

                Err(TryRecvError::Empty) => return,

                Err(TryRecvError::Disconnected) => {
                    break Some(Error::TesterStopped {
                        place: run.of.place.clone(),
                    });
                }
            }
        };

        self.failed = ended;
        self.stops();
    }

    pub fn is_as_it_stands(&self) -> bool {
        self.known.as_ref().map(|known| &known.of) == self.now.as_ref().map(|now| &now.as_it_stands)
    }

    pub fn is_awaited(&self) -> bool {
        self.run.is_some() || self.listing.is_some() || self.is_wanted && !self.is_as_it_stands()
    }

    pub const fn is_running(&self) -> bool {
        self.run.is_some()
    }

    pub fn known(&self) -> Option<&Result<Vec<TestFile>>> {
        self.known.as_ref().map(|known| &known.is)
    }

    pub fn is_playing(&self, key: &Key) -> bool {
        self.running.contains(key)
    }

    pub fn outcome_of(&self, key: &Key) -> Option<&Outcome> {
        self.outcomes.get(key)
    }

    pub const fn reached(&self) -> Option<&ReachedByTests> {
        self.reached.as_ref()
    }

    pub fn unreached(&self, path: &Path, text: &str) -> BTreeSet<usize> {
        let Some(reached) = &self.reached else {
            return BTreeSet::new();
        };
        let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());

        reached
            .files
            .iter()
            .find(|file| file.path == path && *file.text == *text)
            .map_or_else(BTreeSet::new, |file| file.not_reached().collect())
    }

    pub const fn failed(&self) -> Option<&Error> {
        self.failed.as_ref()
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }
}
