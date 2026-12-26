use std::collections::{BTreeMap, BTreeSet};

use laurus_core::Tag;
use laurus_scene::is_a_name;
use toml::{Table, Value};

use crate::emphasis::{Emphasis, Tint};

pub const MOST_COLOURS: usize = 16;
pub const DEEPEST_MARKS: usize = 8;

const OPENS: char = '<';
const CLOSES: char = '>';
const LITERALLY: &str = "<<";
const HEAVY: &str = "b";
const SLANTED: &str = "i";
const UNDERLINED: &str = "u";
const COLOURED: &str = "c";
const PARTS_OF_A_COLOUR: usize = 3;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Colours(BTreeMap<String, [f32; 3]>);

fn part_of_a_colour(value: &Value) -> Option<f32> {
    let part = match value {
        Value::Float(part) => *part,
        Value::Integer(part) => *part as f64,
        _ => return None,
    };

    (0.0..=1.0).contains(&part).then_some(part as f32)
}

fn colour_of(value: &Value) -> Option<[f32; 3]> {
    let parts: Vec<f32> = value
        .as_array()
        .filter(|parts| parts.len() == PARTS_OF_A_COLOUR)?
        .iter()
        .map(part_of_a_colour)
        .collect::<Option<_>>()?;

    parts.try_into().ok()
}

impl Colours {
    pub fn read(text: &str) -> Option<Self> {
        let table: Table = text.parse().ok()?;

        if table.len() > MOST_COLOURS {
            return None;
        }

        table
            .into_iter()
            .map(|(name, value)| {
                let colour = colour_of(&value).filter(|_| is_a_name(&name))?;

                Some((name, colour))
            })
            .collect::<Option<_>>()
            .map(Self)
    }

    pub fn named(&self, name: &str) -> Option<[f32; 3]> {
        self.0.get(name).copied()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Mark<'a> {
    tag: Tag<'a>,
    bytes: usize,
}

fn mark_at(text: &str) -> Option<Mark<'_>> {
    let inside = text.strip_prefix(OPENS)?;
    let (inside, _) = inside.split_once(CLOSES)?;
    let tag = Tag::read(inside);

    let takes_a_name = tag.name == COLOURED && !tag.closes;
    let is_a_mark = matches!(tag.name, HEAVY | SLANTED | UNDERLINED | COLOURED)
        && (takes_a_name == !tag.argument.is_empty())
        && !tag.argument.contains(OPENS);

    is_a_mark.then(|| Mark {
        tag,
        bytes: inside.len() + OPENS.len_utf8() + CLOSES.len_utf8(),
    })
}

fn split_at_marks(text: &str) -> Vec<(bool, &str)> {
    let mut pieces = Vec::new();
    let mut plain_from = 0;
    let mut at = 0;

    while let Some(found) = text[at..].find(OPENS) {
        let starts = at + found;
        let rest = &text[starts..];

        let bytes = if rest.starts_with(LITERALLY) {
            Some(LITERALLY.len())
        } else {
            mark_at(rest).map(|mark| mark.bytes)
        };
        let Some(bytes) = bytes else {
            at = starts + OPENS.len_utf8();

            continue;
        };

        if starts > plain_from {
            pieces.push((false, &text[plain_from..starts]));
        }

        pieces.push((true, &text[starts..starts + bytes]));
        at = starts + bytes;
        plain_from = at;
    }

    if plain_from < text.len() {
        pieces.push((false, &text[plain_from..]));
    }

    pieces
}

pub fn but_for_marks(text: &str, changed: impl Fn(&str) -> String) -> String {
    split_at_marks(text)
        .into_iter()
        .map(|(is_a_mark, piece)| {
            if is_a_mark {
                piece.to_owned()
            } else {
                changed(piece)
            }
        })
        .collect()
}

pub fn said_but_for_marks(text: &str) -> String {
    split_at_marks(text)
        .into_iter()
        .filter_map(|(is_a_mark, piece)| match is_a_mark {
            false => Some(piece),
            true => (piece == LITERALLY).then_some(&LITERALLY[..OPENS.len_utf8()]),
        })
        .collect()
}

pub fn letters_but_for_marks(text: &str) -> usize {
    split_at_marks(text)
        .into_iter()
        .filter(|(is_a_mark, _)| !is_a_mark)
        .map(|(_, piece)| piece.chars().count())
        .sum()
}

pub fn marks_in(text: &str) -> BTreeSet<String> {
    split_at_marks(text)
        .into_iter()
        .filter(|(is_a_mark, piece)| *is_a_mark && *piece != LITERALLY)
        .map(|(_, piece)| piece.to_owned())
        .collect()
}

#[derive(Clone, Copy, Debug)]
pub enum Named<'c> {
    These(&'c Colours),
    Unknown,
}

#[derive(Debug)]
pub struct Marking<'c> {
    colours: Named<'c>,
    open: Vec<(String, Emphasis)>,
    style: Emphasis,
    pub wrong: BTreeSet<String>,
}

fn as_it_is_written(rest: &str) -> &str {
    rest.split_once(CLOSES)
        .map(|(inside, _)| &rest[..inside.len() + CLOSES.len_utf8()])
        .filter(|written| !written[OPENS.len_utf8()..].contains(OPENS))
        .unwrap_or_else(|| &rest[..OPENS.len_utf8()])
}

impl<'c> Marking<'c> {
    pub const fn over(colours: Named<'c>) -> Self {
        Self {
            colours,
            open: Vec::new(),
            style: Emphasis::PLAIN,
            wrong: BTreeSet::new(),
        }
    }

    fn opens(&mut self, tag: Tag<'_>) -> bool {
        if self.open.len() >= DEEPEST_MARKS {
            return false;
        }

        let before = self.style;

        match tag.name {
            HEAVY => self.style.is_heavy = true,
            SLANTED => self.style.leans = true,
            UNDERLINED => self.style.is_underlined = true,

            _ => match self.colours {
                Named::Unknown => {}
                Named::These(colours) => match colours.named(tag.argument) {
                    Some(colour) => self.style.colour = Some(Tint::of(colour)),
                    None => return false,
                },
            },
        }

        self.open.push((tag.name.to_owned(), before));

        true
    }

    fn closes(&mut self, tag: Tag<'_>) -> bool {
        let is_the_last = self.open.last().is_some_and(|(name, _)| name == tag.name);

        if is_the_last && let Some((_, before)) = self.open.pop() {
            self.style = before;
        }

        is_the_last
    }

    pub fn reads(&mut self, text: &str, mut writes: impl FnMut(&str, Emphasis)) {
        let mut plain_from = 0;
        let mut at = 0;

        while let Some(found) = text[at..].find(OPENS) {
            let starts = at + found;
            let rest = &text[starts..];

            if starts > plain_from {
                writes(&text[plain_from..starts], self.style);
                plain_from = starts;
            }

            if rest.starts_with(LITERALLY) {
                writes(&rest[..OPENS.len_utf8()], self.style);
                at = starts + LITERALLY.len();
                plain_from = at;

                continue;
            }

            let taken = mark_at(rest).and_then(|mark| {
                let is_taken = if mark.tag.closes {
                    self.closes(mark.tag)
                } else {
                    self.opens(mark.tag)
                };

                is_taken.then_some(mark.bytes)
            });

            if let Some(bytes) = taken {
                at = starts + bytes;
                plain_from = at;
            } else {
                self.wrong.insert(as_it_is_written(rest).to_owned());
                at = starts + OPENS.len_utf8();
            }
        }

        if plain_from < text.len() {
            writes(&text[plain_from..], self.style);
        }
    }
}

pub fn marks_not_understood(text: &str, colours: Named<'_>) -> BTreeSet<String> {
    let mut marking = Marking::over(colours);

    marking.reads(text, |_, _| {});

    marking.wrong
}

#[cfg(test)]
mod tests;
