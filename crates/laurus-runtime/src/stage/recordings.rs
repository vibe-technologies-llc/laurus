use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
};

use laurus_audio::{Envelope, Piece};
use laurus_core::span;
use laurus_video::Film;

use super::Stage;
use crate::{
    roots::Roots,
    sound::recorded_at,
    watch::{Eye, Watcher},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Recording {
    pub lasts: f64,
    pub envelope: Option<Envelope>,
}

struct Told {
    file: String,
    asked: u64,
    is_all: bool,
    recording: Option<Arc<Recording>>,
}

struct Held {
    asked: u64,
    is_read: bool,
}

pub(super) struct Recordings {
    roots: Roots,
    held: BTreeMap<String, Held>,
    known: BTreeMap<String, Arc<Recording>>,
    asked: u64,
    says: Sender<Told>,
    said: Receiver<Told>,
    eye: Eye,
    written_again: Receiver<String>,
}

fn read(roots: &Roots, file: &str, tells: impl Fn(Option<Recording>, bool)) {
    let Ok(path) = roots.found(file) else {
        return tells(None, true);
    };
    let piece = Piece::read_through(&path, recorded_at).ok();
    let of_a_film = Film::open(&path, recorded_at)
        .ok()
        .and_then(|film| film.lasts());

    let lasts = piece
        .as_ref()
        .map(|piece| piece.lasts().as_secs_f64())
        .into_iter()
        .chain(of_a_film)
        .filter(|lasts| *lasts > 0.0)
        .reduce(f64::max);
    let Some(lasts) = lasts else {
        return tells(None, true);
    };
    let recording = |envelope| Some(Recording { lasts, envelope });

    match piece {
        None => tells(recording(None), true),

        Some(piece) => {
            tells(recording(None), false);

            let envelope = Envelope::of(&piece)
                .inspect_err(|error| {
                    tracing::info!(
                        error = error as &dyn std::error::Error,
                        file,
                        "a sound is drawn without how loud it is"
                    );
                })
                .ok();

            tells(recording(envelope), true);
        }
    }
}

impl Recordings {
    pub fn within(roots: Roots, watcher: &Watcher) -> Self {
        let (says, said) = channel();
        let (eye, written_again) = watcher.eye();

        Self {
            roots,
            held: BTreeMap::new(),
            known: BTreeMap::new(),
            asked: 0,
            says,
            said,
            eye,
            written_again,
        }
    }

    fn reads(&mut self, file: &str) {
        self.asked += 1;

        let (asked, roots, says) = (self.asked, self.roots.clone(), self.says.clone());
        let file = file.to_owned();
        let held = Held {
            asked,
            is_read: false,
        };

        self.held.insert(file.clone(), held);

        rayon::spawn(move || {
            let _reads = span("read how loud a sound is");

            read(&roots, &file, |recording, is_all| {
                says.send(Told {
                    file: file.clone(),
                    asked,
                    is_all,
                    recording: recording.map(Arc::new),
                })
                .ok();
            });
        });
    }

    fn takes_what_was_read(&mut self) {
        while let Ok(told) = self.said.try_recv() {
            let Some(held) = self.held.get_mut(&told.file) else {
                continue;
            };

            if held.asked != told.asked {
                continue;
            }

            held.is_read = told.is_all;

            let knows_more_already = !told.is_all
                && self
                    .known
                    .get(&told.file)
                    .is_some_and(|known| known.envelope.is_some());

            match told.recording.filter(|_| !knows_more_already) {
                Some(recording) => {
                    self.known.insert(told.file, recording);
                }

                None if knows_more_already => {}

                None => {
                    self.known.remove(&told.file);
                }
            }
        }
    }

    fn follows(&mut self, files: &BTreeSet<String>) {
        let written_again: BTreeSet<String> = self.written_again.try_iter().collect();

        self.takes_what_was_read();
        self.held.retain(|file, _| files.contains(file));
        self.known.retain(|file, _| files.contains(file));

        for file in files {
            let is_new = !self.held.contains_key(file);

            if is_new {
                self.eye.on(file);
            }

            if is_new || written_again.contains(file) {
                self.reads(file);
            }
        }
    }

    fn are_all_read(&self) -> bool {
        self.held.values().all(|held| held.is_read)
    }
}

impl Stage {
    pub fn follows_the_recordings(
        &mut self,
        files: &BTreeSet<String>,
    ) -> Option<(&BTreeMap<String, Arc<Recording>>, bool)> {
        let recordings = &mut self.edited.as_mut()?.recordings;

        recordings.follows(files);

        Some((&recordings.known, recordings.are_all_read()))
    }
}
