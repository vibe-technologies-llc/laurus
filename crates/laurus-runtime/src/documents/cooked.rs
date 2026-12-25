use std::{collections::BTreeSet, error::Error as _, iter};

use parking_lot::Mutex;
use serde::Serialize;

use super::Document;
use crate::{
    cook::{CookedAhead, OneCooked},
    error::Result,
};

#[derive(Serialize)]
struct Cooked<'a> {
    made: usize,
    there_before: usize,
    failed: usize,
    bytes: u64,
    seconds: f64,
    left_to_play: usize,
    files: Vec<Made>,
    failures: Vec<Failure>,
    missing: &'a BTreeSet<String>,
}

#[derive(Clone, Serialize)]
struct Made {
    file: String,
    bytes: u64,
    seconds: f64,
}

#[derive(Clone, Serialize)]
struct Failure {
    file: String,
    said: String,
    causes: Vec<String>,
}

#[derive(Default)]
struct Noted {
    made: Vec<Made>,
    failures: Vec<Failure>,
}

#[derive(Default)]
pub struct CookedFiles(Mutex<Noted>);

impl CookedFiles {
    pub fn notes(&self, one: &OneCooked<'_>) {
        let mut noted = self.0.lock();

        match one {
            OneCooked::Made { file, bytes, took } => noted.made.push(Made {
                file: (*file).to_owned(),
                bytes: *bytes,
                seconds: took.as_secs_f64(),
            }),

            OneCooked::Failed { file, error } => noted.failures.push(Failure {
                file: (*file).to_owned(),
                said: format!("{file} could not be cooked: {error}"),
                causes: iter::successors(error.source(), |cause| (*cause).source())
                    .map(ToString::to_string)
                    .collect(),
            }),
        }
    }

    pub fn document(&self, ahead: &CookedAhead) -> Result<Document> {
        let noted = self.0.lock();
        let mut files = noted.made.clone();
        let mut failures = noted.failures.clone();

        files.sort_by(|one, other| one.file.cmp(&other.file));
        failures.sort_by(|one, other| one.file.cmp(&other.file));

        Document::of(Cooked {
            made: ahead.made,
            there_before: ahead.there_before,
            failed: ahead.failed,
            bytes: ahead.bytes,
            seconds: ahead.took.as_secs_f64(),
            left_to_play: ahead.left_to_play,
            files,
            failures,
            missing: &ahead.missing,
        })
    }
}
