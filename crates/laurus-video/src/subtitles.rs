use std::{iter::Peekable, time::Duration};

use crate::error::{Error, Result};

pub const MOST_BYTES_OF_SUBTITLES: usize = 1 << 20;
pub const MOST_CUES: usize = 1 << 14;
pub const MOST_LETTERS_OF_A_CUE: usize = 1 << 10;

const HEADER: &str = "WEBVTT";
const ARROW: &str = "-->";
const BYTE_ORDER_MARK: char = '\u{feff}';
const PASSED_OVER: [&str; 3] = ["NOTE", "STYLE", "REGION"];
const MOST_DIGITS_OF_THE_HOURS: usize = 6;
const DIGITS_OF_THE_THOUSANDTHS: usize = 3;
const SECONDS_A_MINUTE: u64 = 60;
const LONGEST_ENTITY: usize = 6;
const ENTITIES: [(&str, char); 8] = [
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("nbsp", '\u{a0}'),
    ("lrm", '\u{200e}'),
    ("rlm", '\u{200f}'),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub italic: bool,
    pub bold: bool,
    pub underlined: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub style: Style,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cue {
    pub from: Duration,
    pub to: Duration,
    pub spans: Vec<Span>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Subtitles {
    cues: Vec<Cue>,
    longest: Duration,
}

#[derive(Default)]
struct Styled {
    italic: u32,
    bold: u32,
    underlined: u32,
}

#[derive(Default)]
struct Spoken {
    spans: Vec<Span>,
    letters: usize,
    breaks: bool,
}

fn is_the_header(line: &str) -> bool {
    line.strip_prefix(HEADER)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\t']))
}

fn is_passed_over(line: &str) -> bool {
    PASSED_OVER.iter().any(|word| {
        line.strip_prefix(word)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\t']))
    })
}

fn lines_of(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = Some(text);

    std::iter::from_fn(move || {
        let text = rest?;

        match text.find(['\r', '\n']) {
            None => {
                rest = None;

                Some(text)
            }

            Some(at) => {
                let after = if text[at..].starts_with("\r\n") {
                    at + 2
                } else {
                    at + 1
                };

                rest = Some(&text[after..]);

                Some(&text[..at])
            }
        }
    })
}

fn number_of(digits: &str, most: usize) -> Option<u64> {
    if digits.is_empty() || digits.len() > most || !digits.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }

    Some(
        digits
            .bytes()
            .fold(0, |number, digit| number * 10 + u64::from(digit - b'0')),
    )
}

fn sixtieths_of(digits: &str) -> Option<u64> {
    (digits.len() == 2)
        .then(|| number_of(digits, 2))
        .flatten()
        .filter(|number| *number < SECONDS_A_MINUTE)
}

fn time_of(word: &str) -> Option<Duration> {
    let (whole, thousandths) = word.split_once('.')?;

    if thousandths.len() != DIGITS_OF_THE_THOUSANDTHS {
        return None;
    }

    let thousandths = number_of(thousandths, DIGITS_OF_THE_THOUSANDTHS)?;
    let mut parts = whole.rsplit(':');

    let seconds = sixtieths_of(parts.next()?)?;
    let minutes = sixtieths_of(parts.next()?)?;
    let hours = match parts.next() {
        Some(hours) => number_of(hours, MOST_DIGITS_OF_THE_HOURS)?,
        None => 0,
    };

    if parts.next().is_some() {
        return None;
    }

    let seconds = (hours * SECONDS_A_MINUTE + minutes) * SECONDS_A_MINUTE + seconds;

    Some(Duration::from_secs(seconds) + Duration::from_millis(thousandths))
}

fn timing_of(line: &str) -> Option<(Duration, Duration)> {
    let (from, to) = line.split_once(ARROW)?;
    let to = to
        .trim_start_matches([' ', '\t'])
        .split([' ', '\t'])
        .next()?;

    Some((time_of(from.trim_matches([' ', '\t']))?, time_of(to)?))
}

fn entity_at(text: &str) -> Option<(char, usize)> {
    let (end, _) = text
        .char_indices()
        .take(LONGEST_ENTITY + 1)
        .find(|(_, letter)| *letter == ';')?;
    let name = &text[..end];

    ENTITIES
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, letter)| (*letter, end + 1))
}

impl Styled {
    fn hears(&mut self, tag: &str) {
        let (closes, name) = match tag.strip_prefix('/') {
            Some(name) => (true, name),
            None => (false, tag),
        };
        let name = name.split(['.', ' ', '\t']).next().unwrap_or_default();

        let count = match name {
            "i" => &mut self.italic,
            "b" => &mut self.bold,
            "u" => &mut self.underlined,
            _ => return,
        };

        *count = if closes {
            count.saturating_sub(1)
        } else {
            count.saturating_add(1)
        };
    }

    const fn style(&self) -> Style {
        Style {
            italic: self.italic > 0,
            bold: self.bold > 0,
            underlined: self.underlined > 0,
        }
    }
}

impl Spoken {
    fn has_room(&self) -> bool {
        self.letters < MOST_LETTERS_OF_A_CUE
    }

    fn push(&mut self, letter: char, style: Style) {
        if letter.is_control() && letter != '\t' {
            return;
        }

        if self.breaks {
            if self.letters + 2 > MOST_LETTERS_OF_A_CUE {
                return;
            }

            self.breaks = false;
            self.written('\n', style);
        }

        self.written(letter, style);
    }

    fn written(&mut self, letter: char, style: Style) {
        if !self.has_room() {
            return;
        }

        self.letters += 1;

        match self.spans.last_mut() {
            Some(span) if span.style == style => span.text.push(letter),

            _ => self.spans.push(Span {
                text: letter.to_string(),
                style,
            }),
        }
    }

    fn breaks_the_line(&mut self) {
        self.breaks = self.letters > 0;
    }

    fn line(&mut self, line: &str, styled: &mut Styled) {
        let mut rest = line;

        while let Some(letter) = rest.chars().next() {
            match letter {
                '<' => {
                    let tag = &rest[1..];
                    let (inside, after) = tag.split_once('>').unwrap_or((tag, ""));

                    styled.hears(inside);
                    rest = after;
                }

                '&' => match entity_at(&rest[1..]) {
                    Some((meant, taken)) => {
                        self.push(meant, styled.style());
                        rest = &rest[1 + taken..];
                    }

                    None => {
                        self.push('&', styled.style());
                        rest = &rest[1..];
                    }
                },

                _ => {
                    self.push(letter, styled.style());
                    rest = &rest[letter.len_utf8()..];
                }
            }
        }
    }
}

fn spans_of<'a>(lines: impl Iterator<Item = &'a str>) -> Vec<Span> {
    let mut spoken = Spoken::default();
    let mut styled = Styled::default();

    for line in lines {
        let had = spoken.letters;

        spoken.line(line, &mut styled);

        if spoken.letters > had {
            spoken.breaks_the_line();
        }
    }

    spoken.spans
}

fn rest_of_the_block<'a>(lines: &mut Peekable<impl Iterator<Item = &'a str>>) {
    while lines.next_if(|line| !line.is_empty()).is_some() {}
}

impl Cue {
    pub fn plain(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }
}

impl Subtitles {
    pub fn read(text: &str) -> Result<Self> {
        if text.len() > MOST_BYTES_OF_SUBTITLES {
            return Err(Error::SubtitlesTooLong {
                bytes: text.len(),
                most: MOST_BYTES_OF_SUBTITLES,
            });
        }

        let text = text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(text);
        let mut lines = lines_of(text).peekable();

        if !lines.next().is_some_and(is_the_header) {
            return Err(Error::NotSubtitles);
        }

        while lines
            .next_if(|line| !line.is_empty() && !line.contains(ARROW))
            .is_some()
        {}

        let mut cues = Vec::new();

        loop {
            while lines.next_if(|line| line.is_empty()).is_some() {}

            let Some(first) = lines.next() else {
                break;
            };

            let timing = if first.contains(ARROW) {
                first
            } else if is_passed_over(first) {
                rest_of_the_block(&mut lines);

                continue;
            } else if let Some(second) = lines.next_if(|line| line.contains(ARROW)) {
                second
            } else {
                rest_of_the_block(&mut lines);

                continue;
            };
            let mut said = Vec::new();

            while let Some(line) = lines.next_if(|line| !line.is_empty() && !line.contains(ARROW)) {
                said.push(line);
            }

            let Some((from, to)) = timing_of(timing).filter(|(from, to)| from < to) else {
                continue;
            };

            if cues.len() == MOST_CUES {
                return Err(Error::TooManyCues { most: MOST_CUES });
            }

            cues.push(Cue {
                from,
                to,
                spans: spans_of(said.into_iter()),
            });
        }

        cues.sort_by_key(|cue| cue.from);

        let longest = cues
            .iter()
            .map(|cue| cue.to - cue.from)
            .max()
            .unwrap_or_default();

        Ok(Self { cues, longest })
    }

    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }

    pub fn at(&self, seconds: f64) -> Vec<&Cue> {
        let Some(now) = Duration::try_from_secs_f64(seconds).ok() else {
            return Vec::new();
        };
        let begun = self.cues.partition_point(|cue| cue.from <= now);

        let mut said: Vec<&Cue> = self.cues[..begun]
            .iter()
            .rev()
            .take_while(|cue| cue.from.saturating_add(self.longest) > now)
            .filter(|cue| cue.to > now)
            .collect();

        said.reverse();
        said
    }
}

#[cfg(test)]
mod tests;
