use std::{
    io,
    path::{Path, PathBuf},
};

use laurus_asset::write_whole;
use laurus_scene::{Step, headed, undated};
use toml::{Table, Value};

use crate::{
    error::{Error, Result},
    settings,
};

pub const FILE: &str = "console.toml";
const KIND: &str = "console";
const LINES: &str = "lines";
const STEPS: &[Step] = &[];

pub const MOST_KEPT: usize = 200;
pub const LONGEST_LINE: usize = 1000;

#[derive(Debug, Default)]
pub struct Typed {
    kept_at: Option<PathBuf>,
    lines: Vec<String>,
}

fn may_be_kept(line: &str) -> bool {
    !line.trim().is_empty()
        && line.chars().count() <= LONGEST_LINE
        && !line.contains(char::is_control)
}

impl Typed {
    pub fn read(text: &str) -> laurus_scene::Result<Vec<String>> {
        let table = undated(text, KIND, STEPS)?;

        let mut lines: Vec<String> = table
            .get(LINES)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|line| may_be_kept(line))
            .map(str::to_owned)
            .collect();

        lines.drain(..lines.len().saturating_sub(MOST_KEPT));

        Ok(lines)
    }

    pub fn written(&self) -> String {
        let lines = self.lines.iter().cloned().map(Value::String).collect();
        let table = Table::from_iter([(LINES.to_owned(), Value::Array(lines))]);

        format!("{}\n{table}", headed(KIND, STEPS))
    }

    pub fn within(settings: &Path) -> Result<Self> {
        let path = settings.join(FILE);

        let lines = match settings::read(&path) {
            Ok(text) => Self::read(&text).map_err(|source| Error::TypedLines {
                path: path.clone(),
                source,
            })?,

            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),

            Err(source) => return Err(Error::ReadingTypedLines { path, source }),
        };

        Ok(Self {
            kept_at: Some(path),
            lines,
        })
    }

    pub fn by_this_person(settings: &Path) -> Self {
        Self::within(settings).unwrap_or_else(|error| {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "what was typed into the console before is passed over, and what is typed now is not kept"
            );

            Self::default()
        })
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    pub fn adds(&mut self, line: &str) {
        if !may_be_kept(line) {
            return;
        }

        self.lines.retain(|known| known != line);
        self.lines.push(line.to_owned());
        self.lines
            .drain(..self.lines.len().saturating_sub(MOST_KEPT));

        let Some(path) = &self.kept_at else {
            return;
        };

        if let Err(error) = write_whole(path, &[self.written().as_bytes()]) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "what is typed into the console is not kept"
            );
        }
    }
}
