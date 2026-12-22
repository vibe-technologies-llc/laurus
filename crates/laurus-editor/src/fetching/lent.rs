#[cfg(test)]
mod fuzzed;

use std::{
    fs,
    path::{Path, PathBuf},
};

use laurus_asset::write_whole;
use laurus_fetch::{Digests, Form, Going, Offer, Standing, digests_in, standing_as_in};
use laurus_scene::{Step, headed, undated};
use toml::{Table, Value};

const KIND: &str = "fetched";
const FOLDER: &str = "fetched";
const FORM: &str = "form";
const FILES: &str = "files";
const LIES: &str = "lies";
const MOST_BYTES: u64 = 1 << 20;
const MOST_PLACES: usize = 16;

const STEPS: &[Step] = &[];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Record {
    form: String,
    files: Digests,
    lies: Vec<PathBuf>,
}

pub struct Lent {
    kept_at: PathBuf,
    form: String,
}

impl Record {
    fn read(text: &str) -> laurus_scene::Result<Self> {
        let table = undated(text, KIND, STEPS)?;

        let files = table
            .get(FILES)
            .and_then(Value::as_table)
            .into_iter()
            .flatten()
            .filter_map(|(name, digest)| Some((name.clone(), digest.as_str()?.to_owned())))
            .collect();
        let lies = table
            .get(LIES)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(PathBuf::from)
            .filter(|folder| folder.is_absolute())
            .take(MOST_PLACES)
            .collect();

        Ok(Self {
            form: table
                .get(FORM)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            files,
            lies,
        })
    }

    fn written(&self) -> String {
        let lies = self
            .lies
            .iter()
            .filter_map(|folder| folder.to_str())
            .map(Value::from)
            .collect();
        let files = self
            .files
            .iter()
            .map(|(name, digest)| (name.clone(), Value::from(digest.as_str())))
            .collect();

        let table = Table::from_iter([
            (FORM.to_owned(), Value::from(self.form.as_str())),
            (LIES.to_owned(), Value::Array(lies)),
            (FILES.to_owned(), Value::Table(files)),
        ]);

        format!("{}\n{table}", headed(KIND, STEPS))
    }
}

impl Lent {
    pub fn of(settings: &Path, offer: &Offer, form: &Form) -> Self {
        Self {
            kept_at: settings.join(FOLDER).join(offer.giver.word()).join(format!(
                "{}-{}.toml",
                offer.id,
                form.word()
            )),
            form: form.told_apart_by(),
        }
    }

    fn record(&self) -> Option<Record> {
        if fs::metadata(&self.kept_at).ok()?.len() > MOST_BYTES {
            return None;
        }

        Record::read(&fs::read_to_string(&self.kept_at).ok()?)
            .inspect_err(|error| {
                tracing::debug!(
                    error = error as &dyn std::error::Error,
                    path = %self.kept_at.display(),
                    "where something fetched before lies cannot be told"
                );
            })
            .ok()
            .filter(|record| record.form == self.form && !record.files.is_empty())
    }

    pub fn standing(&self, into: &Path, going: &Going) -> Option<Standing> {
        let record = self.record()?;

        record
            .lies
            .iter()
            .filter(|folder| *folder != into)
            .find_map(|folder| {
                standing_as_in(folder, &record.files, into, going)
                    .inspect_err(|error| {
                        tracing::debug!(
                            error = error as &dyn std::error::Error,
                            folder = %folder.display(),
                            "what another project fetched is not there as it came"
                        );
                    })
                    .ok()
            })
    }

    pub fn lies_in(&self, folder: &Path) {
        let Ok(files) = digests_in(folder, &Going::default().stop) else {
            return;
        };
        let elsewhere = self
            .record()
            .filter(|before| before.files == files)
            .into_iter()
            .flat_map(|before| before.lies)
            .filter(|other| other != folder && other.is_dir());

        let record = Record {
            form: self.form.clone(),
            lies: [folder.to_owned()]
                .into_iter()
                .chain(elsewhere)
                .take(MOST_PLACES)
                .collect(),
            files,
        };

        if let Err(error) = write_whole(&self.kept_at, &[record.written().as_bytes()]) {
            tracing::debug!(
                error = &error as &dyn std::error::Error,
                path = %self.kept_at.display(),
                "where something fetched lies is not kept"
            );
        }
    }
}
