use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use super::{
    terms::{Term, Ty},
    tree::Span,
    words::Kind,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Says(String),
    Takes(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Taken {
    pub like: String,
    pub term: Term,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fragment {
    pub ty: Ty,
    pub takes: Vec<Taken>,
    pub lines: Vec<(String, Vec<Piece>)>,
    pub main: Vec<Piece>,
    pub helpers: BTreeSet<Rc<str>>,
    pub reads_properties: BTreeSet<Rc<str>>,
}

impl Fragment {
    pub fn new(ty: Ty) -> Self {
        Self {
            ty,
            takes: Vec::new(),
            lines: Vec::new(),
            main: Vec::new(),
            helpers: BTreeSet::new(),
            reads_properties: BTreeSet::new(),
        }
    }

    pub fn takes(&mut self, like: &str, term: &Term) -> usize {
        let known = self
            .takes
            .iter()
            .position(|taken| taken.like == like && taken.term == *term);

        known.unwrap_or_else(|| {
            self.takes.push(Taken {
                like: like.to_owned(),
                term: term.clone(),
            });
            self.takes.len() - 1
        })
    }

    pub fn moved(&self, piece: &Piece, into: &mut Self) -> Piece {
        match piece {
            Piece::Says(says) => Piece::Says(says.clone()),

            Piece::Takes(at) => {
                let taken = &self.takes[*at];

                Piece::Takes(into.takes(&taken.like, &taken.term))
            }
        }
    }

    pub fn brings(&self, into: &mut Self) {
        for (key, line) in &self.lines {
            if into.lines.iter().any(|(other, _)| other == key) {
                continue;
            }

            let line = line.iter().map(|piece| self.moved(piece, into)).collect();

            into.lines.push((key.clone(), line));
        }

        into.helpers.extend(self.helpers.iter().cloned());
        into.reads_properties
            .extend(self.reads_properties.iter().cloned());
    }

    pub fn says(&mut self, says: impl Into<String>) {
        self.main.push(Piece::Says(says.into()));
    }
}

pub fn dedented(says: &str) -> String {
    let indents: Vec<usize> = says
        .lines()
        .skip(1)
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .collect();
    let least = indents.into_iter().min().unwrap_or_default();

    says.lines()
        .enumerate()
        .map(|(nth, line)| {
            if nth == 0 {
                line.trim_start()
            } else {
                line.get(least..).unwrap_or_else(|| line.trim_start())
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub type Renames = BTreeMap<usize, (usize, Vec<Piece>)>;

pub fn spliced(page: &super::shelf::Page, span: Span, renames: &Renames) -> Vec<Piece> {
    let words = &page.words.each;
    let Some(first) = words.get(span.from).filter(|_| span.to > span.from) else {
        return Vec::new();
    };
    let mut pieces: Vec<Piece> = Vec::new();
    let mut said = String::new();
    let mut at = first.from;
    let mut word = span.from;

    let line_start = page.says[..first.from]
        .rfind('\n')
        .map_or(0, |found| found + 1);
    let indent = &page.says[line_start..first.from];

    if indent.chars().all(char::is_whitespace) {
        said.push_str(indent);
    }

    while word < span.to.min(words.len()) {
        if let Some((count, instead)) = renames.get(&word) {
            said.push_str(&page.says[at..words[word].from]);
            pieces.push(Piece::Says(std::mem::take(&mut said)));
            pieces.extend(instead.iter().cloned());

            at = words[word + count - 1].to;
            word += count;
        } else {
            said.push_str(&page.says[at..words[word].to]);
            at = words[word].to;
            word += 1;
        }
    }

    pieces.push(Piece::Says(said));
    pieces.retain(|piece| !matches!(piece, Piece::Says(says) if says.is_empty()));
    pieces
}

pub fn is_after_a_dot(page: &super::shelf::Page, word: usize) -> bool {
    word > 0 && page.said(word - 1) == "."
}

pub fn is_name(page: &super::shelf::Page, word: usize) -> bool {
    page.words
        .each
        .get(word)
        .is_some_and(|word| word.kind == Kind::Name)
}
