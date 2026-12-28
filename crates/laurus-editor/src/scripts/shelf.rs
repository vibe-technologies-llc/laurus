use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread::Builder,
    time::{Duration, Instant, SystemTime},
};

use laurus_asset::files;
use laurus_runtime::Roots;
use laurus_script::outline::Outline;

use crate::scripts::{slang::outline::Surface, tab::text_of, tongue::Tongue, whole};

const LOOKS_EVERY: Duration = Duration::from_millis(500);
const FOLLOWS: &str = "laurus-scripts";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sought {
    Named(String),
    At(PathBuf),
}

#[derive(Debug)]
pub struct Held {
    pub path: PathBuf,
    pub text: String,
    pub outline: Arc<Outline>,
    pub surface: Option<Arc<Surface>>,
}

pub struct Found {
    pub sought: Sought,
    pub held: Option<Arc<Held>>,
    pub looked_at: Instant,
}

#[derive(Clone, Default)]
struct Wanted {
    turn: u64,
    roots: Option<Roots>,
    all: BTreeSet<Sought>,
}

struct Told {
    turn: u64,
    found: Vec<Found>,
}

#[derive(Clone, PartialEq, Eq)]
struct Stamp {
    path: PathBuf,
    bytes: u64,
    written: Option<SystemTime>,
}

struct Thread {
    asks: Sender<Wanted>,
    told: Receiver<Told>,
}

#[derive(Default)]
pub struct Shelf {
    thread: Option<Thread>,
    has_failed: bool,
    wanted: Wanted,
    named: BTreeMap<String, Option<Arc<Held>>>,
    revision: u64,
}

impl Stamp {
    fn of(sought: &Sought, roots: Option<&Roots>) -> Option<Self> {
        let path = match sought {
            Sought::Named(file) => whole(&roots?.found(file).ok()?),
            Sought::At(path) => path.clone(),
        };

        Some(Self {
            bytes: files::bytes_of(&path).ok()?,
            written: files::when_written(&path),
            path,
        })
    }

    fn held(&self) -> Option<Held> {
        let text = text_of(&self.path)
            .inspect_err(|error| {
                tracing::warn!(
                    error = error as &dyn std::error::Error,
                    "a script could not be looked at"
                );
            })
            .ok()?;

        Some(Held {
            path: self.path.clone(),
            outline: Arc::new(Tongue::of(&self.path).outlined(&text)),
            surface: Tongue::of(&self.path).read_as_a_surface(&text),
            text,
        })
    }
}

fn follows(asked: &Receiver<Wanted>, tells: &Sender<Told>) {
    let mut wanted = Wanted::default();
    let mut known: BTreeMap<Sought, Option<Stamp>> = BTreeMap::new();

    loop {
        match asked.recv_timeout(LOOKS_EVERY) {
            Ok(latest) => {
                let latest = asked.try_iter().last().unwrap_or(latest);

                known.retain(|sought, _| latest.turn == wanted.turn && latest.all.contains(sought));
                wanted = latest;
            }

            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }

        let mut found = Vec::new();

        for sought in &wanted.all {
            let looked_at = Instant::now();
            let stamp = Stamp::of(sought, wanted.roots.as_ref());

            if known.get(sought) == Some(&stamp) {
                continue;
            }

            found.push(Found {
                sought: sought.clone(),
                held: stamp.as_ref().and_then(Stamp::held).map(Arc::new),
                looked_at,
            });
            known.insert(sought.clone(), stamp);
        }

        let turn = wanted.turn;

        if !found.is_empty() && tells.send(Told { turn, found }).is_err() {
            return;
        }
    }
}

impl Shelf {
    fn started(&mut self) -> Option<&Thread> {
        if self.thread.is_none() && !self.has_failed {
            let (asks, asked) = channel();
            let (tells, told) = channel();

            let started = Builder::new()
                .name(FOLLOWS.to_owned())
                .spawn(move || follows(&asked, &tells));

            match started {
                Ok(_) => self.thread = Some(Thread { asks, told }),

                Err(error) => {
                    self.has_failed = true;
                    tracing::warn!(
                        error = &error as &dyn std::error::Error,
                        "the files of scripts could not be followed"
                    );
                }
            }
        }

        self.thread.as_ref()
    }

    pub fn wants(&mut self, roots: Option<Roots>, all: BTreeSet<Sought>) {
        let is_elsewhere = roots != self.wanted.roots;

        if !is_elsewhere && all == self.wanted.all {
            return;
        }

        if is_elsewhere {
            self.wanted.turn += 1;
            self.wanted.roots = roots;
            self.named.clear();
            self.revision += 1;
        }

        self.wanted.all = all;

        let wanted = self.wanted.clone();

        if let Some(thread) = self.started() {
            thread.asks.send(wanted).ok();
        }
    }

    pub fn answers(&mut self) -> Vec<Found> {
        let told: Vec<Told> = self
            .thread
            .as_ref()
            .map(|thread| thread.told.try_iter().collect())
            .unwrap_or_default();
        let mut of_tabs = Vec::new();

        for found in told
            .into_iter()
            .filter(|told| told.turn == self.wanted.turn)
            .flat_map(|told| told.found)
        {
            match &found.sought {
                Sought::Named(file) => {
                    self.named.insert(file.clone(), found.held);
                    self.revision += 1;
                }

                Sought::At(_) => of_tabs.push(found),
            }
        }

        of_tabs
    }

    pub fn named(&self, file: &str) -> Option<Option<&Held>> {
        self.named.get(file).map(Option::as_deref)
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }
}
