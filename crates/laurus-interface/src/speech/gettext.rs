mod plurals;

use std::{
    collections::BTreeSet,
    fmt::{self, Write as _},
    iter, result,
    str::Chars,
};

pub use self::plurals::{has_a_rule, told_to_tools};
use super::vocabulary::{MOST_BYTES_OF_ONE, MOST_KEYS};
use crate::error::{Error, Result};

pub const MOST_BYTES_OF_A_CATALOGUE: usize = 1 << 26;

const MOST_BYTES_OF_A_TEXT: usize = MOST_BYTES_OF_ONE * 2;
const MOST_BYTES_OF_A_HEAD: usize = 1 << 12;
const MOST_FORMS: usize = 6;
const MOST_NOTES: usize = 64;
const FUZZY: &str = "fuzzy";
const KEY: &str = "msgctxt";
const SAYS: &str = "msgid";
const OF_MANY: &str = "msgid_plural";
const TRANSLATED: &str = "msgstr";
const LAST_THAT_IS_PLAIN: u32 = 0x7f;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slip {
    NoKeyword,
    NotInQuotes,
    NoSuchEscape,
    OutOfOrder,
    NotTranslatedAnywhere,
    WithoutAKey,
    SaidTwice,
    TooLong,
    TooManyForms,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Worded {
    pub says: String,
    pub of_many: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub key: String,
    pub worded: Worded,
    pub worded_before: Option<Worded>,
    pub translated: Vec<String>,
    pub is_fuzzy: bool,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalogue {
    pub head: Vec<(String, String)>,
    pub notes: Vec<String>,
    pub entries: Vec<Entry>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Key,
    Says,
    OfMany,
    Translated,
}

#[derive(Default)]
struct Begun {
    key: Option<String>,
    says: Option<String>,
    of_many: Option<String>,
    before: Worded,
    has_words_before: bool,
    translated: Vec<String>,
    is_fuzzy: bool,
    notes: Vec<String>,
    last: Option<Part>,
}

#[derive(Default)]
struct Reads {
    catalogue: Catalogue,
    keys: BTreeSet<String>,
    begun: Begun,
    has_its_head: bool,
}

impl Slip {
    const fn said(self) -> &'static str {
        match self {
            Self::NoKeyword => {
                "begins with none of msgctxt, msgid, msgid_plural, msgstr, a quote and a #"
            }

            Self::NotInQuotes => "has a text that is not between quotes",
            Self::NoSuchEscape => "has a backslash that stands for no letter",
            Self::OutOfOrder => "stands where it cannot after what comes before it",
            Self::NotTranslatedAnywhere => "comes after an entry that has no msgstr",
            Self::WithoutAKey => "ends an entry without a msgctxt, which says the key it is for",
            Self::SaidTwice => "ends an entry whose key had one before",
            Self::TooLong => "has a text that is longer than any table of words takes",
            Self::TooManyForms => "has more forms than any language",
        }
    }
}

impl fmt::Display for Slip {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.said())
    }
}

fn numbered<'a>(letters: &mut Chars<'a>, radix: u32, most: usize) -> Option<char> {
    let ahead: &'a str = letters.as_str();
    let digits = ahead
        .chars()
        .take(most)
        .take_while(|letter| letter.is_digit(radix))
        .count();

    let number = u32::from_str_radix(&ahead[..digits], radix).ok()?;

    *letters = ahead[digits..].chars();

    char::from_u32(number).filter(|_| number <= LAST_THAT_IS_PLAIN)
}

fn unquoted(text: &str) -> result::Result<String, Slip> {
    let within = text
        .trim()
        .strip_prefix('"')
        .and_then(|text| text.strip_suffix('"'))
        .ok_or(Slip::NotInQuotes)?;

    let mut says = String::with_capacity(within.len());
    let mut letters = within.chars();

    loop {
        let before = letters.clone();
        let Some(letter) = letters.next() else {
            break;
        };

        if letter == '"' {
            return Err(Slip::NotInQuotes);
        }

        if letter != '\\' {
            says.push(letter);

            continue;
        }

        let mut digits = before;

        digits.next();

        let meant = match letters.next().ok_or(Slip::NotInQuotes)? {
            'n' => Some('\n'),
            't' => Some('\t'),
            'r' => Some('\r'),
            'a' => Some('\u{7}'),
            'b' => Some('\u{8}'),
            'f' => Some('\u{c}'),
            'v' => Some('\u{b}'),
            same @ ('"' | '\\') => Some(same),
            'x' => numbered(&mut letters, 16, 2),

            '0'..='7' => {
                let meant = numbered(&mut digits, 8, 3);

                letters = digits;

                meant
            }

            _ => None,
        };

        says.push(meant.ok_or(Slip::NoSuchEscape)?);
    }

    Ok(says)
}

fn keyword(line: &str) -> Option<(&str, &str)> {
    let ends = line.find(|letter: char| letter.is_whitespace() || letter == '"')?;

    Some(line.split_at(ends))
}

fn put(into: &mut String, more: &str) -> result::Result<(), Slip> {
    if into.len() + more.len() > MOST_BYTES_OF_A_TEXT {
        return Err(Slip::TooLong);
    }

    into.push_str(more);

    Ok(())
}

impl Begun {
    fn has_begun(&self) -> bool {
        self.key.is_some() || self.says.is_some()
    }

    fn goes_on(&mut self, more: &str) -> result::Result<(), Slip> {
        let into = match self.last {
            Some(Part::Key) => self.key.as_mut(),
            Some(Part::Says) => self.says.as_mut(),
            Some(Part::OfMany) => self.of_many.as_mut(),
            Some(Part::Translated) => self.translated.last_mut(),
            None => None,
        };

        put(into.ok_or(Slip::OutOfOrder)?, more)
    }

    fn begins(&mut self, part: Part, text: &str) -> result::Result<(), Slip> {
        let may_begin = match part {
            Part::Key => self.last.is_none(),
            Part::Says => matches!(self.last, None | Some(Part::Key)),
            Part::OfMany => self.last == Some(Part::Says),
            Part::Translated => self.says.is_some(),
        };

        if !may_begin {
            return Err(Slip::OutOfOrder);
        }

        match part {
            Part::Key => self.key = Some(String::new()),
            Part::Says => self.says = Some(String::new()),
            Part::OfMany => self.of_many = Some(String::new()),

            Part::Translated if self.translated.len() >= MOST_FORMS => {
                return Err(Slip::TooManyForms);
            }

            Part::Translated => self.translated.push(String::new()),
        }

        self.last = Some(part);
        self.goes_on(text)
    }

    fn translates(&mut self, form: &str, text: &str) -> result::Result<(), Slip> {
        let is_the_next = if form.is_empty() {
            self.translated.is_empty() && self.of_many.is_none()
        } else {
            self.of_many.is_some() && form == format!("[{}]", self.translated.len())
        };

        if !is_the_next {
            return Err(Slip::OutOfOrder);
        }

        self.begins(Part::Translated, text)
    }

    fn remarks(&mut self, remark: &str) {
        if let Some(flags) = remark.strip_prefix(',') {
            self.is_fuzzy |= flags.split(',').any(|flag| flag.trim() == FUZZY);
        } else if let Some(before) = remark.strip_prefix('|') {
            self.remembers(before.trim());
        } else if (remark.is_empty() || remark.starts_with(char::is_whitespace))
            && self.notes.len() < MOST_NOTES
        {
            self.notes.push(remark.trim_end().to_owned());
        }
    }

    fn remembers(&mut self, before: &str) {
        let (word, text) = keyword(before).unwrap_or(("", before));
        let Ok(text) = unquoted(text) else {
            return;
        };

        let into = match word {
            SAYS => &mut self.before.says,
            OF_MANY => self.before.of_many.insert(String::new()),
            "" => self
                .before
                .of_many
                .as_mut()
                .unwrap_or(&mut self.before.says),
            _ => return,
        };

        self.has_words_before |= put(into, &text).is_ok();
    }
}

fn head_of(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| line.split_once(':'))
        .map(|(name, says)| (name.trim().to_owned(), says.trim().to_owned()))
        .filter(|(name, _)| !name.is_empty())
        .collect()
}

impl Reads {
    fn ends_one(&mut self) -> result::Result<(), Slip> {
        let begun = std::mem::take(&mut self.begun);
        let Some(says) = begun.says else {
            return if begun.key.is_some() {
                Err(Slip::OutOfOrder)
            } else {
                Ok(())
            };
        };

        if begun.translated.is_empty() {
            return Err(Slip::NotTranslatedAnywhere);
        }

        let Some(key) = begun.key else {
            if !says.is_empty() {
                return Err(Slip::WithoutAKey);
            }

            if self.has_its_head {
                return Err(Slip::SaidTwice);
            }

            let head = begun.translated.concat();

            if head.len() > MOST_BYTES_OF_A_HEAD {
                return Err(Slip::TooLong);
            }

            self.has_its_head = true;
            self.catalogue.head = head_of(&head);
            self.catalogue.notes = begun.notes;

            return Ok(());
        };

        if !self.keys.insert(key.clone()) {
            return Err(Slip::SaidTwice);
        }

        self.catalogue.entries.push(Entry {
            key,
            worded: Worded {
                says,
                of_many: begun.of_many,
            },
            worded_before: begun.has_words_before.then_some(begun.before),
            translated: begun.translated,
            is_fuzzy: begun.is_fuzzy,
            notes: begun.notes,
        });

        Ok(())
    }

    fn takes(&mut self, line: &str) -> result::Result<(), Slip> {
        if line.is_empty() {
            return Ok(());
        }

        if let Some(remark) = line.strip_prefix('#') {
            if self.begun.has_begun() {
                self.ends_one()?;
            }

            self.begun.remarks(remark);

            return Ok(());
        }

        if line.starts_with('"') {
            return self.begun.goes_on(&unquoted(line)?);
        }

        let (word, text) = keyword(line).ok_or(Slip::NoKeyword)?;

        match word {
            KEY | SAYS if self.begun.says.is_some() => self.ends_one()?,
            _ => {}
        }

        let text = unquoted(text)?;

        match word {
            KEY => self.begun.begins(Part::Key, &text),
            SAYS => self.begun.begins(Part::Says, &text),
            OF_MANY => self.begun.begins(Part::OfMany, &text),

            _ => {
                let form = word.strip_prefix(TRANSLATED).ok_or(Slip::NoKeyword)?;

                self.begun.translates(form, &text)
            }
        }
    }
}

fn quoted(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);

    quoted.push('"');

    for letter in text.chars() {
        match letter {
            '\n' => quoted.push_str("\\n"),
            '\t' => quoted.push_str("\\t"),
            '\r' => quoted.push_str("\\r"),
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),

            letter if letter.is_ascii_control() => {
                write!(quoted, "\\{:03o}", u32::from(letter)).ok();
            }

            letter => quoted.push(letter),
        }
    }

    quoted.push('"');

    quoted
}

fn write_text(into: &mut String, word: &str, before: &str, text: &str) {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();

    if let [] | [_] = lines[..] {
        writeln!(into, "{before}{word} {}", quoted(text)).ok();

        return;
    }

    writeln!(into, "{before}{word} \"\"").ok();

    for line in lines {
        writeln!(into, "{before}{}", quoted(line)).ok();
    }
}

fn write_notes(into: &mut String, notes: &[String]) {
    for note in notes {
        writeln!(into, "#{note}").ok();
    }
}

impl Worded {
    fn written_into(&self, written: &mut String, before: &str) {
        write_text(written, SAYS, before, &self.says);

        if let Some(of_many) = &self.of_many {
            write_text(written, OF_MANY, before, of_many);
        }
    }
}

impl Entry {
    pub fn is_translated(&self) -> bool {
        self.translated.iter().any(|text| !text.is_empty())
    }

    fn written_into(&self, written: &mut String) {
        written.push('\n');
        write_notes(written, &self.notes);

        if self.is_fuzzy {
            writeln!(written, "#, {FUZZY}").ok();
        }

        if let Some(before) = &self.worded_before {
            before.written_into(written, "#| ");
        }

        write_text(written, KEY, "", &self.key);
        self.worded.written_into(written, "");

        for (at, text) in self.translated.iter().enumerate() {
            let word = if self.worded.of_many.is_some() {
                format!("{TRANSLATED}[{at}]")
            } else {
                TRANSLATED.to_owned()
            };

            write_text(written, &word, "", text);
        }
    }
}

impl Catalogue {
    pub fn read(text: &str) -> Result<Self> {
        let mut reads = Reads::default();
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);

        for (line, says) in (1..).zip(text.lines().chain(iter::once("#"))) {
            reads
                .takes(says.trim())
                .map_err(|slip| Error::NoCatalogue { line, slip })?;

            if reads.catalogue.entries.len() > MOST_KEYS {
                return Err(Error::TooManyKeys { most: MOST_KEYS });
            }
        }

        Ok(reads.catalogue)
    }

    pub fn written(&self) -> String {
        let mut written = String::new();
        let head: String = self
            .head
            .iter()
            .map(|(name, says)| format!("{name}: {says}\n"))
            .collect();

        write_notes(&mut written, &self.notes);
        written.push_str("msgid \"\"\nmsgstr \"\"\n");

        for line in head.split_inclusive('\n') {
            writeln!(written, "{}", quoted(line)).ok();
        }

        for entry in &self.entries {
            entry.written_into(&mut written);
        }

        written
    }
}

#[cfg(test)]
mod tests;
