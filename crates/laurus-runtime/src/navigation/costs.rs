use std::{collections::BTreeMap, fmt};

use laurus_navigation::Toll;

pub const NEVER: &str = "never";
pub const LEAST_COST: f64 = 0.01;
pub const MOST_COST: f64 = 1000.0;

const BEFORE_A_COST: char = ':';
const MOST_LINES: usize = 256;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Costs {
    of: BTreeMap<String, Toll>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Misread {
    NamesNoKind { line: usize },
    SaysNoCost { line: usize, kind: String },
    NotACost { line: usize, word: String },
    SaidTwice { line: usize, kind: String },
    TooManyLines { most: usize },
}

impl fmt::Display for Misread {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NamesNoKind { line } => {
                write!(formatter, "line {line} names no kind of ground")
            }

            Self::SaysNoCost { line, kind } => write!(
                formatter,
                "line {line} says no cost of {kind}, as {kind}{BEFORE_A_COST} 2"
            ),

            Self::NotACost { line, word } => write!(
                formatter,
                "{word} in line {line} is no cost: one is from {LEAST_COST} to {MOST_COST}, or \
                 {NEVER}"
            ),

            Self::SaidTwice { line, kind } => write!(
                formatter,
                "line {line} says again what {kind} costs, and the first holds"
            ),

            Self::TooManyLines { most } => {
                write!(formatter, "no more than {most} lines are read")
            }
        }
    }
}

fn cost_of(word: &str) -> Option<Toll> {
    if word == NEVER {
        return Some(Toll::Never);
    }

    word.parse()
        .ok()
        .filter(|times| (LEAST_COST..=MOST_COST).contains(times))
        .map(Toll::Times)
}

fn read(line: usize, said: &str) -> Result<(&str, Toll), Misread> {
    let (kind, word) = match said.rsplit_once(BEFORE_A_COST) {
        Some((kind, word)) => (kind.trim(), word.trim()),
        None => (said.trim(), ""),
    };

    if kind.is_empty() {
        return Err(Misread::NamesNoKind { line });
    }

    if word.is_empty() {
        return Err(Misread::SaysNoCost {
            line,
            kind: kind.to_owned(),
        });
    }

    cost_of(word)
        .map(|toll| (kind, toll))
        .ok_or_else(|| Misread::NotACost {
            line,
            word: word.to_owned(),
        })
}

impl Costs {
    pub fn read(text: &str) -> (Self, Vec<Misread>) {
        let mut costs = Self::default();
        let mut misread = Vec::new();

        let said = (1..)
            .zip(text.lines())
            .filter(|(_, said)| !said.trim().is_empty());

        for (nth, (line, said)) in said.enumerate() {
            if nth == MOST_LINES {
                misread.push(Misread::TooManyLines { most: MOST_LINES });

                break;
            }

            match read(line, said) {
                Ok((kind, _)) if costs.of.contains_key(kind) => misread.push(Misread::SaidTwice {
                    line,
                    kind: kind.to_owned(),
                }),

                Ok((kind, toll)) => {
                    costs.of.insert(kind.to_owned(), toll);
                }

                Err(why) => misread.push(why),
            }
        }

        (costs, misread)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, Toll)> {
        self.of.iter().map(|(kind, toll)| (kind.as_str(), *toll))
    }
}

#[cfg(test)]
mod tests {
    use laurus_navigation::Toll;

    use super::{Costs, Misread};

    #[test]
    fn a_line_says_what_a_kind_costs_and_one_that_says_nonsense_is_told_and_passed_over() {
        let (costs, misread) = Costs::read(
            "road: 0.5\n\n  wet mud : 4 \nlawn: never\nroad: 3\nsand\n: 2\nsnow: deep\nice: 0\nrock: inf",
        );

        assert_eq!(
            costs.iter().collect::<Vec<_>>(),
            [
                ("lawn", Toll::Never),
                ("road", Toll::Times(0.5)),
                ("wet mud", Toll::Times(4.0)),
            ]
        );
        assert_eq!(
            misread,
            [
                Misread::SaidTwice {
                    line: 5,
                    kind: "road".to_owned()
                },
                Misread::SaysNoCost {
                    line: 6,
                    kind: "sand".to_owned()
                },
                Misread::NamesNoKind { line: 7 },
                Misread::NotACost {
                    line: 8,
                    word: "deep".to_owned()
                },
                Misread::NotACost {
                    line: 9,
                    word: "0".to_owned()
                },
                Misread::NotACost {
                    line: 10,
                    word: "inf".to_owned()
                },
            ]
        );
    }
}
