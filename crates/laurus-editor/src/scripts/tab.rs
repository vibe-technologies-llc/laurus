use std::{
    mem,
    ops::Range,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

use laurus_asset::files;
use laurus_script::{
    Defines, Halts, Where, defined_in, outline::Outline, span_of, where_in, where_it_halts,
};

use crate::{
    error::{Error, Result},
    over_a_game::writes_text,
    scripts::{
        LARGE,
        checking::{As, Asked, Checked, Vouched},
        finding::Words,
        heard::Heard,
        lines::lines_led,
        marks::{Mark, Marked},
        reach::Lacking,
        slang::outline::Surface,
        tongue::Tongue,
    },
    versions::refuses_what_wants_a_lock,
};

pub const MOST_BYTES: u64 = 1 << 20;
pub const WAITS: f64 = 0.3;
const ONE_GESTURE: f64 = 1.0;
const MOST_COPIES: u32 = 1000;
const THE_SCRIPTS: &str = "scripts";
const THE_SHADERS: &str = "shaders";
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

struct Led {
    revision: u64,
    text: Arc<str>,
    is_the_same: bool,
    into_the_game: Vec<Option<usize>>,
    out_of_it: Vec<Option<usize>>,
}

pub struct Tab {
    pub path: PathBuf,
    pub tongue: Tongue,
    pub pack: Option<String>,
    pub serial: u64,
    pub text: String,
    saved: Arc<str>,
    is_gone: bool,
    written_at: Instant,
    outline: (u64, Outline),
    surface: Option<Arc<Surface>>,
    done: Vec<Step>,
    undone: Vec<Step>,
    last_change: f64,
    joins: bool,
    revision: u64,
    checked: Option<u64>,
    asked: Option<u64>,
    pub faults: Vec<Flaw>,
    vouched: Vouched,
    played: Vec<Flaw>,
    marks: Vec<Mark>,
    is_played_as: Option<Arc<str>>,
    led: Option<Led>,
    pub completing: Option<usize>,
    pub selects: Option<Range<usize>>,
    pub shows: Option<usize>,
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

fn led_to(led: &[Option<usize>], line: usize) -> Option<usize> {
    let to = led.get(line.checked_sub(1)?).copied().flatten()?;

    Some(to + 1)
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

pub fn pack_of(path: &Path) -> Option<String> {
    let pack = files::pack_around(path)?;

    Some(pack.file_stem()?.to_string_lossy().into_owned())
}

pub fn copied_into(project: &Path, path: &Path) -> Result<PathBuf> {
    let text = text_of(path)?;
    let folder = project.join(match Tongue::of(path) {
        Tongue::Rhai => THE_SCRIPTS,
        Tongue::Slang => THE_SHADERS,
    });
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
        writes_text(&copy, &text, |source| Error::SavingAScript {
            path: copy.clone(),
            source,
        })?;
    }

    Ok(copy)
}

impl Tab {
    pub fn read(path: &Path, serial: u64) -> Result<Self> {
        let text = text_of(path)?;
        let tongue = Tongue::of(path);

        Ok(Self {
            path: path.to_owned(),
            tongue,
            pack: pack_of(path),
            serial,
            saved: text.as_str().into(),
            is_gone: false,
            written_at: Instant::now(),
            outline: (0, tongue.outlined(&text)),
            surface: tongue.read_as_a_surface(&text),
            text,
            done: Vec::new(),
            undone: Vec::new(),
            last_change: f64::NEG_INFINITY,
            joins: false,
            revision: 0,
            checked: None,
            asked: None,
            faults: Vec::new(),
            vouched: Vouched::ByReadingIt,
            played: Vec::new(),
            marks: Vec::new(),
            is_played_as: None,
            led: None,
            completing: None,
            selects: None,
            shows: None,
        })
    }

    pub fn name(&self) -> String {
        self.path.file_name().map_or_else(
            || self.path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    pub fn is_unsaved(&self) -> bool {
        self.pack.is_none() && (self.is_gone || *self.text != *self.saved)
    }

    pub fn changed_from(&mut self, before: String, caret: usize, now: f64, is_typed: bool) {
        if before == self.text {
            return;
        }

        let edited = edited_between(&before, &self.text);

        self.marks_follow(&before);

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

        for flaw in self.faults.iter_mut().chain(&mut self.played) {
            flaw.span = moved_within(&self.text, &flaw.span, edited);
            flaw.at = where_in(&self.text, flaw.span.start);
        }
    }

    fn marks_follow(&mut self, before: &str) {
        if self.marks.is_empty() {
            return;
        }

        let led = lines_led(before, &self.text);

        for mark in mem::take(&mut self.marks) {
            if let Some(line) = led_to(&led, mark.line)
                && self.mark_at(line).is_none()
            {
                self.marks.push(mark.moved_to(line));
            }
        }
    }

    pub fn replaces_all(&mut self, words: &Words, with: &str, now: f64) -> usize {
        if self.pack.is_some() {
            return 0;
        }

        let Some((replaced, matches)) = words.replaced_in(&self.text, with) else {
            return 0;
        };

        let before = mem::replace(&mut self.text, replaced);
        let caret = edited_between(&before, &self.text).0;

        self.changed_from(before, caret, now, false);
        self.completing = None;

        matches
    }

    pub fn marked(&self) -> &[Mark] {
        &self.marks
    }

    pub fn mark_at(&self, line: usize) -> Option<&Mark> {
        self.marks.iter().find(|mark| mark.line == line)
    }

    pub fn mark_at_mut(&mut self, line: usize) -> Option<&mut Mark> {
        self.marks.iter_mut().find(|mark| mark.line == line)
    }

    pub fn is_marked_with(&mut self, marks: Vec<Mark>) {
        let lines = self.text.split('\n').count();

        self.marks = marks
            .into_iter()
            .filter(|mark| (1..=lines).contains(&mark.line))
            .collect();
    }

    pub fn lets_go_of_the_mark_at(&mut self, line: usize) {
        self.marks.retain(|mark| mark.line != line);
    }

    pub fn lets_go_of_every_mark(&mut self) {
        self.marks.clear();
    }

    pub const fn is_stopped_at(&self) -> bool {
        matches!(self.tongue, Tongue::Rhai)
    }

    pub fn marks(&mut self, line: usize) -> Marked {
        if !self.is_stopped_at() {
            return Marked::Nowhere(line);
        }

        let runs_at = match where_it_halts(&self.text, line) {
            Halts::At(runs_at) => runs_at,
            Halts::NotRead => line,
            Halts::Nowhere => return Marked::Nowhere(line),
        };

        if self.mark_at(runs_at).is_none() {
            self.marks.push(Mark::at(runs_at));
            self.marks.sort_by_key(|mark| mark.line);
        }

        Marked::At(runs_at)
    }

    pub fn marks_or_not(&mut self, line: usize) -> Marked {
        let before = self.marks.len();

        self.marks.retain(|mark| mark.line != line);

        if self.marks.len() < before {
            Marked::NotAnyMore(line)
        } else {
            self.marks(line)
        }
    }

    pub fn is_played_as(&mut self, text: Option<Arc<str>>) {
        self.is_played_as = text;
    }

    fn led(&mut self) -> &Led {
        let played = self.is_played_as.as_ref().unwrap_or(&self.saved);

        let is_known = self
            .led
            .as_ref()
            .is_some_and(|led| led.revision == self.revision && Arc::ptr_eq(&led.text, played));

        if !is_known {
            self.led = None;
        }

        self.led.get_or_insert_with(|| {
            let is_the_same = **played == *self.text;
            let along = |before: &str, after: &str| {
                if is_the_same {
                    Vec::new()
                } else {
                    lines_led(before, after)
                }
            };

            Led {
                revision: self.revision,
                text: Arc::clone(played),
                is_the_same,
                into_the_game: along(&self.text, played),
                out_of_it: along(played, &self.text),
            }
        })
    }

    pub fn line_in_the_game(&mut self, line: usize) -> Option<usize> {
        let led = self.led();

        if led.is_the_same {
            Some(line)
        } else {
            led_to(&led.into_the_game, line)
        }
    }

    pub fn line_out_of_the_game(&mut self, line: usize) -> Option<usize> {
        let led = self.led();

        if led.is_the_same {
            Some(line)
        } else {
            led_to(&led.out_of_it, line)
        }
    }

    pub fn marks_in_the_game(&mut self) -> Vec<(Mark, Option<usize>)> {
        self.marks
            .clone()
            .into_iter()
            .map(|mark| {
                let line = self.line_in_the_game(mark.line);

                (mark, line)
            })
            .collect()
    }

    pub fn marks_as_saved(&mut self) -> Vec<Mark> {
        self.is_played_as = None;

        self.marks_in_the_game()
            .into_iter()
            .filter_map(|(mark, line)| Some(mark.moved_to(line?)))
            .collect()
    }

    pub fn begins_at(&self, line: usize) -> usize {
        self.text
            .split_inclusive('\n')
            .take(line.saturating_sub(1))
            .map(str::len)
            .sum()
    }

    fn steps_to(&mut self, step: Step, now: f64) -> Step {
        let edited = edited_between(&self.text, &step.text);
        let left = Step {
            text: mem::replace(&mut self.text, step.text),
            caret: step.caret,
        };

        self.joins = false;
        self.marks_follow(&left.text);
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
        *self.saved == *text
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
        writes_text(&self.path, &self.text, |source| Error::SavingAScript {
            path: self.path.clone(),
            source,
        })?;

        self.saved = self.text.as_str().into();
        self.is_gone = false;
        self.written_at = Instant::now();
        self.played.clear();

        Ok(())
    }

    pub fn is_quiet(&self, now: f64) -> bool {
        now - self.last_change >= WAITS
    }

    pub const fn revised(&self) -> (u64, u64) {
        (self.serial, self.revision)
    }

    pub const fn is_to_be_checked_again(&mut self) {
        self.checked = None;
        self.asked = None;
    }

    pub fn wants_a_check(&mut self, now: f64) -> Option<Asked> {
        let is_asked = self.checked == Some(self.revision) || self.asked == Some(self.revision);

        if !self.is_quiet(now) || is_asked {
            return None;
        }

        self.asked = Some(self.revision);

        Some(Asked {
            serial: self.serial,
            revision: self.revision,
            text: self.text.clone(),
            read_as: As::AScript,
        })
    }

    pub fn takes(&mut self, checked: Checked) {
        if checked.serial == self.serial && checked.revision == self.revision {
            self.faults = checked.faults;
            self.vouched = checked.vouched;
            self.checked = Some(checked.revision);
        }
    }

    pub fn is_checked(&self) -> bool {
        self.checked == Some(self.revision)
    }

    pub fn is_read_by_nothing(&self) -> bool {
        self.is_checked() && self.vouched == Vouched::ByNothingThatImportsIt
    }

    pub fn outlines(&mut self, now: f64) {
        if self.outline.0 != self.revision && (self.is_quiet(now) || self.text.len() < LARGE) {
            self.outline = (self.revision, self.tongue.outlined(&self.text));
            self.surface = self.tongue.read_as_a_surface(&self.text);
        }
    }

    pub const fn outline(&self) -> &Outline {
        &self.outline.1
    }

    pub const fn surface(&self) -> Option<&Arc<Surface>> {
        self.surface.as_ref()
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

        if *text == *self.saved {
            return false;
        }

        let is_edited = self.is_unsaved();

        self.saved = text.into();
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
        let unused = lacking.iter().map(|lacking| {
            let start = self.text.floor_char_boundary(lacking.span.start);

            Flaw {
                span: start..self.text.floor_char_boundary(lacking.span.end),
                at: where_in(&self.text, start),
                says: lacking.lacks.to_string(),
                is_of_the_game: false,
            }
        });

        let asked = self.marks.iter().filter_map(|mark| {
            let start = self.begins_at(mark.line);

            Some(Flaw {
                span: start..start,
                at: Where {
                    line: mark.line,
                    column: 1,
                },
                says: format!("What the mark asks first: {}", mark.is_wrong()?),
                is_of_the_game: false,
            })
        });

        let mut all: Vec<Flaw> = self
            .faults
            .iter()
            .cloned()
            .chain(unused)
            .chain(asked)
            .chain(self.played.iter().cloned())
            .collect();

        all.sort_by_key(|flaw| (flaw.span.start, flaw.is_of_the_game));
        all
    }
}
