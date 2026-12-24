use std::ops::Range;

use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

use crate::{
    faces::{Shaped, Span},
    parts::{Field, LEFT, MOST_TYPED, STANDS, Words},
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
    pub lines: usize,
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
    row: usize,
    x: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct At {
    pub row: usize,
    pub x: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Along {
    top: f32,
    high: f32,
    runs_left: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lines {
    from: [f32; 2],
    rows: Vec<Along>,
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
    broken_by(text, ' ')
}

pub fn in_lines(text: &str) -> String {
    broken_by(text, '\n')
}

fn broken_by(text: &str, breaks: char) -> String {
    let mut line = String::with_capacity(text.len());
    let mut before = None;

    for letter in text.chars().take(MOST_TYPED) {
        let ends_the_same_line = letter == '\n' && before == Some('\r');
        let is_a_break = matches!(letter, '\n' | '\r' | '\u{2028}' | '\u{2029}');

        before = Some(letter);

        if is_a_break {
            line.extend((!ends_the_same_line).then_some(breaks));
        } else if !letter.is_control() {
            line.push(letter);
        } else if letter.is_whitespace() {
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
        let lines = field.shows_lines();
        let is_of_lines = lines > 1;
        let kept = |says: &str| {
            if is_of_lines {
                in_lines(says)
            } else {
                on_one_line(says)
            }
        };
        let mut written = Self {
            words: words.cloned().unwrap_or_default(),
            is_a_hint: false,
            is_secret: field.is_secret,
            lines,
            chosen: field.chosen,
            composed: None,
            stops: Vec::new(),
        };

        let says = std::mem::take(&mut written.words.says);

        written.words.wraps = is_of_lines;
        written.words.stands = if is_of_lines { STANDS[0] } else { LEFT }.to_owned();

        let shown = &mut written.words.says;

        let as_shown = |piece: &str| {
            if field.is_secret {
                A_SECRET.to_owned()
            } else {
                kept(piece)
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
            *shown = kept(&field.hint);
            written.words.opacity *= OPACITY_OF_A_HINT;
            written.is_a_hint = true;
        }

        written
    }

    pub const fn is_of_lines(&self) -> bool {
        self.lines > 1
    }

    pub fn lines(&self, shaped: &Shaped, from: [f32; 2]) -> Lines {
        let stands_at = |stop: &Stop| {
            if self.is_a_hint {
                (0, 0.0)
            } else {
                (
                    shaped.row_of(stop.shown),
                    shaped.starts_at(&self.words.says, stop.shown),
                )
            }
        };

        Lines {
            from,
            rows: shaped
                .rows
                .iter()
                .map(|row| Along {
                    top: row.top,
                    high: row.high,
                    runs_left: row.runs_left,
                })
                .collect(),
            places: self
                .stops
                .iter()
                .map(|stop| {
                    let (row, x) = stands_at(stop);

                    Place {
                        said: stop.said,
                        row,
                        x,
                    }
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

    pub fn lit(&self, shaped: &Shaped, caret: Caret) -> Vec<Span> {
        let chosen = caret.chosen();

        shaped.spans(
            &self.words.says,
            self.shown_at(chosen.start)..self.shown_at(chosen.end),
        )
    }

    pub fn underlined(&self, shaped: &Shaped) -> Vec<Span> {
        let [starts, ends] = self.composed.unwrap_or_default();

        shaped.spans(&self.words.says, starts..ends)
    }

    pub fn caret_of(&self, shaped: &Shaped, composed: &Composed) -> Option<(At, Vec<Span>)> {
        let [starts, ends] = self.composed?;
        let caret = composed.caret_where(self.is_secret)?;

        let [from, to] = caret.map(|at| (starts + at).min(ends));

        let lit = from.min(to)..from.max(to);

        Some((
            At {
                row: shaped.row_of(to),
                x: shaped.starts_at(&self.words.says, to),
            },
            shaped.spans(&self.words.says, lit),
        ))
    }
}

fn nearest_of<'a>(places: impl Iterator<Item = &'a Place>, x: f32) -> Option<usize> {
    let far = |place: &&Place| (place.x - x).abs();

    places
        .min_by(|one, other| far(one).total_cmp(&far(other)))
        .map(|place| place.said)
}

impl Lines {
    fn place_of(&self, said: usize) -> Option<&Place> {
        let after = self.places.partition_point(|place| place.said <= said);

        self.places.get(after.checked_sub(1)?)
    }

    fn all_in(&self, row: usize) -> &[Place] {
        let [first, past] =
            [row, row + 1].map(|row| self.places.partition_point(|place| place.row < row));

        &self.places[first..past]
    }

    pub fn at(&self, said: usize) -> At {
        self.place_of(said).map_or_else(At::default, |place| At {
            row: place.row,
            x: place.x,
        })
    }

    pub fn x_of(&self, said: usize) -> f32 {
        self.from[0] + self.at(said).x
    }

    fn row_under(&self, y: f32) -> usize {
        self.rows
            .partition_point(|row| self.from[1] + row.top <= y)
            .saturating_sub(1)
    }

    pub fn nearest_to(&self, [x, y]: [f32; 2]) -> usize {
        nearest_of(self.all_in(self.row_under(y)).iter(), x - self.from[0]).unwrap_or(0)
    }

    pub fn letter_under(&self, at: [f32; 2]) -> usize {
        let x = at[0] - self.from[0];
        let under = self
            .all_in(self.row_under(at[1]))
            .windows(2)
            .find(|ends| (ends[0].x.min(ends[1].x)..ends[0].x.max(ends[1].x)).contains(&x));

        under.map_or_else(|| self.nearest_to(at), |ends| ends[0].said)
    }

    fn across(&self, said: usize) -> (Vec<Place>, usize) {
        let row = self.at(said).row;
        let mut across = self.all_in(row).to_vec();

        across.sort_by(|one, other| one.x.total_cmp(&other.x).then(one.said.cmp(&other.said)));

        (across, row)
    }

    fn past_the_row(&self, row: usize, is_onward: bool) -> Option<usize> {
        let beside = if is_onward {
            self.all_in(row + 1).first()
        } else {
            self.all_in(row.checked_sub(1)?).last()
        };

        beside.map(|place| place.said)
    }

    fn runs_left(&self, row: usize) -> bool {
        self.rows.get(row).is_some_and(|row| row.runs_left)
    }

    pub fn runs_left_at(&self, said: usize) -> bool {
        self.runs_left(self.at(said).row)
    }

    pub fn left_of(&self, said: usize) -> usize {
        let (across, row) = self.across(said);
        let beside = across
            .iter()
            .take_while(|place| place.said != said)
            .last()
            .map(|place| place.said);

        beside
            .or_else(|| self.past_the_row(row, self.runs_left(row)))
            .unwrap_or(said)
    }

    pub fn right_of(&self, said: usize) -> usize {
        let (across, row) = self.across(said);
        let beside = across
            .iter()
            .skip_while(|place| place.said != said)
            .nth(1)
            .map(|place| place.said);

        beside
            .or_else(|| self.past_the_row(row, !self.runs_left(row)))
            .unwrap_or(said)
    }

    pub fn rows_on(&self, said: usize, rows: isize, x: f32) -> Option<usize> {
        let row = self.at(said).row;
        let to = row
            .saturating_add_signed(rows)
            .min(self.rows.len().saturating_sub(1));

        (to != row)
            .then(|| nearest_of(self.all_in(to).iter(), x - self.from[0]))
            .flatten()
    }

    pub fn ends_of_the_row(&self, said: usize) -> [usize; 2] {
        let row = self.all_in(self.at(said).row);

        [row.first(), row.last()].map(|end| end.map_or(said, |place| place.said))
    }
}

#[cfg(test)]
mod tests;
