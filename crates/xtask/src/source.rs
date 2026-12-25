#[cfg(test)]
mod tests;

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use crate::{Error, Result};

const LINE: &str = "//";
const BLOCK_OPEN: &str = "/*";
const BLOCK_CLOSE: &str = "*/";
const SHEBANG: &str = "#!";
const RAW_PREFIXES: [&str; 3] = ["br", "cr", "r"];
const SHELL_WORD_BREAKS: [char; 5] = [';', '&', '|', '(', ')'];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tongue {
    Rust,
    Slang,
    Toml,
    Shell,
    Yaml,
}

impl Tongue {
    pub fn of(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()? {
            "rs" => Some(Self::Rust),
            "slang" => Some(Self::Slang),
            "toml" => Some(Self::Toml),
            "sh" => Some(Self::Shell),
            "yml" | "yaml" => Some(Self::Yaml),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    pub line: usize,
    pub text: String,
}

pub fn comments_of(source: &str, tongue: Tongue) -> Vec<Comment> {
    match tongue {
        Tongue::Rust => {
            if !source.contains(LINE) && !source.contains(BLOCK_OPEN) {
                return Vec::new();
            }

            slashed(source, Slashed::RUST)
        }

        Tongue::Slang => {
            if !source.contains(LINE) && !source.contains(BLOCK_OPEN) {
                return Vec::new();
            }

            slashed(source, Slashed::SLANG)
        }

        Tongue::Toml => {
            if !source.contains('#') {
                return Vec::new();
            }

            hashed(source, Hashed::TOML)
        }

        Tongue::Shell => {
            if !source.contains('#') {
                return Vec::new();
            }

            hashed(source, Hashed::SHELL)
        }

        Tongue::Yaml => {
            if !source.contains('#') {
                return Vec::new();
            }

            hashed(source, Hashed::YAML)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token {
    Word(String),
    Text(String),
    Mark(char),
}

pub fn tokens_of(source: &str) -> Vec<Token> {
    let dialect = Slashed::RUST;
    let mut reader = Reader::new(source);
    let mut found = Vec::new();

    while let Some(letter) = reader.ahead(0) {
        if reader.begins(LINE) {
            reader.rest_of_line();
        } else if reader.begins(BLOCK_OPEN) {
            reader.block(dialect.blocks_nest);
        } else if letter == '"' {
            reader.step();

            let opened = reader.at;

            reader.quoted('"', true, false);

            found.push(Token::Text(unescaped(&reader.between(opened, 1))));
        } else if letter == '\'' {
            reader.character_or_lifetime();
        } else if let Some((prefix, hashes)) = reader.raw_opening() {
            let opened = reader.at + prefix + hashes + 1;

            reader.raw(prefix, hashes);

            found.push(Token::Text(reader.between(opened, hashes + 1)));
        } else if continues_a_word(letter) {
            let opened = reader.at;

            reader.word(false);

            found.push(Token::Word(reader.between(opened, 0)));
        } else {
            reader.step();

            if !letter.is_whitespace() {
                found.push(Token::Mark(letter));
            }
        }
    }

    found
}

pub fn files_under(roots: &[PathBuf], skipped: &[&str]) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();

    for root in roots {
        gathered(root, skipped, &mut found)?;
    }

    found.sort();
    Ok(found)
}

pub fn comments_in(roots: &[PathBuf], skipped: &[&str]) -> Result<BTreeMap<PathBuf, Vec<Comment>>> {
    let mut found = BTreeMap::new();

    for path in files_under(roots, skipped)? {
        let Some(tongue) = Tongue::of(&path) else {
            continue;
        };

        let comments = comments_of(&read(&path)?, tongue);

        if !comments.is_empty() {
            found.insert(path, comments);
        }
    }

    Ok(found)
}

pub fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_path_buf(),
        source,
    })
}

fn gathered(path: &Path, skipped: &[&str], found: &mut Vec<PathBuf>) -> Result<()> {
    let read_error = |source| Error::Read {
        path: path.to_path_buf(),
        source,
    };

    let kind = fs::symlink_metadata(path).map_err(read_error)?.file_type();

    if kind.is_file() {
        found.push(path.to_path_buf());
    }

    if !kind.is_dir() {
        return Ok(());
    }

    for entry in fs::read_dir(path).map_err(read_error)? {
        let entry = entry.map_err(read_error)?;

        if skipped.iter().any(|name| entry.file_name() == *name) {
            continue;
        }

        gathered(&entry.path(), skipped, found)?;
    }

    Ok(())
}

#[derive(Clone, Copy)]
struct Slashed {
    blocks_nest: bool,
    raw_strings: bool,
}

impl Slashed {
    const RUST: Self = Self {
        blocks_nest: true,
        raw_strings: true,
    };
    const SLANG: Self = Self {
        blocks_nest: false,
        raw_strings: false,
    };
}

#[derive(Clone, Copy)]
struct Hashed {
    only_opening_a_word: bool,
    word_breaks: &'static [char],
    triple_quotes: bool,
    quotes_only_opening_a_word: bool,
    strings_end_with_their_line: bool,
    backslash_escapes_outside_strings: bool,
    shebang: bool,
}

impl Hashed {
    const TOML: Self = Self {
        only_opening_a_word: false,
        word_breaks: &[],
        triple_quotes: true,
        quotes_only_opening_a_word: false,
        strings_end_with_their_line: true,
        backslash_escapes_outside_strings: false,
        shebang: false,
    };
    const SHELL: Self = Self {
        only_opening_a_word: true,
        word_breaks: &SHELL_WORD_BREAKS,
        triple_quotes: false,
        quotes_only_opening_a_word: false,
        strings_end_with_their_line: false,
        backslash_escapes_outside_strings: true,
        shebang: true,
    };
    const YAML: Self = Self {
        only_opening_a_word: true,
        word_breaks: &[],
        triple_quotes: false,
        quotes_only_opening_a_word: true,
        strings_end_with_their_line: false,
        backslash_escapes_outside_strings: false,
        shebang: false,
    };

    fn marks_a_comment(self, before: Option<char>) -> bool {
        !self.only_opening_a_word
            || before
                .is_none_or(|letter| letter.is_whitespace() || self.word_breaks.contains(&letter))
    }

    fn opens_a_string(self, before: Option<char>) -> bool {
        !self.quotes_only_opening_a_word || before.is_none_or(|letter| !letter.is_alphanumeric())
    }
}

struct Reader<'a> {
    source: &'a str,
    at: usize,
    line: usize,
}

impl<'a> Reader<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            at: 0,
            line: 1,
        }
    }

    fn rest(&self) -> &'a str {
        &self.source[self.at..]
    }

    fn ahead(&self, by: usize) -> Option<char> {
        let rest = self.rest();

        if by == 0 {
            let first = *rest.as_bytes().first()?;

            if first.is_ascii() {
                return Some(first as char);
            }

            return rest.chars().next();
        }

        rest.chars().nth(by)
    }

    fn behind(&self) -> Option<char> {
        self.source[..self.at].chars().next_back()
    }

    fn between(&self, opened: usize, closing: usize) -> String {
        let end = self.at.min(self.source.len()).saturating_sub(closing);

        self.source.get(opened..end).unwrap_or_default().to_owned()
    }

    fn begins(&self, word: &str) -> bool {
        self.rest().starts_with(word)
    }

    fn step(&mut self) -> Option<char> {
        let letter = self.ahead(0)?;

        self.at += letter.len_utf8();

        if letter == '\n' {
            self.line += 1;
        }

        Some(letter)
    }

    fn skip(&mut self, count: usize) {
        for _ in 0..count {
            self.step();
        }
    }

    fn rest_of_line(&mut self) -> Comment {
        let line = self.line;
        let opened = self.at;
        let rest = self.rest();
        let len = rest.find('\n').unwrap_or(rest.len());

        self.at += len;

        Comment {
            line,
            text: self.source[opened..self.at].trim().to_owned(),
        }
    }

    fn block(&mut self, nests: bool) -> Comment {
        let line = self.line;
        let mut text = String::new();
        let mut depth = 0_usize;

        loop {
            if self.begins(BLOCK_OPEN) && (nests || depth == 0) {
                depth += 1;
                text.push_str(BLOCK_OPEN);
                self.skip(BLOCK_OPEN.len());
            } else if self.begins(BLOCK_CLOSE) {
                depth -= 1;
                text.push_str(BLOCK_CLOSE);
                self.skip(BLOCK_CLOSE.len());

                if depth == 0 {
                    break;
                }
            } else if let Some(letter) = self.step() {
                text.push(letter);
            } else {
                break;
            }
        }

        Comment {
            line,
            text: text.lines().next().unwrap_or_default().trim().to_owned(),
        }
    }

    fn quoted(&mut self, close: char, escapes: bool, ends_with_its_line: bool) {
        while let Some(letter) = self.ahead(0) {
            if letter == '\n' && ends_with_its_line {
                break;
            }

            if letter == '\\' && escapes {
                self.skip(2);
                continue;
            }

            self.step();

            if letter == close {
                break;
            }
        }
    }

    fn tripled(&mut self, quote: char, escapes: bool) {
        let fence = String::from_iter([quote; 3]);

        self.skip(fence.len());

        while self.ahead(0).is_some() && !self.begins(&fence) {
            if self.ahead(0) == Some('\\') && escapes {
                self.skip(2);
            } else {
                self.step();
            }
        }

        self.skip(fence.len());
    }

    fn character_or_lifetime(&mut self) {
        match (self.ahead(1), self.ahead(2)) {
            (Some('\\'), _) => {
                self.step();
                self.quoted('\'', true, true);
            }

            (Some(inner), Some('\'')) if inner != '\'' => self.skip(3),

            _ => {
                self.step();
            }
        }
    }

    fn raw_opening(&self) -> Option<(usize, usize)> {
        let bytes = self.rest().as_bytes();
        let first = *bytes.first()?;

        if first != b'r' && first != b'b' && first != b'c' {
            return None;
        }

        let prefix = RAW_PREFIXES
            .into_iter()
            .find(|prefix| self.begins(prefix))?
            .len();
        let hashes = bytes[prefix..]
            .iter()
            .take_while(|byte| **byte == b'#')
            .count();

        (bytes.get(prefix + hashes) == Some(&b'"')).then_some((prefix, hashes))
    }

    fn raw(&mut self, prefix: usize, hashes: usize) {
        let close: String = std::iter::once('"')
            .chain(std::iter::repeat_n('#', hashes))
            .collect();

        self.skip(prefix + hashes + 1);

        while self.ahead(0).is_some() && !self.begins(&close) {
            self.step();
        }

        self.skip(close.len());
    }

    fn word(&mut self, raw_strings: bool) {
        if raw_strings && let Some((prefix, hashes)) = self.raw_opening() {
            self.raw(prefix, hashes);
            return;
        }

        while self.ahead(0).is_some_and(continues_a_word) {
            self.step();
        }
    }
}

fn unescaped(text: &str) -> String {
    let mut letters = text.chars();
    let mut plain = String::new();

    while let Some(letter) = letters.next() {
        match letter {
            '\\' => match letters.next() {
                Some(escaped @ ('\\' | '"' | '\'')) => plain.push(escaped),
                Some(other) => plain.extend([letter, other]),
                None => plain.push(letter),
            },

            _ => plain.push(letter),
        }
    }

    plain
}

fn continues_a_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

fn slashed(source: &str, dialect: Slashed) -> Vec<Comment> {
    let mut reader = Reader::new(source);
    let mut found = Vec::new();

    while let Some(letter) = reader.ahead(0) {
        if reader.begins(LINE) {
            found.push(reader.rest_of_line());
        } else if reader.begins(BLOCK_OPEN) {
            found.push(reader.block(dialect.blocks_nest));
        } else if letter == '"' {
            reader.step();
            reader.quoted('"', true, false);
        } else if letter == '\'' {
            reader.character_or_lifetime();
        } else if continues_a_word(letter) {
            reader.word(dialect.raw_strings);
        } else {
            reader.step();
        }
    }

    found
}

fn hashed(source: &str, dialect: Hashed) -> Vec<Comment> {
    let mut reader = Reader::new(source);
    let mut found = Vec::new();

    if dialect.shebang && reader.begins(SHEBANG) {
        reader.rest_of_line();
    }

    while let Some(letter) = reader.ahead(0) {
        let before = reader.behind();

        match letter {
            '#' if dialect.marks_a_comment(before) => found.push(reader.rest_of_line()),
            '\\' if dialect.backslash_escapes_outside_strings => reader.skip(2),

            '"' | '\'' if dialect.opens_a_string(before) => {
                let escapes = letter == '"';

                if dialect.triple_quotes
                    && reader.ahead(1) == Some(letter)
                    && reader.ahead(2) == Some(letter)
                {
                    reader.tripled(letter, escapes);
                } else {
                    reader.step();
                    reader.quoted(letter, escapes, dialect.strings_end_with_their_line);
                }
            }

            _ => {
                reader.step();
            }
        }
    }

    found
}
