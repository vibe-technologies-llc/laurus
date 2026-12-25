mod checked;
mod cooked;
mod tested;
mod worded;

use std::path::Path;

use laurus_asset::write_whole;
use serde::Serialize;
use serde_json::{Map, Value};

pub use self::cooked::CookedFiles;
use crate::error::{Error, Result};

const VERSION: u32 = 1;

type Names = Map<String, Value>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document(String);

#[derive(Serialize)]
struct Versioned<T> {
    version: u32,
    #[serde(flatten)]
    says: T,
}

impl Document {
    fn of(says: impl Serialize) -> Result<Self> {
        let versioned = Versioned {
            version: VERSION,
            says,
        };

        serde_json::to_string_pretty(&versioned)
            .map(Self)
            .map_err(|source| Error::DocumentNotSaid { source })
    }

    pub fn text(&self) -> &str {
        &self.0
    }

    pub fn writes(&self, into: &Path) -> Result<()> {
        write_whole(into, &[self.0.as_bytes(), b"\n"]).map_err(|source| Error::Asset { source })
    }
}

fn named<const COUNT: usize>(all: [(&str, Value); COUNT]) -> Names {
    all.into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect()
}
