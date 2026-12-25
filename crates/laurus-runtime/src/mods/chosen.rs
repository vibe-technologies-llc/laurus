use std::{
    io,
    path::{Path, PathBuf},
};

use laurus_asset::write_whole;
use laurus_scene::{Step, headed, is_a_title, undated};
use toml::{Table, Value};

use super::Named;
use crate::{
    error::{Error, Result},
    settings,
};

const KIND: &str = "mods";
const MODS: &str = "mods";
const NAME: &str = "name";
const RELEASE: &str = "release";
const IS_ON: &str = "is_on";
const IS_TRYING: &str = "is_trying";
const HAS_FAILED: &str = "has_failed";
const MOST_REMEMBERED: usize = 1024;

const STEPS: &[Step] = &[];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen {
    pub named: Named,
    pub is_on: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    kept_at: Option<PathBuf>,
    pub order: Vec<Chosen>,
    pub is_trying: bool,
    pub has_failed: bool,
    besides: Table,
}

impl Chosen {
    fn read(said: &Value) -> Option<Self> {
        let text = |key| said.get(key).and_then(Value::as_str).map(str::to_owned);

        Some(Self {
            named: Named {
                name: text(NAME).filter(|name| is_a_title(name))?,
                release: text(RELEASE).unwrap_or_default(),
            },
            is_on: said.get(IS_ON).and_then(Value::as_bool).unwrap_or_default(),
        })
    }

    fn written(&self) -> Value {
        Value::Table(Table::from_iter([
            (NAME.to_owned(), self.named.name.clone().into()),
            (RELEASE.to_owned(), self.named.release.clone().into()),
            (IS_ON.to_owned(), self.is_on.into()),
        ]))
    }
}

impl Choice {
    pub(crate) fn understood(text: &str) -> laurus_scene::Result<Self> {
        let mut says = undated(text, KIND, STEPS)?;
        let wrong = |key| laurus_scene::Error::SaysWrong { kind: KIND, key };

        let mut flag = |key| match says.remove(key) {
            None => Ok(false),
            Some(said) => said.as_bool().ok_or_else(|| wrong(key)),
        };

        let (is_trying, has_failed) = (flag(IS_TRYING)?, flag(HAS_FAILED)?);

        let order = match says.remove(MODS) {
            None => Vec::new(),
            Some(Value::Array(said)) if said.len() <= MOST_REMEMBERED => said
                .iter()
                .map(|said| Chosen::read(said).ok_or_else(|| wrong(MODS)))
                .collect::<laurus_scene::Result<_>>()?,
            Some(_) => return Err(wrong(MODS)),
        };

        Ok(Self {
            kept_at: None,
            order,
            is_trying,
            has_failed,
            besides: says,
        })
    }

    fn read(path: &Path) -> Result<Self> {
        let text = match settings::read(path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),

            Err(source) => {
                return Err(Error::ReadingTheModsChosen {
                    path: path.to_owned(),
                    source,
                });
            }
        };

        Self::understood(&text).map_err(|source| Error::ModsChosen {
            path: path.to_owned(),
            source,
        })
    }

    pub fn kept_at(path: PathBuf) -> Self {
        match Self::read(&path) {
            Ok(choice) => Self {
                kept_at: Some(path),
                ..choice
            },

            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "no mod is played, and what is chosen now is not kept"
                );

                Self::default()
            }
        }
    }

    pub fn written(&self) -> String {
        let mut says = self.besides.clone();

        for (key, is) in [(IS_TRYING, self.is_trying), (HAS_FAILED, self.has_failed)] {
            if is {
                says.insert(key.to_owned(), true.into());
            }
        }

        if !self.order.is_empty() {
            let order = self.order.iter().map(Chosen::written).collect();

            says.insert(MODS.to_owned(), Value::Array(order));
        }

        format!("{}\n{says}", headed(KIND, STEPS))
    }

    pub fn is_kept_where(&self) -> Option<&Path> {
        self.kept_at.as_deref()
    }

    pub fn is_kept(&self) {
        let Some(path) = &self.kept_at else {
            return;
        };

        if let Err(error) = write_whole(path, &[self.written().as_bytes()]) {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                path = %path.display(),
                "which mods are played could not be kept"
            );
        }
    }
}
