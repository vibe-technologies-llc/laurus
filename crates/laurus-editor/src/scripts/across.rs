use std::{
    ops::Range,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, TryRecvError, channel},
    },
    thread::Builder,
};

use laurus_asset::{files, write_whole};

use crate::{
    error::{Error, Result},
    files::scripts_under,
    scripts::{
        Scripts,
        finding::Words,
        tab::{pack_of, text_of},
        whole,
    },
    versions::refuses_what_wants_a_lock,
};

const SEARCHES: &str = "laurus-script-search";
const LETTERS_BEFORE: usize = 40;
const LETTERS_SHOWN: usize = 160;
const CUT: &str = "…";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub files: usize,
    pub bytes: u64,
    pub matches: usize,
}

impl Default for Bounds {
    fn default() -> Self {
        Self {
            files: 2000,
            bytes: 32 << 20,
            matches: 2000,
        }
    }
}

pub struct Asked {
    pub root: PathBuf,
    pub words: Words,
    pub open: Vec<(PathBuf, String)>,
    pub bounds: Bounds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stopped {
    Files(usize),
    Bytes(u64),
    Matches(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    pub at: Range<usize>,
    pub line: usize,
    pub column: usize,
    pub shown: String,
    pub bright: Range<usize>,
}

#[derive(Debug)]
pub struct InFile {
    pub path: PathBuf,
    pub named: String,
    pub is_only_read: bool,
    pub searched: Arc<str>,
    pub matches: Vec<Match>,
    pub all: usize,
}

#[derive(Debug, Default)]
pub struct Searched {
    pub files: Vec<InFile>,
    pub stopped: Option<Stopped>,
    pub unread: usize,
}

struct Going {
    given_up: Arc<AtomicBool>,
    came: Receiver<Searched>,
}

#[derive(Default)]
pub struct Across {
    going: Option<Going>,
    pub known: Option<Searched>,
    pub times_known: u64,
}

fn after_letters(text: &str, from: usize, letters: usize) -> usize {
    text[from..]
        .char_indices()
        .nth(letters)
        .map_or(text.len(), |(at, _)| from + at)
}

fn before_letters(text: &str, to: usize, letters: usize) -> usize {
    text[..to]
        .char_indices()
        .rev()
        .take(letters)
        .last()
        .map_or(to, |(at, _)| at)
}

fn matched(text: &str, at: Range<usize>, line: usize) -> Match {
    let begins = text[..at.start].rfind('\n').map_or(0, |end| end + 1);
    let ends = text[begins..]
        .find('\n')
        .map_or(text.len(), |end| begins + end);

    let whole = &text[begins..ends];

    let indent = whole.len() - whole.trim_start().len();
    let within = at.start - begins;

    let from = before_letters(whole, within, LETTERS_BEFORE).max(indent.min(within));
    let to = after_letters(whole, from, LETTERS_SHOWN);

    let lead = if from > indent { CUT } else { "" };
    let trail = if to < whole.len() { CUT } else { "" };
    let shown = format!("{lead}{}{trail}", whole[from..to].trim_end());

    let start = lead.len() + within - from;
    let end = (lead.len() + (at.end - begins).min(to) - from).min(shown.len());

    Match {
        column: whole[..within].chars().count() + 1,
        at,
        line,
        shown,
        bright: start.min(end)..end,
    }
}

fn matches_of(text: &str, spans: Vec<Range<usize>>) -> Vec<Match> {
    let mut line = 1;
    let mut counted = 0;

    spans
        .into_iter()
        .map(|span| {
            line += text[counted..span.start].matches('\n').count();
            counted = span.start;

            matched(text, span, line)
        })
        .collect()
}

fn named(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}

fn to_search(asked: &Asked) -> Vec<(String, PathBuf)> {
    let root = whole(&asked.root);
    let mut all: Vec<(String, PathBuf)> = scripts_under(&root)
        .into_iter()
        .map(|(name, path)| (name, whole(&path)))
        .collect();

    let gone: Vec<(String, PathBuf)> = asked
        .open
        .iter()
        .filter(|(path, _)| path.starts_with(&root) && !files::is_file(path))
        .map(|(path, _)| (named(&root, path), path.clone()))
        .collect();

    all.extend(gone);
    all.sort();
    all
}

pub fn searched(asked: &Asked, is_given_up: &AtomicBool) -> Option<Searched> {
    let mut searched = Searched::default();
    let mut bytes = 0;
    let mut listed = 0;

    for (at, (name, path)) in to_search(asked).into_iter().enumerate() {
        if is_given_up.load(Ordering::Relaxed) {
            return None;
        }

        if at >= asked.bounds.files {
            searched.stopped = Some(Stopped::Files(asked.bounds.files));
            break;
        }

        if listed >= asked.bounds.matches {
            searched.stopped = Some(Stopped::Matches(asked.bounds.matches));
            break;
        }

        let drafted = asked.open.iter().find(|(open, _)| *open == path);
        let text: Arc<str> = match drafted {
            Some((_, text)) => text.as_str().into(),

            None => match text_of(&path) {
                Ok(text) => text.into(),

                Err(error) => {
                    tracing::debug!(
                        error = &error as &dyn std::error::Error,
                        "a script was not searched"
                    );
                    searched.unread += 1;
                    continue;
                }
            },
        };

        bytes += text.len() as u64;

        if bytes > asked.bounds.bytes {
            searched.stopped = Some(Stopped::Bytes(asked.bounds.bytes));
            break;
        }

        let mut spans = asked.words.found_in(&text, usize::MAX);

        let all = spans.len();

        if all == 0 {
            continue;
        }

        let left = asked.bounds.matches - listed;

        if all > left {
            spans.truncate(left);
            searched.stopped = Some(Stopped::Matches(asked.bounds.matches));
        }

        listed += spans.len();
        searched.files.push(InFile {
            is_only_read: pack_of(&path).is_some(),
            matches: matches_of(&text, spans),
            searched: text,
            named: name,
            path,
            all,
        });
    }

    Some(searched)
}

impl Across {
    pub fn begins(&mut self, asked: Asked) {
        self.gives_up();

        if asked.words.sought.is_empty() {
            self.knows(Searched::default());

            return;
        }

        let given_up = Arc::new(AtomicBool::new(false));
        let is_given_up = Arc::clone(&given_up);
        let (says, came) = channel();

        let begun = Builder::new().name(SEARCHES.to_owned()).spawn(move || {
            if let Some(found) = searched(&asked, &is_given_up) {
                says.send(found).ok();
            }
        });

        match begun {
            Ok(_) => self.going = Some(Going { given_up, came }),

            Err(error) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "the scripts could not be searched"
                );
                self.knows(Searched::default());
            }
        }
    }

    pub fn gives_up(&mut self) {
        if let Some(going) = self.going.take() {
            going.given_up.store(true, Ordering::Relaxed);
        }
    }

    fn knows(&mut self, found: Searched) {
        self.known = Some(found);
        self.times_known += 1;
    }

    pub fn hears(&mut self) {
        let Some(going) = &self.going else {
            return;
        };

        match going.came.try_recv() {
            Ok(found) => {
                self.going = None;
                self.knows(found);
            }

            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.going = None,
        }
    }

    pub const fn is_awaited(&self) -> bool {
        self.going.is_some()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToReplace {
    pub path: PathBuf,
    pub named: String,
    pub searched: Arc<str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replacing {
    pub words: Words,
    pub with: String,
    pub files: Vec<ToReplace>,
    pub matches: usize,
    pub stopped: Option<Stopped>,
}

#[derive(Debug, Default)]
pub struct Replaced {
    pub matches: usize,
    pub in_tabs: Vec<String>,
    pub written: Vec<String>,
    pub changed_meanwhile: Vec<String>,
    pub failed: Vec<Error>,
}

fn written_anew(file: &ToReplace, words: &Words, with: &str) -> Result<Option<usize>> {
    let text = text_of(&file.path)?;

    if *text != *file.searched {
        return Ok(None);
    }

    let Some((replaced, matches)) = words.replaced_in(&text, with) else {
        return Ok(Some(0));
    };

    refuses_what_wants_a_lock(&file.path)?;
    write_whole(&file.path, &[replaced.as_bytes()]).map_err(|source| Error::SavingAScript {
        path: file.path.clone(),
        source,
    })?;

    Ok(Some(matches))
}

impl Replacing {
    pub fn does(&self, scripts: &mut Scripts, now: f64) -> Replaced {
        let mut done = Replaced::default();

        for file in &self.files {
            if pack_of(&file.path).is_some() {
                continue;
            }

            if let Some(tab) = scripts.tabs.iter_mut().find(|tab| tab.path == file.path) {
                let matches = tab.replaces_all(&self.words, &self.with, now);

                if matches > 0 {
                    done.matches += matches;
                    done.in_tabs.push(file.named.clone());
                }

                continue;
            }

            match written_anew(file, &self.words, &self.with) {
                Ok(Some(0)) => {}

                Ok(Some(matches)) => {
                    done.matches += matches;
                    done.written.push(file.named.clone());
                }

                Ok(None) => done.changed_meanwhile.push(file.named.clone()),
                Err(error) => done.failed.push(error),
            }
        }

        scripts.times_rewritten += 1;

        done
    }
}

#[cfg(test)]
mod tests;
