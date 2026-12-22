use std::ops::Range;

use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

use crate::{
    faces::Shaped,
    parts::{Field, LEFT, MOST_TYPED, Words},
};

const OPACITY_OF_A_HINT: f32 = 0.45;
const A_SECRET: &str = "•";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caret {
    pub at: usize,
    pub from: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Composed {
    pub says: String,
    pub caret: Option<[usize; 2]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    pub words: Words,
    pub is_a_hint: bool,
    pub is_secret: bool,
    pub chosen: [f32; 3],
    composed: Option<[usize; 2]>,
    stops: Vec<Stop>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stop {
    said: usize,
    shown: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    said: usize,
    x: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    from: f32,
    places: Vec<Place>,
}

impl Caret {
    pub const fn standing(at: usize) -> Self {
        Self { at, from: at }
    }

    pub fn chosen(self) -> Range<usize> {
        self.at.min(self.from)..self.at.max(self.from)
    }

    pub const fn goes(self, to: usize, chooses: bool) -> Self {
        Self {
            at: to,
            from: if chooses { self.from } else { to },
        }
    }

    pub fn held_in(self, text: &str) -> Self {
        Self {
            at: held(text, self.at),
            from: held(text, self.from),
        }
    }
}

fn cursor(text: &str, at: usize) -> GraphemeCursor {
    GraphemeCursor::new(text.floor_char_boundary(at), text.len(), true)
}

fn held(text: &str, at: usize) -> usize {
    let mut cursor = cursor(text, at);

    match cursor.is_boundary(text, 0) {
        Ok(false) => before(text, at),
        _ => cursor.cur_cursor(),
    }
}

pub fn before(text: &str, at: usize) -> usize {
    cursor(text, at)
        .prev_boundary(text, 0)
        .ok()
        .flatten()
        .unwrap_or(0)
}

pub fn after(text: &str, at: usize) -> usize {
    cursor(text, at)
        .next_boundary(text, 0)
        .ok()
        .flatten()
        .unwrap_or(text.len())
}

fn is_a_word(piece: &str) -> bool {
    piece.chars().any(char::is_alphanumeric)
}

pub fn word_before(text: &str, at: usize) -> usize {
    text.split_word_bound_indices()
        .take_while(|(starts, _)| *starts < at)
        .filter(|(_, piece)| is_a_word(piece))
        .last()
        .map_or(0, |(starts, _)| starts)
}

pub fn word_after(text: &str, at: usize) -> usize {
    text.split_word_bound_indices()
        .filter(|(_, piece)| is_a_word(piece))
        .map(|(starts, piece)| starts + piece.len())
        .find(|ends| *ends > at)
        .unwrap_or(text.len())
}

pub fn word_at(text: &str, at: usize) -> Range<usize> {
    text.split_word_bound_indices()
        .map(|(starts, piece)| starts..starts + piece.len())
        .take_while(|piece| piece.start <= at)
        .last()
        .unwrap_or_default()
}

pub fn on_one_line(text: &str) -> String {
    let mut line = String::with_capacity(text.len());
    let mut before = None;

    for letter in text.chars().take(MOST_TYPED) {
        let ends_the_same_line = letter == '\n' && before == Some('\r');
        let is_a_break = matches!(letter, '\u{2028}' | '\u{2029}');

        before = Some(letter);

        if !letter.is_control() && !is_a_break {
            line.push(letter);
        } else if letter.is_whitespace() && !ends_the_same_line {
            line.push(' ');
        }
    }

    line
}

pub fn as_much_as_fits(text: &str, room: usize) -> &str {
    let mut letters = 0;
    let mut end = 0;

    for (starts, piece) in text.grapheme_indices(true) {
        letters += piece.chars().count();

        if letters > room {
            break;
        }

        end = starts + piece.len();
    }

    &text[..end]
}

pub fn put_in(text: &mut String, caret: Caret, says: &str, most: usize) -> Caret {
    let chosen = caret.held_in(text).chosen();
    let left = text.chars().count() - text[chosen.clone()].chars().count();
    let says = as_much_as_fits(says, most.saturating_sub(left));

    let ends = chosen.start + says.len();

    text.replace_range(chosen, says);

    let at = match held(text, ends) {
        held if held < ends => after(text, ends),
        held => held,
    };

    Caret::standing(at)
}

pub fn take_back(text: &mut String, caret: Caret, [before, after]: [usize; 2]) -> Caret {
    let caret = caret.held_in(text);
    let chosen = caret.chosen();

    let begins = text[..chosen.start]
        .char_indices()
        .rev()
        .take(before)
        .last()
        .map_or(chosen.start, |(at, _)| at);
    let ends = text[chosen.end..]
        .char_indices()
        .nth(after)
        .map_or(text.len(), |(at, _)| chosen.end + at);

    text.replace_range(chosen.end..ends, "");
    text.replace_range(begins..chosen.start, "");

    let gone = chosen.start - begins;

    Caret {
        at: caret.at - gone,
        from: caret.from - gone,
    }
    .held_in(text)
}

impl Composed {
    pub fn of(says: &str, caret: Option<[usize; 2]>) -> Option<Self> {
        let up_to = |at: usize| on_one_line(&says[..says.floor_char_boundary(at)]).len();
        let line = on_one_line(says);

        (!line.is_empty()).then(|| Self {
            caret: caret.map(|caret| caret.map(up_to)),
            says: line,
        })
    }

    fn caret_where(&self, is_secret: bool) -> Option<[usize; 2]> {
        let dots = |at: usize| self.says[..at].graphemes(true).count() * A_SECRET.len();

        self.caret
            .map(|caret| if is_secret { caret.map(dots) } else { caret })
    }
}

impl Written {
    pub fn of(field: &Field, words: Option<&Words>, composed: Option<(usize, &Composed)>) -> Self {
        let mut written = Self {
            words: words.cloned().unwrap_or_default(),
            is_a_hint: false,
            is_secret: field.is_secret,
            chosen: field.chosen,
            composed: None,
            stops: Vec::new(),
        };

        let says = std::mem::take(&mut written.words.says);

        written.words.wraps = false;
        LEFT.clone_into(&mut written.words.stands);

        let shown = &mut written.words.says;

        let as_shown = |piece: &str| {
            if field.is_secret {
                A_SECRET.to_owned()
            } else {
                on_one_line(piece)
            }
        };
        let pieces = says.grapheme_indices(true).chain([(says.len(), "")]);

        for (said, piece) in pieces {
            if let Some((_, composed)) = composed.filter(|(at, _)| *at == said) {
                let starts = shown.len();

                shown.extend(composed.says.graphemes(true).map(as_shown));
                written.composed = Some([starts, shown.len()]);
            }

            written.stops.push(Stop {
                said,
                shown: shown.len(),
            });

            if !piece.is_empty() {
                shown.push_str(&as_shown(piece));
            }
        }

        if shown.is_empty() {
            *shown = on_one_line(&field.hint);
            written.words.opacity *= OPACITY_OF_A_HINT;
            written.is_a_hint = true;
        }

        written
    }

    pub fn line(&self, shaped: &Shaped, from: f32) -> Line {
        let x_of = |stop: &Stop| {
            if self.is_a_hint {
                0.0
            } else {
                shaped.starts_at(&self.words.says, stop.shown)
            }
        };

        Line {
            from,
            places: self
                .stops
                .iter()
                .map(|stop| Place {
                    said: stop.said,
                    x: x_of(stop),
                })
                .collect(),
        }
    }

    pub fn wide(&self, shaped: &Shaped) -> f32 {
        if self.is_a_hint { 0.0 } else { shaped.size[0] }
    }

    pub fn letters_end(&self) -> usize {
        self.stops.last().map_or(0, |stop| stop.said)
    }

    fn shown_at(&self, said: usize) -> usize {
        let after = self.stops.partition_point(|stop| stop.said <= said);

        after
            .checked_sub(1)
            .and_then(|at| self.stops.get(at))
            .map_or(0, |stop| stop.shown)
    }

    pub fn lit(&self, shaped: &Shaped, caret: Caret) -> Vec<[f32; 2]> {
        let chosen = caret.chosen();

        shaped.spans(
            &self.words.says,
            self.shown_at(chosen.start)..self.shown_at(chosen.end),
        )
    }

    pub fn underlined(&self, shaped: &Shaped) -> Vec<[f32; 2]> {
        let [starts, ends] = self.composed.unwrap_or_default();

        shaped.spans(&self.words.says, starts..ends)
    }

    pub fn caret_of(&self, shaped: &Shaped, composed: &Composed) -> Option<(f32, Vec<[f32; 2]>)> {
        let [starts, ends] = self.composed?;
        let caret = composed.caret_where(self.is_secret)?;

        let [from, to] = caret.map(|at| (starts + at).min(ends));

        let lit = from.min(to)..from.max(to);

        Some((
            shaped.starts_at(&self.words.says, to),
            shaped.spans(&self.words.says, lit),
        ))
    }
}

impl Line {
    pub fn x_of(&self, said: usize) -> f32 {
        let after = self.places.partition_point(|place| place.said <= said);

        self.from
            + after
                .checked_sub(1)
                .and_then(|at| self.places.get(at))
                .map_or(0.0, |place| place.x)
    }

    pub fn nearest_to(&self, x: f32) -> usize {
        let far = |place: &&Place| (self.from + place.x - x).abs();

        self.places
            .iter()
            .min_by(|one, other| far(one).total_cmp(&far(other)))
            .map_or(0, |place| place.said)
    }

    pub fn letter_under(&self, x: f32) -> usize {
        let under = self.places.windows(2).find(|ends| {
            let [one, other] = [ends[0].x, ends[1].x].map(|place| self.from + place);

            (one.min(other)..one.max(other)).contains(&x)
        });

        under.map_or_else(|| self.nearest_to(x), |ends| ends[0].said)
    }

    fn across(&self) -> Vec<Place> {
        let mut across = self.places.clone();

        across.sort_by(|one, other| one.x.total_cmp(&other.x).then(one.said.cmp(&other.said)));

        across
    }

    pub fn left_of(&self, said: usize) -> usize {
        self.across()
            .iter()
            .take_while(|place| place.said != said)
            .last()
            .map_or(said, |place| place.said)
    }

    pub fn right_of(&self, said: usize) -> usize {
        self.across()
            .iter()
            .skip_while(|place| place.said != said)
            .nth(1)
            .map_or(said, |place| place.said)
    }
}

#[cfg(test)]
mod tests;
