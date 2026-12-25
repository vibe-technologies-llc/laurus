use std::{fmt::Write, sync::Arc};

use crate::{curve::Curve, value::Value};

pub const MOST_KEYS: usize = 1024;
pub const LONGEST_CUTSCENE: f64 = 3600.0;
const FARTHEST: f64 = 1e7;
const HELD: &str = "hold";
const NUMBERS_OF_THREE: usize = 3;
const QUOTE: char = '"';
const ESCAPES: char = '\\';

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unkeyed {
    #[error("there are more than {most}")]
    TooMany { most: usize },
    #[error("line {line} begins with no moment: seconds from 0 to 3600 are")]
    NotAMoment { line: usize },
    #[error(
        "line {line} says no value: a number, three numbers, true, false or a text in quotes are"
    )]
    NotAValue { line: usize },
    #[error("line {line} holds a number past what can be used")]
    OutOfRange { line: usize },
    #[error("line {line} ends with no way to the next: linear, in, out, in-out and hold are")]
    NotAWay { line: usize },
    #[error("line {line} holds a value of another kind than the first")]
    OfAnotherKind { line: usize },
    #[error("they are not of three numbers each")]
    NotThree,
    #[error("line {line} is no order: a whole number from -1000 to 1000 is")]
    NotAnOrder { line: usize },
    #[error("line {line} is no weight: a number from -4 to 4 is")]
    NotAWeight { line: usize },
    #[error("line {line} names no picture: one in quotes is")]
    NotAPicture { line: usize },
    #[error("line {line} comes no later than the one before it")]
    NotAfter { line: usize },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Keyed {
    Flag(bool),
    Number(f64),
    Three([f64; 3]),
    Text(Arc<str>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Onward {
    Holds,
    Eases(Curve),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub at: f64,
    pub is: Keyed,
    pub goes: Onward,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keys(Vec<Key>);

impl Default for Onward {
    fn default() -> Self {
        Self::Eases(Curve::Linear)
    }
}

impl Onward {
    pub const ALL: [Self; 5] = [
        Self::Eases(Curve::Linear),
        Self::Eases(Curve::In),
        Self::Eases(Curve::Out),
        Self::Eases(Curve::InOut),
        Self::Holds,
    ];

    pub fn named(name: &str) -> Option<Self> {
        if name == HELD {
            Some(Self::Holds)
        } else {
            Curve::named(name).map(Self::Eases)
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Holds => HELD,
            Self::Eases(curve) => curve.name(),
        }
    }
}

impl Keyed {
    pub fn of(value: &Value) -> Option<Self> {
        match value {
            Value::Flag(flag) => Some(Self::Flag(*flag)),
            Value::Number(number) => Some(Self::Number(*number)),
            Value::Three(three) => Some(Self::Three(*three)),
            Value::Text(text) => fits_a_line(text).then(|| Self::Text(text.as_str().into())),
            Value::Nothing | Value::Texts(_) => None,
        }
    }

    pub fn value(&self) -> Value {
        match self {
            Self::Flag(flag) => Value::Flag(*flag),
            Self::Number(number) => Value::Number(*number),
            Self::Three(three) => Value::Three(*three),
            Self::Text(text) => Value::Text(text.to_string()),
        }
    }

    const fn is_of_the_kind_of(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (Self::Flag(_), Self::Flag(_))
                | (Self::Number(_), Self::Number(_))
                | (Self::Three(_), Self::Three(_))
                | (Self::Text(_), Self::Text(_))
        )
    }

    fn toward(&self, to: &Self, share: f64) -> Self {
        let between = |from: f64, to: f64| from + (to - from) * share;

        match (self, to) {
            (Self::Number(from), Self::Number(to)) => Self::Number(between(*from, *to)),

            (Self::Three(from), Self::Three(to)) => {
                Self::Three([0, 1, 2].map(|axis| between(from[axis], to[axis])))
            }

            _ => self.clone(),
        }
    }
}

fn number_of(word: &str) -> Option<f64> {
    word.parse::<f64>().ok()
}

fn value_of(line: usize, words: &[&str]) -> Result<Keyed, Unkeyed> {
    let within = |number: f64| {
        (number.abs() <= FARTHEST)
            .then_some(number)
            .ok_or(Unkeyed::OutOfRange { line })
    };

    match words {
        ["true"] => Ok(Keyed::Flag(true)),
        ["false"] => Ok(Keyed::Flag(false)),

        [alone] => {
            let number = number_of(alone).ok_or(Unkeyed::NotAValue { line })?;

            within(number).map(Keyed::Number)
        }

        words if words.len() == NUMBERS_OF_THREE => {
            let mut three = [0.0; NUMBERS_OF_THREE];

            for (part, word) in three.iter_mut().zip(words) {
                *part = within(number_of(word).ok_or(Unkeyed::NotAValue { line })?)?;
            }

            Ok(Keyed::Three(three))
        }

        _ => Err(Unkeyed::NotAValue { line }),
    }
}

fn fits_a_line(text: &str) -> bool {
    !text.contains(char::is_control)
}

fn quoted(line: usize, said: &str) -> Result<(Keyed, &str), Unkeyed> {
    let mut text = String::new();
    let mut letters = said.char_indices().skip(1);

    while let Some((at, letter)) = letters.next() {
        match letter {
            QUOTE => return Ok((Keyed::Text(text.into()), &said[at + QUOTE.len_utf8()..])),

            ESCAPES => {
                let (_, escaped) = letters
                    .next()
                    .filter(|(_, letter)| matches!(*letter, QUOTE | ESCAPES))
                    .ok_or(Unkeyed::NotAValue { line })?;

                text.push(escaped);
            }

            letter if letter.is_control() => break,
            letter => text.push(letter),
        }
    }

    Err(Unkeyed::NotAValue { line })
}

fn is_a_value(word: &str) -> bool {
    number_of(word).is_some() || matches!(word, "true" | "false")
}

impl Key {
    fn read(line: usize, text: &str) -> Result<Self, Unkeyed> {
        let text = text.trim();
        let (at, said) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
        let said = said.trim_start();

        let at = number_of(at)
            .filter(|at| (0.0..=LONGEST_CUTSCENE).contains(at))
            .ok_or(Unkeyed::NotAMoment { line })?;

        if said.starts_with(QUOTE) {
            let (is, rest) = quoted(line, said)?;

            let goes = match rest.trim() {
                "" => Onward::default(),
                way => Onward::named(way).ok_or(Unkeyed::NotAWay { line })?,
            };

            return Ok(Self { at, is, goes });
        }

        let words: Vec<&str> = said.split_whitespace().collect();

        let (goes, said) = match words.split_last() {
            Some((last, before)) if !before.is_empty() && !is_a_value(last) => (
                Onward::named(last).ok_or(Unkeyed::NotAWay { line })?,
                before,
            ),

            _ => (Onward::default(), words.as_slice()),
        };

        Ok(Self {
            at,
            is: value_of(line, said)?,
            goes,
        })
    }

    fn write(&self, text: &mut String) {
        write!(text, "{}", self.at).ok();

        match &self.is {
            Keyed::Flag(flag) => write!(text, " {flag}").unwrap_or_default(),
            Keyed::Number(number) => write!(text, " {number}").unwrap_or_default(),
            Keyed::Three([x, y, z]) => write!(text, " {x} {y} {z}").unwrap_or_default(),

            Keyed::Text(said) => {
                text.extend([' ', QUOTE]);

                for letter in said.chars() {
                    if matches!(letter, QUOTE | ESCAPES) {
                        text.push(ESCAPES);
                    }

                    text.push(letter);
                }

                text.push(QUOTE);
            }
        }

        if self.goes != Onward::default() {
            write!(text, " {}", self.goes.name()).ok();
        }

        text.push('\n');
    }
}

impl Keys {
    pub fn read(text: &str) -> Result<Self, Unkeyed> {
        let mut keys: Vec<Key> = Vec::new();

        for (line, said) in text.lines().enumerate() {
            if said.trim().is_empty() {
                continue;
            }

            if keys.len() == MOST_KEYS {
                return Err(Unkeyed::TooMany { most: MOST_KEYS });
            }

            let line = line + 1;
            let key = Key::read(line, said)?;

            if let Some(before) = keys.last() {
                if !key.is.is_of_the_kind_of(&before.is) {
                    return Err(Unkeyed::OfAnotherKind { line });
                }

                if key.at <= before.at {
                    return Err(Unkeyed::NotAfter { line });
                }
            }

            keys.push(key);
        }

        Ok(Self(keys))
    }

    pub fn iter(&self) -> impl Iterator<Item = &Key> {
        self.0.iter()
    }

    pub const fn count(&self) -> usize {
        self.0.len()
    }

    pub fn get(&self, key: usize) -> Option<&Key> {
        self.0.get(key)
    }

    pub fn between(&self, seconds: f64) -> Option<(Keyed, Keyed, f64)> {
        let after = self.0.partition_point(|key| key.at <= seconds);

        let from = self.0.get(after.checked_sub(1)?)?;

        let (Some(to), Onward::Eases(curve)) = (self.0.get(after), from.goes) else {
            return Some((from.is.clone(), from.is.clone(), 0.0));
        };

        let share = curve.at((seconds - from.at) / (to.at - from.at));

        Some((from.is.clone(), to.is.clone(), share))
    }

    pub fn at(&self, seconds: f64) -> Option<Keyed> {
        let (from, to, share) = self.between(seconds)?;

        Some(from.toward(&to, share))
    }

    pub fn put(&mut self, key: Key) -> Option<usize> {
        let is_of_their_kind = self
            .0
            .first()
            .is_none_or(|first| key.is.is_of_the_kind_of(&first.is));
        let at = self.0.partition_point(|held| held.at < key.at);
        let is_there = self.0.get(at).is_some_and(|held| held.at == key.at);

        if !is_of_their_kind || (!is_there && self.0.len() == MOST_KEYS) {
            return None;
        }

        if is_there {
            self.0[at] = key;
        } else {
            self.0.insert(at, key);
        }

        Some(at)
    }

    pub fn take(&mut self, key: usize) -> Option<Key> {
        (key < self.0.len()).then(|| self.0.remove(key))
    }

    pub fn written(&self) -> String {
        let mut text = String::new();

        for key in &self.0 {
            key.write(&mut text);
        }

        text
    }
}

#[cfg(test)]
mod tests {
    use super::{Key, Keyed, Keys, MOST_KEYS, Onward, Unkeyed};
    use crate::{curve::Curve, value::Value};

    const RISES: &str = "\n0 10\n1.5 90 in-out\n\n4 90 hold\n6 0\n";

    #[test]
    fn keys_of_text_are_quoted_and_each_holds_until_the_next() {
        let text = "0 \"\"\n1.5 \"window bars.png\" hold\n2 \"a \\\"b\\\" \\\\ hold.png\"\n";
        let keys = Keys::read(text).expect("keys");
        let shown = |seconds| keys.at(seconds).map(|is| is.value());

        assert_eq!(keys.written(), text);
        assert_eq!(shown(0.0), Some(Value::Text(String::new())));
        assert_eq!(shown(1.9), Some(Value::Text("window bars.png".to_owned())));
        assert_eq!(
            shown(9.0),
            Some(Value::Text("a \"b\" \\ hold.png".to_owned()))
        );
        assert_eq!(Keyed::of(&Value::Text("two\nlines".to_owned())), None);

        for (refused, why) in [
            ("0 \"open", Unkeyed::NotAValue { line: 1 }),
            ("0 \"a\\n\"", Unkeyed::NotAValue { line: 1 }),
            ("0 \"a\" then", Unkeyed::NotAWay { line: 1 }),
            ("0 \"a\"\n1 2", Unkeyed::OfAnotherKind { line: 2 }),
        ] {
            assert_eq!(Keys::read(refused), Err(why), "{refused}");
        }
    }

    #[test]
    fn keys_are_read_a_line_each_with_their_moment_value_and_way_to_the_next() {
        let keys = Keys::read(RISES).expect("keys");

        assert_eq!(keys.count(), 4);
        assert_eq!(
            keys.get(1),
            Some(&Key {
                at: 1.5,
                is: Keyed::Number(90.0),
                goes: Onward::Eases(Curve::InOut),
            })
        );
        assert_eq!(keys.written(), "0 10\n1.5 90 in-out\n4 90 hold\n6 0\n");
        assert_eq!(Keys::read(&keys.written()), Ok(keys));
    }

    #[test]
    fn a_value_is_nothing_before_its_first_key_and_the_last_one_after_it() {
        let keys = Keys::read("1 10\n3 20\n5 40 hold\n7 0").expect("keys");

        assert_eq!(keys.at(0.99), None);
        assert_eq!(keys.at(1.0), Some(Keyed::Number(10.0)));
        assert_eq!(keys.at(2.0), Some(Keyed::Number(15.0)));
        assert_eq!(keys.at(4.0), Some(Keyed::Number(30.0)));
        assert_eq!(keys.at(6.9), Some(Keyed::Number(40.0)));
        assert_eq!(keys.at(7.0), Some(Keyed::Number(0.0)));
        assert_eq!(keys.at(700.0), Some(Keyed::Number(0.0)));
    }

    #[test]
    fn colours_go_channel_by_channel_and_a_flag_waits_for_the_next_key() {
        let colours = Keys::read("0 1 0 0.5\n2 0 1 0.5").expect("keys");
        let flags = Keys::read("0 true\n2 false").expect("keys");

        assert_eq!(colours.at(1.0), Some(Keyed::Three([0.5, 0.5, 0.5])));
        assert_eq!(flags.at(1.9), Some(Keyed::Flag(true)));
        assert_eq!(flags.at(2.0), Some(Keyed::Flag(false)));
    }

    #[test]
    fn what_is_no_key_is_refused_with_the_line_it_is_on() {
        let refused = |text: &str| Keys::read(text).expect_err("a refusal");

        assert_eq!(refused("0 1\nsoon 2"), Unkeyed::NotAMoment { line: 2 });
        assert_eq!(refused("-1 2"), Unkeyed::NotAMoment { line: 1 });
        assert_eq!(refused("NaN 2"), Unkeyed::NotAMoment { line: 1 });
        assert_eq!(refused("3601 2"), Unkeyed::NotAMoment { line: 1 });
        assert_eq!(refused("1"), Unkeyed::NotAValue { line: 1 });
        assert_eq!(refused("1 in"), Unkeyed::NotAValue { line: 1 });
        assert_eq!(refused("1 2 3"), Unkeyed::NotAValue { line: 1 });
        assert_eq!(refused("1 2 3 4 5"), Unkeyed::NotAValue { line: 1 });
        assert_eq!(refused("1 inf"), Unkeyed::OutOfRange { line: 1 });
        assert_eq!(refused("1 1e9"), Unkeyed::OutOfRange { line: 1 });
        assert_eq!(refused("1 2 slowly"), Unkeyed::NotAWay { line: 1 });
        assert_eq!(refused("1 2\n2 true"), Unkeyed::OfAnotherKind { line: 2 });
        assert_eq!(refused("1 2\n1 3"), Unkeyed::NotAfter { line: 2 });

        let many: String = (0..=MOST_KEYS).map(|key| format!("{key} 0\n")).collect();

        assert_eq!(refused(&many), Unkeyed::TooMany { most: MOST_KEYS });
    }

    #[test]
    fn a_key_is_put_where_its_moment_is_and_over_one_that_was_there() {
        let mut keys = Keys::read("1 10\n3 30").expect("keys");
        let key = |at, is| Key {
            at,
            is,
            goes: Onward::default(),
        };

        assert_eq!(keys.put(key(2.0, Keyed::Number(20.0))), Some(1));
        assert_eq!(keys.put(key(3.0, Keyed::Number(5.0))), Some(2));
        assert_eq!(keys.put(key(4.0, Keyed::Flag(true))), None);
        assert_eq!(keys.written(), "1 10\n2 20\n3 5\n");
        assert_eq!(keys.take(0).map(|key| key.at), Some(1.0));
        assert_eq!(keys.take(5), None);
        assert_eq!(keys.count(), 2);
    }
}
