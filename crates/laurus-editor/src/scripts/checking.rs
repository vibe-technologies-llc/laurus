use std::{
    collections::BTreeMap,
    sync::mpsc::{Receiver, Sender, channel},
    thread::Builder,
};

use laurus_script::{Fault, faults_of};

const CHECKS: &str = "laurus-script-faults";

pub struct Asked {
    pub serial: u64,
    pub revision: u64,
    pub text: String,
}

pub struct Checked {
    pub serial: u64,
    pub revision: u64,
    pub faults: Vec<Fault>,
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

fn checks(asked: &Receiver<Asked>, tells: &Sender<Checked>) {
    while let Ok(first) = asked.recv() {
        let mut latest = BTreeMap::from([(first.serial, first)]);

        latest.extend(asked.try_iter().map(|asked| (asked.serial, asked)));

        for asked in latest.into_values() {
            let checked = Checked {
                serial: asked.serial,
                revision: asked.revision,
                faults: faults_of(&asked.text),
            };

            if tells.send(checked).is_err() {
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
                        "the faults of a large script are found on the frame's own thread"
                    );
                }
            }
        }

        self.thread.as_ref()
    }

    pub fn asks(&mut self, asked: Asked) -> Option<Checked> {
        let Some(thread) = self.started() else {
            return Some(Checked {
                serial: asked.serial,
                revision: asked.revision,
                faults: faults_of(&asked.text),
            });
        };

        match thread.asks.send(asked) {
            Ok(()) => None,

            Err(unsent) => {
                self.thread = None;
                self.has_failed = true;

                let asked = unsent.0;

                Some(Checked {
                    serial: asked.serial,
                    revision: asked.revision,
                    faults: faults_of(&asked.text),
                })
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
