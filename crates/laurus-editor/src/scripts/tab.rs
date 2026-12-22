use std::{
    mem,
    ops::Range,
    path::{Path, PathBuf},
    time::Instant,
};

use laurus_asset::{files, write_whole};
use laurus_script::{Defines, Fault, Where, defined_in, span_of, where_in};

use crate::{
    error::{Error, Result},
    scripts::{
        LARGE,
        checking::{Asked, Checked},
        heard::Heard,
        outline::Outline,
        reach::Lacking,
    },
    versions::refuses_what_wants_a_lock,
};

pub const MOST_BYTES: u64 = 1 << 20;
pub const WAITS: f64 = 0.3;
const ONE_GESTURE: f64 = 1.0;
const MOST_COPIES: u32 = 1000;
const THE_SCRIPTS: &str = "scripts";
const MOST_UNDONE: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Step {
    text: String,
    caret: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flaw {
    pub span: Range<usize>,
    pub at: Where,
    pub says: String,
    pub is_of_the_game: bool,
}

pub struct Tab {
    pub path: PathBuf,
    pub pack: Option<String>,
    pub serial: u64,
    pub text: String,
    saved: String,
    is_gone: bool,
    written_at: Instant,
    outline: (u64, Outline),
    done: Vec<Step>,
    undone: Vec<Step>,
    last_change: f64,
    joins: bool,
    revision: u64,
    checked: Option<u64>,
    asked: Option<u64>,
    pub faults: Vec<Fault>,
    played: Vec<Flaw>,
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

fn moved_within(text: &str, span: &Range<usize>, edited: (usize, usize, usize)) -> Range<usize> {
    let span = moved(span, edited);

    text.floor_char_boundary(span.start)..text.floor_char_boundary(span.end.max(span.start))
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

fn pack_of(path: &Path) -> Option<String> {
    let pack = files::pack_around(path)?;

    Some(pack.file_stem()?.to_string_lossy().into_owned())
}

pub fn copied_into(project: &Path, path: &Path) -> Result<PathBuf> {
    let text = text_of(path)?;
    let folder = project.join(THE_SCRIPTS);
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let extension = path.extension().unwrap_or_default().to_string_lossy();

    let copy = (1..=MOST_COPIES)
        .map(|turn| match turn {
            1 => folder.join(format!("{stem}.{extension}")),
            turn => folder.join(format!("{stem}-{turn}.{extension}")),
        })
        .find(|copy| !copy.exists() || text_of(copy).is_ok_and(|there| there == text))
        .ok_or_else(|| Error::NoNameForTheScript {
            path: path.to_owned(),
        })?;

    if !copy.exists() {
        write_whole(&copy, &[text.as_bytes()]).map_err(|source| Error::SavingAScript {
            path: copy.clone(),
            source,
        })?;
    }

    Ok(copy)
}

impl Tab {
    pub fn read(path: &Path, serial: u64) -> Result<Self> {
        let text = text_of(path)?;

        Ok(Self {
            path: path.to_owned(),
            pack: pack_of(path),
            serial,
            saved: text.clone(),
            is_gone: false,
            written_at: Instant::now(),
            outline: (0, Outline::of(&text)),
            text,
            done: Vec::new(),
            undone: Vec::new(),
            last_change: f64::NEG_INFINITY,
            joins: false,
            revision: 0,
            checked: None,
            asked: None,
            faults: Vec::new(),
            played: Vec::new(),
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
        self.pack.is_none() && (self.is_gone || self.text != self.saved)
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
            fault.span = moved_within(&self.text, &fault.span, edited);
            fault.at = where_in(&self.text, fault.span.start);
        }

        for flaw in &mut self.played {
            flaw.span = moved_within(&self.text, &flaw.span, edited);
            flaw.at = where_in(&self.text, flaw.span.start);
        }
    }

    fn steps_to(&mut self, step: Step, now: f64) -> Step {
        let edited = edited_between(&self.text, &step.text);
        let left = Step {
            text: mem::replace(&mut self.text, step.text),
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
    pub fn is_written_as(&self, text: &str) -> bool {
        self.saved == text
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
        if let Some(pack) = &self.pack {
            return Err(Error::ScriptOfAPack {
                path: self.path.clone(),
                pack: pack.clone(),
            });
        }

        refuses_what_wants_a_lock(&self.path)?;
        write_whole(&self.path, &[self.text.as_bytes()]).map_err(|source| {
            Error::SavingAScript {
                path: self.path.clone(),
                source,
            }
        })?;

        self.saved.clone_from(&self.text);
        self.is_gone = false;
        self.written_at = Instant::now();
        self.played.clear();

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

    pub fn outlines(&mut self, now: f64) {
        let is_quiet = now - self.last_change >= WAITS;

        if self.outline.0 != self.revision && (is_quiet || self.text.len() < LARGE) {
            self.outline = (self.revision, Outline::of(&self.text));
        }
    }

    pub const fn outline(&self) -> &Outline {
        &self.outline.1
    }

    pub const fn outlined(&self) -> (u64, u64) {
        (self.serial, self.outline.0)
    }

    pub fn hears_of_its_file(&mut self, text: Option<&str>, looked_at: Instant, now: f64) -> bool {
        if looked_at <= self.written_at {
            return false;
        }

        let Some(text) = text else {
            if !self.is_gone {
                tracing::warn!(
                    path = %self.path.display(),
                    "a script open is not in its folder any more; saving it puts it back"
                );
            }

            self.is_gone = true;

            return false;
        };

        self.is_gone = false;

        if text == self.saved {
            return false;
        }

        let is_edited = self.is_unsaved();

        text.clone_into(&mut self.saved);
        self.played.clear();

        if is_edited {
            if self.is_unsaved() {
                tracing::warn!(
                    path = %self.path.display(),
                    "a script edited here was written by something else; saving it writes over that"
                );
            }

            return true;
        }

        let before = mem::replace(&mut self.text, text.to_owned());

        self.changed_from(before, 0, now, false);

        true
    }

    pub fn hears_the_game<'a>(&mut self, heard: impl IntoIterator<Item = &'a Heard>) {
        let edited = edited_between(&self.saved, &self.text);

        self.played = heard
            .into_iter()
            .filter(|heard| heard.path == self.path)
            .map(|heard| {
                let span = moved_within(&self.text, &self.played_at(heard), edited);

                Flaw {
                    at: where_in(&self.text, span.start),
                    span,
                    says: heard.says(),
                    is_of_the_game: true,
                }
            })
            .collect();
    }

    fn played_at(&self, heard: &Heard) -> Range<usize> {
        if heard.at.line > 0 {
            return span_of(&self.saved, heard.at);
        }

        let hook = heard.hook.and_then(|hook| {
            defined_in(&self.saved)
                .into_iter()
                .find(|defined| defined.what != Defines::Variable && defined.name == hook.name())
        });

        hook.map_or(0..0, |hook| hook.span)
    }

    pub fn flaws(&self, lacking: &[Lacking]) -> Vec<Flaw> {
        let written = self.faults.iter().map(|fault| Flaw {
            span: fault.span.clone(),
            at: fault.at,
            says: fault.wrong.to_string(),
            is_of_the_game: false,
        });
        let unused = lacking.iter().map(|lacking| {
            let start = self.text.floor_char_boundary(lacking.span.start);

            Flaw {
                span: start..self.text.floor_char_boundary(lacking.span.end),
                at: where_in(&self.text, start),
                says: lacking.lacks.to_string(),
                is_of_the_game: false,
            }
        });

        let mut all: Vec<Flaw> = written
            .chain(unused)
            .chain(self.played.iter().cloned())
            .collect();

        all.sort_by_key(|flaw| (flaw.span.start, flaw.is_of_the_game));
        all
    }
}
