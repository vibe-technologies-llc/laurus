use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::mpsc::{Receiver, Sender, channel},
    thread::Builder,
};

use laurus_asset::Library;
use laurus_runtime::{At, CodeDrafts, Message, Roots, Severity, SharedValues, Texts, Workshop};
use laurus_script::{faults_of, where_in};

use crate::scripts::{slang, tab::Flaw};

const CHECKS: &str = "laurus-script-faults";
const MOST_LOOKED_THROUGH: usize = 64;

#[derive(Clone)]
pub struct Desk {
    pub roots: Roots,
    pub library: PathBuf,
    pub shaders: Vec<String>,
    pub shared: SharedValues,
}

pub struct AtADesk {
    pub desk: Desk,
    pub file: String,
    pub drafts: CodeDrafts,
}

pub enum As {
    AScript,
    ASurface(Box<AtADesk>),
}

pub struct Asked {
    pub serial: u64,
    pub revision: u64,
    pub text: String,
    pub read_as: As,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vouched {
    ByReadingIt,
    ByNothingThatImportsIt,
}

pub struct Checked {
    pub serial: u64,
    pub revision: u64,
    pub faults: Vec<Flaw>,
    pub vouched: Vouched,
}

struct Thread {
    asks: Sender<Asked>,
    told: Receiver<Checked>,
}

#[derive(Default)]
pub struct Checking {
    thread: Option<Thread>,
    has_failed: bool,
}

fn faults_of_a_script(text: &str) -> Vec<Flaw> {
    faults_of(text)
        .into_iter()
        .map(|fault| Flaw {
            span: fault.span,
            at: fault.at,
            says: fault.wrong.to_string(),
            is_of_the_game: false,
        })
        .collect()
}

fn flaw_of(message: &Message, file: &str, text: &str) -> Flaw {
    let here = message
        .at
        .as_ref()
        .filter(|at| at.file.as_os_str() == file)
        .map(|At { line, column, .. }| slang::span_at(text, *line as usize, *column as usize));
    let says = match here {
        Some(_) => message.says.clone(),
        None => message.to_string(),
    };
    let span = here.unwrap_or(0..0);

    Flaw {
        at: where_in(text, span.start),
        span,
        says: match message.severity {
            Severity::Error => says,
            Severity::Warning => format!("warning: {says}"),
        },
        is_of_the_game: false,
    }
}

impl AtADesk {
    fn flaws_in(&self, text: &str) -> (Vec<Flaw>, Vouched) {
        let library = Library::in_folder(&self.desk.library);
        let texts = Texts {
            roots: &self.desk.roots,
            drafts: &self.drafts,
            shared: &self.desk.shared,
        };
        let workshop = Workshop::of_this_process();

        if slang::works_out_a_surface(text) {
            let looked = workshop.tries(&self.file, texts, &library);
            let flaws = looked
                .messages
                .iter()
                .map(|message| flaw_of(message, &self.file, text))
                .collect();

            return (flaws, Vouched::ByReadingIt);
        }

        let imports_it = |other: &&String| {
            let (at, sources) = texts.gathered(other);

            at.contains(&self.file)
                && sources.is_ok_and(|sources| {
                    sources
                        .files
                        .get(&sources.main)
                        .is_some_and(|text| slang::works_out_a_surface(text))
                })
        };

        let through = self
            .desk
            .shaders
            .iter()
            .filter(|other| **other != self.file)
            .take(MOST_LOOKED_THROUGH)
            .find(imports_it);

        let Some(through) = through else {
            return (Vec::new(), Vouched::ByNothingThatImportsIt);
        };

        let flaws = workshop
            .tries(through, texts, &library)
            .messages
            .iter()
            .filter(|message| {
                message
                    .at
                    .as_ref()
                    .is_some_and(|at| at.file.as_os_str() == self.file.as_str())
            })
            .map(|message| flaw_of(message, &self.file, text))
            .collect();

        (flaws, Vouched::ByReadingIt)
    }
}

impl Asked {
    pub fn is_vouched_for_by_nothing(&self) -> Checked {
        Checked {
            serial: self.serial,
            revision: self.revision,
            faults: Vec::new(),
            vouched: Vouched::ByNothingThatImportsIt,
        }
    }

    pub fn answered(&self) -> Checked {
        let (faults, vouched) = match &self.read_as {
            As::AScript => (faults_of_a_script(&self.text), Vouched::ByReadingIt),
            As::ASurface(at) => at.flaws_in(&self.text),
        };

        Checked {
            serial: self.serial,
            revision: self.revision,
            faults,
            vouched,
        }
    }
}

fn checks(asked: &Receiver<Asked>, tells: &Sender<Checked>) {
    while let Ok(first) = asked.recv() {
        let mut latest = BTreeMap::from([(first.serial, first)]);

        latest.extend(asked.try_iter().map(|asked| (asked.serial, asked)));

        for asked in latest.into_values() {
            if tells.send(asked.answered()).is_err() {
                return;
            }
        }
    }
}

impl Checking {
    fn started(&mut self) -> Option<&Thread> {
        if self.thread.is_none() && !self.has_failed {
            let (asks, asked) = channel();
            let (tells, told) = channel();

            let started = Builder::new()
                .name(CHECKS.to_owned())
                .spawn(move || checks(&asked, &tells));

            match started {
                Ok(_) => self.thread = Some(Thread { asks, told }),

                Err(error) => {
                    self.has_failed = true;
                    tracing::warn!(
                        error = &error as &dyn std::error::Error,
                        "what is wrong with a large script is found on the frame's own thread"
                    );
                }
            }
        }

        self.thread.as_ref()
    }

    pub fn asks(&mut self, asked: Asked) -> Option<Checked> {
        let Some(thread) = self.started() else {
            return Some(asked.answered());
        };

        match thread.asks.send(asked) {
            Ok(()) => None,

            Err(unsent) => {
                self.thread = None;
                self.has_failed = true;

                Some(unsent.0.answered())
            }
        }
    }

    pub fn answers(&self) -> Vec<Checked> {
        self.thread
            .as_ref()
            .map(|thread| thread.told.try_iter().collect())
            .unwrap_or_default()
    }
}
