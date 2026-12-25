use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};

use laurus_runtime::Roots;
use laurus_script::{Halts, where_it_halts};

use crate::scripts::{Scripts, marks::Mark, shelf::Held};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lacks {
    TheFile,
    AnythingThatRuns,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EveryMark {
    pub path: PathBuf,
    pub file: String,
    pub line: usize,
    pub says: String,
    pub only_if: Option<String>,
    pub lacks: Option<Lacks>,
}

#[derive(Default)]
pub struct Listing {
    pub each: Vec<EveryMark>,
    pub texts: BTreeMap<PathBuf, Option<Arc<Held>>>,
    of_the_texts: u64,
    named: BTreeMap<PathBuf, String>,
    made_of: Option<MadeOf>,
}

#[derive(PartialEq, Eq)]
struct MadeOf {
    marks: Vec<(PathBuf, Mark)>,
    named: Vec<String>,
    tabs: Vec<(u64, u64)>,
    texts: u64,
}

impl Listing {
    pub fn hears_of(&mut self, path: &Path, held: Option<Arc<Held>>) {
        self.of_the_texts += 1;
        self.texts.insert(path.to_owned(), held);
    }
}

fn read_in(text: &str, line: usize) -> (String, Option<Lacks>) {
    let says = text
        .split('\n')
        .nth(line.saturating_sub(1))
        .map(str::trim)
        .unwrap_or_default()
        .to_owned();
    let runs = match where_it_halts(text, line) {
        Halts::At(runs_at) => runs_at == line,
        Halts::NotRead => true,
        Halts::Nowhere => false,
    };

    (says, (!runs).then_some(Lacks::AnythingThatRuns))
}

impl Scripts {
    pub fn has_any_mark(&self) -> bool {
        !self.marks_of_those_closed.is_empty()
            || self.tabs.iter().any(|tab| !tab.marked().is_empty())
    }

    fn marks_as_they_stand(&self) -> Vec<(PathBuf, Mark)> {
        let open = self
            .tabs
            .iter()
            .flat_map(|tab| tab.marked().iter().map(|mark| (&tab.path, mark)));
        let closed = self
            .marks_of_those_closed
            .iter()
            .flat_map(|(path, marks)| marks.iter().map(move |mark| (path, mark)));

        open.chain(closed)
            .map(|(path, mark)| (path.clone(), mark.clone()))
            .collect()
    }

    fn file_of(&mut self, path: &Path, roots: Option<&Roots>) -> String {
        if let Some(named) = self.listing.named.get(path) {
            return named.clone();
        }

        match roots.and_then(|roots| roots.names_of(path).into_iter().next()) {
            Some(named) => {
                self.listing.named.insert(path.to_owned(), named.clone());

                named
            }

            None => path.display().to_string(),
        }
    }

    pub fn marked_and_closed(&self) -> BTreeSet<PathBuf> {
        self.marks_of_those_closed.keys().cloned().collect()
    }

    pub fn lists_every_mark(&mut self, roots: Option<&Roots>) {
        let marks = self.marks_as_they_stand();
        let named = marks
            .iter()
            .map(|(path, _)| self.file_of(path, roots))
            .collect();

        let made_of = MadeOf {
            named,
            marks,
            tabs: self.tabs.iter().map(|tab| tab.outlined()).collect(),
            texts: self.listing.of_the_texts,
        };

        if self.listing.made_of.as_ref() == Some(&made_of) {
            return;
        }

        let mut each: Vec<EveryMark> = made_of
            .marks
            .iter()
            .zip(&made_of.named)
            .map(|((path, mark), file)| {
                let tab = self.tabs.iter().find(|tab| tab.path == *path);
                let (says, lacks) = match (tab, self.listing.texts.get(path)) {
                    (Some(tab), _) => read_in(&tab.text, mark.line),
                    (None, Some(Some(held))) => read_in(&held.text, mark.line),
                    (None, Some(None)) => (String::new(), Some(Lacks::TheFile)),
                    (None, None) => (String::new(), None),
                };

                EveryMark {
                    path: path.clone(),
                    file: file.clone(),
                    line: mark.line,
                    says,
                    only_if: mark.only_if().map(str::to_owned),
                    lacks,
                }
            })
            .collect();

        each.sort_by(|one, other| (&one.file, one.line).cmp(&(&other.file, other.line)));
        self.listing.each = each;
        self.listing.made_of = Some(made_of);
    }

    pub fn lets_go_of_a_mark(&mut self, path: &Path, line: usize) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.path == path) {
            tab.lets_go_of_the_mark_at(line);
        }

        if let Some(marks) = self.marks_of_those_closed.get_mut(path) {
            marks.retain(|mark| mark.line != line);

            if marks.is_empty() {
                self.marks_of_those_closed.remove(path);
            }
        }
    }

    pub fn lets_go_of_every_mark(&mut self) {
        for tab in &mut self.tabs {
            tab.lets_go_of_every_mark();
        }

        self.marks_of_those_closed.clear();
    }
}
