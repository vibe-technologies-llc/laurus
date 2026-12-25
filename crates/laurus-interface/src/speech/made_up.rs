use std::iter;

use super::{
    Language,
    phrase::{Phrase, Piece},
};
use crate::marked::{but_for_marks, letters_but_for_marks};

const LONGER: &str = "en-XA";
const TURNED: &str = "ar-XB";
const OPENS: &str = "[";
const CLOSES: &str = "]";
const COUNTED: [&str; 10] = [
    " one", " two", " three", " four", " five", " six", " seven", " eight", " nine", " ten",
];
const LETTERS_FOR_ONE_MORE: usize = 3;
const TURNS_A_WORD: &str = "\u{200f}\u{202e}";
const TURNS_NO_MORE: &str = "\u{202c}\u{200f}";
const ACCENTED: [(char, char); 26] = [
    ('a', 'å'),
    ('b', 'ƀ'),
    ('c', 'ç'),
    ('d', 'ð'),
    ('e', 'é'),
    ('f', 'ƒ'),
    ('g', 'ĝ'),
    ('h', 'ĥ'),
    ('i', 'î'),
    ('j', 'ĵ'),
    ('k', 'ķ'),
    ('l', 'ļ'),
    ('m', 'ɱ'),
    ('n', 'ñ'),
    ('o', 'ö'),
    ('p', 'þ'),
    ('q', 'ǫ'),
    ('r', 'ŕ'),
    ('s', 'š'),
    ('t', 'ţ'),
    ('u', 'û'),
    ('v', 'ṽ'),
    ('w', 'ŵ'),
    ('x', 'ẋ'),
    ('y', 'ý'),
    ('z', 'ž'),
];
const ACCENTED_CAPITALS: [(char, char); 26] = [
    ('A', 'Å'),
    ('B', 'Ɓ'),
    ('C', 'Ç'),
    ('D', 'Ð'),
    ('E', 'É'),
    ('F', 'Ƒ'),
    ('G', 'Ĝ'),
    ('H', 'Ĥ'),
    ('I', 'Î'),
    ('J', 'Ĵ'),
    ('K', 'Ķ'),
    ('L', 'Ļ'),
    ('M', 'Ṁ'),
    ('N', 'Ñ'),
    ('O', 'Ö'),
    ('P', 'Þ'),
    ('Q', 'Ǫ'),
    ('R', 'Ŕ'),
    ('S', 'Š'),
    ('T', 'Ţ'),
    ('U', 'Û'),
    ('V', 'Ṽ'),
    ('W', 'Ŵ'),
    ('X', 'Ẋ'),
    ('Y', 'Ý'),
    ('Z', 'Ž'),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MadeUp {
    LongerAndAccented,
    TurnedAround,
}

fn accented(letter: char) -> char {
    ACCENTED
        .iter()
        .chain(&ACCENTED_CAPITALS)
        .find(|(plain, _)| *plain == letter)
        .map_or(letter, |(_, accented)| *accented)
}

fn in_accents(text: &str) -> String {
    text.chars().map(accented).collect()
}

fn turned_word_by_word(text: &str) -> String {
    text.split_inclusive(char::is_whitespace)
        .map(|part| {
            let word = part.trim_end_matches(char::is_whitespace);
            let after = &part[word.len()..];

            if word.is_empty() {
                part.to_owned()
            } else {
                format!("{TURNS_A_WORD}{word}{TURNS_NO_MORE}{after}")
            }
        })
        .collect()
}

fn longer_by(letters: usize) -> String {
    let owed = letters.div_ceil(LETTERS_FOR_ONE_MORE);
    let mut more = String::new();

    for counted in COUNTED.iter().cycle() {
        if more.len() >= owed {
            break;
        }

        more.push_str(counted);
    }

    more
}

impl MadeUp {
    pub const ALL: [Self; 2] = [Self::LongerAndAccented, Self::TurnedAround];

    pub const fn language(self) -> Language {
        match self {
            Self::LongerAndAccented => LONGER,
            Self::TurnedAround => TURNED,
        }
    }

    pub fn named(named: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|made_up| made_up.language().eq_ignore_ascii_case(named))
    }

    pub fn says(self, phrase: &Phrase) -> Vec<Piece> {
        if phrase.pieces().is_empty() {
            return Vec::new();
        }

        let text = |text: &str| Piece::Text(text.to_owned());
        let within = phrase.pieces().iter().map(|piece| match piece {
            Piece::Text(text) => Piece::Text(but_for_marks(
                text,
                match self {
                    Self::LongerAndAccented => in_accents,
                    Self::TurnedAround => turned_word_by_word,
                },
            )),

            Piece::Value(name) => Piece::Value(name.clone()),
        });

        match self {
            Self::LongerAndAccented => iter::once(text(OPENS))
                .chain(within)
                .chain([
                    Piece::Text(in_accents(&longer_by(letters_but_for_marks(
                        &phrase.as_written(),
                    )))),
                    text(CLOSES),
                ])
                .collect(),

            Self::TurnedAround => within.collect(),
        }
    }
}
