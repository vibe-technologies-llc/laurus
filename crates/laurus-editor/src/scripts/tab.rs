use std::{
    ops::Range,
    path::{Path, PathBuf},
};

use laurus_asset::{files, write_whole};
use laurus_script::{Fault, where_in};

use crate::{
    error::{Error, Result},
    scripts::checking::{Asked, Checked},
};

pub const MOST_BYTES: u64 = 1 << 20;
pub const WAITS: f64 = 0.3;
const ONE_GESTURE: f64 = 1.0;
const MOST_UNDONE: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Step {
    text: String,
    caret: usize,
}

pub struct Tab {
    pub path: PathBuf,
    pub serial: u64,
    pub text: String,
    saved: String,
    done: Vec<Step>,
    undone: Vec<Step>,
    last_change: f64,
    joins: bool,
    revision: u64,
    checked: Option<u64>,
    asked: Option<u64>,
    pub faults: Vec<Fault>,
    pub completing: Option<usize>,
    pub selects: Option<Range<usize>>,
}

fn edited_between(before: &str, after: &str) -> (usize, usize, usize) {
    let same_before = before
        .char_indices()
        .zip(after.chars())
        .find(|((_, one), other)| one != other)
        .map_or(before.len().min(after.len()), |((at, _), _)| at);

    let same_after = before[same_before..]
        .chars()
        .rev()
        .zip(after[same_before..].chars().rev())
        .take_while(|(one, other)| one == other)
        .map(|(one, _)| one.len_utf8())
        .sum::<usize>();

    (
        same_before,
        before.len() - same_after,
        after.len() - same_after,
    )
}

fn moved(span: &Range<usize>, (from, ended, ends): (usize, usize, usize)) -> Range<usize> {
    let moves = |at: usize| {
        if at <= from {
            at
        } else if at >= ended {
            at - ended + ends
        } else {
            ends
        }
    };

    moves(span.start)..moves(span.end)
}

pub fn text_of(path: &Path) -> Result<String> {
    let reading = |source| Error::ReadingAScript {
        path: path.to_owned(),
        source,
    };
    let bytes = files::bytes_of(path).map_err(reading)?;

    if bytes > MOST_BYTES {
        return Err(Error::ScriptTooLarge {
            path: path.to_owned(),
            bytes,
        });
    }

    files::read_to_string(path).map_err(reading)
}

impl Tab {
    pub fn read(path: &Path, serial: u64) -> Result<Self> {
        let text = text_of(path)?;

        Ok(Self {
            path: path.to_owned(),
            serial,
            saved: text.clone(),
            text,
            done: Vec::new(),
            undone: Vec::new(),
            last_change: f64::NEG_INFINITY,
            joins: false,
            revision: 0,
            checked: None,
            asked: None,
            faults: Vec::new(),
            completing: None,
            selects: None,
        })
    }

    pub fn name(&self) -> String {
        self.path.file_name().map_or_else(
            || self.path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    pub fn is_unsaved(&self) -> bool {
        self.text != self.saved
    }

    pub fn changed_from(&mut self, before: String, caret: usize, now: f64, is_typed: bool) {
        if before == self.text {
            return;
        }

        let edited = edited_between(&before, &self.text);
        let joins = self.joins && is_typed && now - self.last_change < ONE_GESTURE;

        if !joins {
            self.done.push(Step {
                text: before,
                caret,
            });

            if self.done.len() > MOST_UNDONE {
                self.done.remove(0);
            }
        }

        self.undone.clear();
        self.joins = is_typed;
        self.follows_an_edit(edited, now);
    }

    fn follows_an_edit(&mut self, edited: (usize, usize, usize), now: f64) {
        self.revision += 1;
        self.last_change = now;

        for fault in &mut self.faults {
            let span = moved(&fault.span, edited);

            fault.span = self.text.floor_char_boundary(span.start)
                ..self.text.floor_char_boundary(span.end.max(span.start));
            fault.at = where_in(&self.text, fault.span.start);
        }
    }

    fn steps_to(&mut self, step: Step, now: f64) -> Step {
        let edited = edited_between(&self.text, &step.text);
        let left = Step {
            text: std::mem::replace(&mut self.text, step.text),
            caret: step.caret,
        };

        self.joins = false;
        self.follows_an_edit(edited, now);

        left
    }

    pub fn undo(&mut self, caret: usize, now: f64) -> Option<usize> {
        let step = self.done.pop()?;
        let back_to = step.caret;
        let left = self.steps_to(step, now);

        self.undone.push(Step { caret, ..left });

        Some(back_to)
    }

    pub fn redo(&mut self, caret: usize, now: f64) -> Option<usize> {
        let step = self.undone.pop()?;
        let back_to = step.caret;
        let left = self.steps_to(step, now);

        self.done.push(Step { caret, ..left });

        Some(back_to)
    }

    #[cfg(test)]
    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    #[cfg(test)]
    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    pub fn writes(&mut self) -> Result<()> {
        write_whole(&self.path, &[self.text.as_bytes()]).map_err(|source| {
            Error::SavingAScript {
                path: self.path.clone(),
                source,
            }
        })?;

        self.saved.clone_from(&self.text);

        Ok(())
    }

    pub fn wants_a_check(&mut self, now: f64) -> Option<Asked> {
        let is_quiet = now - self.last_change >= WAITS;
        let is_asked = self.checked == Some(self.revision) || self.asked == Some(self.revision);

        if !is_quiet || is_asked {
            return None;
        }

        self.asked = Some(self.revision);

        Some(Asked {
            serial: self.serial,
            revision: self.revision,
            text: self.text.clone(),
        })
    }

    pub fn takes(&mut self, checked: Checked) {
        if checked.serial == self.serial && checked.revision == self.revision {
            self.faults = checked.faults;
            self.checked = Some(checked.revision);
        }
    }

    pub fn is_checked(&self) -> bool {
        self.checked == Some(self.revision)
    }
}
