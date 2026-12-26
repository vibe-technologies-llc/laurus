use std::{collections::BTreeSet, path::Path};

use laurus_core::is_named_as_a_model;
use laurus_script::{Quoted, Sort, Token, quoted_in, tokens_in, used_in, where_in};

use super::{FieldOfAFile, names_a_file};
use crate::uses::PLACES_OF_WORDS;

const A_LINE_ENDS_IN_A_TEXT: &str = "\\n";
const ESCAPES: char = '\\';
const EXTENSIONS: [&str; 23] = [
    "toml", "rhai", "ogg", "opus", "wav", "flac", "mp3", "png", "jpg", "jpeg", "webp", "ktx2",
    "dds", "ttf", "otf", "webm", "mkv", "exr", "hdr", "cube", "ies", "aseprite", "ase",
];
const END_A_VALUE: [&str; 5] = [";", ",", ")", "]", "}"];
const OPEN: [&str; 4] = ["(", "[", "{", "#{"];
const CLOSE: [&str; 3] = [")", "]", "}"];
const DEFINES: &str = "fn";
const JOINS: [&str; 3] = ["+", "+=", "${"];
const WRITES: [&str; 2] = ["=", "+="];
const BENEATH: char = '.';
const QUOTES: [char; 2] = ['"', '`'];
const REACHES_INTO: [&str; 2] = [".", "?."];

const READS_A_TABLE: &str = "table_of";
const FINDS: &str = "find";
const MAKES: &str = "make";
const BRINGS: &str = "bring";
const NAMES: &str = "also_known_as";

pub const VERBS_OF_FILES: [&str; 5] = ["play", "bring", "go_to", "make_ready", READS_A_TABLE];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    ToBeThere,
    AsAnyText,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InAScript {
    pub text: String,
    pub line: usize,
    pub how: How,
}

#[derive(Debug, Default)]
pub struct EntitiesInAScript {
    pub sought: Vec<(String, usize)>,
    pub made: Vec<String>,
    pub brought: Vec<String>,
    pub are_made_unforeseen: bool,
}

enum Given<'a> {
    Nothing,
    Literal(&'a str),
    WorkedOut,
}

struct Reading<'a> {
    source: &'a str,
    tokens: Vec<Token>,
}

pub fn looks_like_a_file(text: &str) -> bool {
    let is_plain = text
        .chars()
        .all(|letter| !letter.is_whitespace() && !letter.is_control() && letter != ESCAPES);

    let Some((stem, extension)) = text.rsplit_once('.') else {
        return false;
    };

    is_plain
        && !stem.is_empty()
        && !stem.ends_with('/')
        && (is_named_as_a_model(Path::new(text))
            || EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()))
}

pub(super) fn lines_of(text: &str) -> Vec<String> {
    text.replace(A_LINE_ENDS_IN_A_TEXT, "\n")
        .lines()
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect()
}

impl Reading<'_> {
    fn said(&self, at: usize) -> &str {
        self.tokens
            .get(at)
            .map_or("", |token| &self.source[token.span.clone()])
    }

    fn before(&self, at: usize, by: usize) -> &str {
        at.checked_sub(by).map_or("", |at| self.said(at))
    }

    fn opened_around(&self, at: usize) -> Option<usize> {
        let mut deep = 0_usize;

        (0..at).rev().find(|token| {
            let said = self.said(*token);

            if CLOSE.contains(&said) {
                deep += 1;
            } else if OPEN.contains(&said) {
                if deep == 0 {
                    return true;
                }

                deep -= 1;
            }

            false
        })
    }

    fn part_a_table_is_of(&self, at: usize) -> Option<&str> {
        let opened = self.opened_around(at)?;
        let before = if self.before(opened, 1) == "#" {
            opened - 1
        } else {
            opened
        };

        (self.before(before, 1) == ":").then(|| self.before(before, 2))
    }

    fn field_set_to(&self, at: usize) -> Option<FieldOfAFile> {
        let field = self.before(at, 2);

        match self.before(at, 1) {
            "=" if REACHES_INTO.contains(&self.before(at, 3)) => {
                names_a_file(self.before(at, 4), field)
            }

            ":" => names_a_file(self.part_a_table_is_of(at - 2)?, field),
            _ => None,
        }
    }

    fn defines(&self, name: &str) -> bool {
        (1..self.tokens.len()).any(|at| self.said(at) == name && self.before(at, 1) == DEFINES)
    }

    fn is_asked_of_a_verb(&self, at: usize) -> bool {
        let verb = self.before(at, 2);

        self.before(at, 1) == "("
            && VERBS_OF_FILES.contains(&verb)
            && !REACHES_INTO.contains(&self.before(at, 3))
            && !self.defines(verb)
    }

    fn literal_at(&self, at: usize) -> Option<&str> {
        self.said(at).strip_prefix('"')?.strip_suffix('"')
    }

    fn first_given_to(&self, call: usize) -> Given<'_> {
        if self.said(call + 2) == ")" {
            return Given::Nothing;
        }

        match self.literal_at(call + 2) {
            Some(literal) if matches!(self.said(call + 3), ")" | ",") => Given::Literal(literal),
            _ => Given::WorkedOut,
        }
    }

    fn names_given_to(&self, call: usize) -> impl Iterator<Item = &str> {
        (call + 2..self.tokens.len())
            .take_while(|at| self.said(*at) != ")")
            .filter_map(|at| self.literal_at(at))
    }

    fn certainly_named(&self, at: usize) -> Vec<InAScript> {
        let is_whole = END_A_VALUE.contains(&self.said(at + 1)) || at + 1 == self.tokens.len();
        let quoted = self
            .said(at)
            .strip_prefix('"')
            .and_then(|text| text.strip_suffix('"'))
            .filter(|_| is_whole);

        let Some(quoted) = quoted else {
            return Vec::new();
        };

        let line = where_in(self.source, self.tokens[at].span.start).line;
        let held = lines_of(quoted);

        let files = if let Some(field) = self.field_set_to(at) {
            field.files_in(&held.join("\n"))
        } else if self.is_asked_of_a_verb(at) {
            held
        } else {
            Vec::new()
        };

        files
            .into_iter()
            .map(|text| InAScript {
                text,
                line,
                how: How::ToBeThere,
            })
            .collect()
    }
}

impl<'a> Reading<'a> {
    fn of(source: &'a str) -> Self {
        let tokens = tokens_in(source)
            .into_iter()
            .filter(|token| token.sort != Sort::Remark)
            .collect();

        Self { source, tokens }
    }

    fn texts(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.tokens.len()).filter(|at| self.tokens[*at].sort == Sort::Text)
    }
}

pub fn entities_in_a_script(source: &str) -> EntitiesInAScript {
    let reading = Reading::of(source);
    let mut told = EntitiesInAScript::default();

    for at in 0..reading.tokens.len() {
        let verb = reading.said(at);

        if !matches!(verb, FINDS | MAKES | BRINGS | NAMES)
            || reading.said(at + 1) != "("
            || reading.before(at, 1) == DEFINES
            || reading.defines(verb)
        {
            continue;
        }

        if verb == NAMES {
            told.made
                .extend(reading.names_given_to(at).map(str::to_owned));

            continue;
        }

        let is_called_on_something = REACHES_INTO.contains(&reading.before(at, 1));

        match (verb, reading.first_given_to(at)) {
            (MAKES | BRINGS, _) if is_called_on_something => told.are_made_unforeseen = true,
            _ if is_called_on_something => {}

            (FINDS, Given::Literal(id)) => {
                let line = where_in(source, reading.tokens[at + 2].span.start).line;

                told.sought.push((id.to_owned(), line));
            }

            (MAKES, Given::Literal(id)) => told.made.push(id.to_owned()),
            (BRINGS, Given::Literal(file)) => told.brought.push(file.to_owned()),
            (MAKES | BRINGS, Given::WorkedOut) => told.are_made_unforeseen = true,
            _ => {}
        }
    }

    told
}

pub fn tables_named_in(source: &str) -> Vec<String> {
    let reading = Reading::of(source);

    reading
        .texts()
        .filter(|at| reading.before(*at, 2) == READS_A_TABLE && reading.is_asked_of_a_verb(*at))
        .flat_map(|at| reading.certainly_named(at))
        .map(|named| named.text)
        .collect()
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct TextsOfAScript {
    pub whole: Vec<String>,
    pub beginnings: Vec<String>,
}

fn within_its_quotes(said: &str) -> Option<&str> {
    let inside = said.strip_prefix(QUOTES)?;

    Some(inside.strip_suffix(QUOTES).unwrap_or(inside))
}

pub fn texts_of_a_script(source: &str) -> TextsOfAScript {
    let reading = Reading::of(source);
    let whole = quoted_in(source)
        .into_iter()
        .flat_map(|quoted| lines_of(&quoted.text))
        .collect();
    let beginnings = reading
        .texts()
        .filter_map(|at| {
            let text = within_its_quotes(reading.said(at))?;
            let is_joined = JOINS.contains(&reading.said(at + 1));
            let is_begun_by = lines_of(text).pop()?;

            (is_joined || is_begun_by.ends_with(BENEATH)).then_some(is_begun_by)
        })
        .collect();

    TextsOfAScript { whole, beginnings }
}

pub fn parts_a_script_writes_the_words_of(source: &str) -> BTreeSet<(&'static str, &'static str)> {
    let reading = Reading::of(source);

    (0..reading.tokens.len())
        .filter_map(|at| {
            let place = PLACES_OF_WORDS
                .iter()
                .find(|place| place.said_in == reading.said(at))?;
            let assigns = WRITES.contains(&reading.said(at + 1))
                && REACHES_INTO.contains(&reading.before(at, 1))
                && reading.before(at, 2) == place.part;
            let is_given =
                reading.said(at + 1) == ":" && reading.part_a_table_is_of(at) == Some(place.part);

            (assigns || is_given).then_some((place.part, place.said_in))
        })
        .collect()
}

pub fn named_in_a_script(source: &str) -> Vec<InAScript> {
    let reading = Reading::of(source);

    let used = used_in(source).into_iter().map(|used| InAScript {
        line: where_in(source, used.span.start).line,
        text: used.file,
        how: How::ToBeThere,
    });
    let certain = reading.texts().flat_map(|at| reading.certainly_named(at));
    let any = quoted_in(source)
        .into_iter()
        .flat_map(|Quoted { line, text }| {
            lines_of(&text).into_iter().map(move |text| InAScript {
                text,
                line,
                how: How::AsAnyText,
            })
        });

    used.chain(certain).chain(any).collect()
}
