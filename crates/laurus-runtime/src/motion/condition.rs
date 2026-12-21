use std::fmt;

use crate::error::{Error, Result};

pub const MOST_SAID: usize = 1 << 12;
pub const MOST_CLAUSES: usize = 32;
pub const LONGEST_NAME: usize = 64;
const MOST_HEEDED: usize = 64;
const AND: &str = " and ";
const NOT: &str = "not";
const JOINED: &str = "and";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compared {
    Less,
    AtMost,
    More,
    AtLeast,
    Equal,
    Unequal,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Clause {
    Is {
        name: String,
        set: bool,
    },
    Compares {
        name: String,
        by: Compared,
        with: f32,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Condition(Vec<Clause>);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heeded(Vec<(String, Option<Condition>)>);

pub trait Values {
    fn number(&self, name: &str) -> f32;
    fn is_set(&self, name: &str) -> bool;
}

impl Compared {
    const ALL: [(&str, Self); 6] = [
        ("<", Self::Less),
        ("<=", Self::AtMost),
        (">", Self::More),
        (">=", Self::AtLeast),
        ("==", Self::Equal),
        ("!=", Self::Unequal),
    ];

    fn read(said: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|(written, _)| *written == said)
            .map(|(_, compared)| *compared)
    }

    fn written(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(_, compared)| *compared == self)
            .map_or("", |(written, _)| written)
    }

    fn holds(self, one: f32, other: f32) -> bool {
        match self {
            Self::Less => one < other,
            Self::AtMost => one <= other,
            Self::More => one > other,
            Self::AtLeast => one >= other,
            Self::Equal => one == other,
            Self::Unequal => one != other,
        }
    }
}

fn is_a_name(word: &str) -> bool {
    word != NOT && word != JOINED && Compared::read(word).is_none() && word.parse::<f32>().is_err()
}

impl Clause {
    fn read(said: &str) -> Result<Self> {
        let words: Vec<&str> = said.split_whitespace().collect();
        let unread = || Error::ClauseUnread {
            clause: said.trim().to_owned(),
        };

        match words[..] {
            [name, ..] if name.len() > LONGEST_NAME => {
                Err(Error::NameTooLong { most: LONGEST_NAME })
            }

            [NOT, name] if name.len() > LONGEST_NAME => {
                Err(Error::NameTooLong { most: LONGEST_NAME })
            }

            [name] if is_a_name(name) => Ok(Self::Is {
                name: name.to_owned(),
                set: true,
            }),

            [NOT, name] if is_a_name(name) => Ok(Self::Is {
                name: name.to_owned(),
                set: false,
            }),

            [name, by, with] if is_a_name(name) => {
                let by = Compared::read(by).ok_or_else(unread)?;
                let with = with
                    .parse::<f32>()
                    .ok()
                    .filter(|with| with.is_finite())
                    .ok_or_else(|| Error::NotANumber {
                        said: with.to_owned(),
                    })?;

                Ok(Self::Compares {
                    name: name.to_owned(),
                    by,
                    with,
                })
            }

            _ => Err(unread()),
        }
    }

    fn holds(&self, values: &impl Values) -> bool {
        match self {
            Self::Is { name, set } => values.is_set(name) == *set,
            Self::Compares { name, by, with } => by.holds(values.number(name), *with),
        }
    }
}

impl Condition {
    pub fn read(said: &str) -> Result<Self> {
        if said.len() > MOST_SAID {
            return Err(Error::ConditionTooLong { most: MOST_SAID });
        }

        if said.trim().is_empty() {
            return Ok(Self::default());
        }

        if said.matches(AND).count() >= MOST_CLAUSES {
            return Err(Error::TooManyClauses { most: MOST_CLAUSES });
        }

        said.split(AND)
            .map(Clause::read)
            .collect::<Result<_>>()
            .map(Self)
    }

    pub fn holds(&self, values: &impl Values) -> bool {
        self.0.iter().all(|clause| clause.holds(values))
    }

    pub fn clauses(&self) -> &[Clause] {
        &self.0
    }
}

impl Heeded {
    pub fn of(&mut self, said: &str) -> Option<&Condition> {
        let known = self.0.iter().position(|(heeded, _)| heeded == said);

        let at = known.unwrap_or_else(|| {
            if self.0.len() >= MOST_HEEDED {
                self.0.clear();
            }

            let read = Condition::read(said)
                .inspect_err(|error| {
                    tracing::warn!(condition = said, "a way is never taken: {error}");
                })
                .ok();

            self.0.push((said.to_owned(), read));
            self.0.len() - 1
        });

        self.0[at].1.as_ref()
    }
}

impl fmt::Display for Clause {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Is { name, set: true } => formatter.write_str(name),
            Self::Is { name, set: false } => write!(formatter, "{NOT} {name}"),

            Self::Compares { name, by, with } => {
                write!(formatter, "{name} {} {with}", by.written())
            }
        }
    }
}

impl fmt::Display for Condition {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (at, clause) in self.0.iter().enumerate() {
            if at > 0 {
                formatter.write_str(AND)?;
            }

            write!(formatter, "{clause}")?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{Condition, Values};
    use crate::error::Error;

    struct Said(BTreeMap<&'static str, f32>);

    impl Values for Said {
        fn number(&self, name: &str) -> f32 {
            self.0.get(name).copied().unwrap_or_default()
        }

        fn is_set(&self, name: &str) -> bool {
            self.number(name) != 0.0
        }
    }

    #[test]
    fn a_condition_holds_where_every_clause_of_it_does() {
        let values = Said(BTreeMap::from([("speed", 2.5), ("crouched", 1.0)]));

        let holds = |said: &str| Condition::read(said).expect("a condition").holds(&values);

        assert!(holds(""));
        assert!(holds("speed > 1 and crouched"));
        assert!(holds("speed <= 2.5 and not jumped"));
        assert!(!holds("speed > 1 and not crouched"));
        assert!(!holds("speed == 3"));
        assert!(holds("speed != 3 and height < 0.5"));
    }

    #[test]
    fn a_condition_that_makes_no_sense_is_refused_and_one_that_does_is_written_back_as_read() {
        let refused = |said: &str| Condition::read(said).err();

        assert!(matches!(
            refused("speed >"),
            Some(Error::ClauseUnread { .. })
        ));
        assert!(matches!(
            refused("speed ~ 2"),
            Some(Error::ClauseUnread { .. })
        ));
        assert!(matches!(
            refused("speed > fast"),
            Some(Error::NotANumber { .. })
        ));
        assert!(matches!(
            refused("speed > inf"),
            Some(Error::NotANumber { .. })
        ));
        assert!(matches!(refused("not"), Some(Error::ClauseUnread { .. })));
        assert!(matches!(refused("2 > 1"), Some(Error::ClauseUnread { .. })));
        assert!(matches!(
            refused("not and"),
            Some(Error::ClauseUnread { .. })
        ));
        assert!(matches!(
            refused(&"a and ".repeat(1000)),
            Some(Error::ConditionTooLong { .. })
        ));
        assert!(matches!(
            refused(&"a and ".repeat(40)),
            Some(Error::TooManyClauses { .. })
        ));
        assert!(matches!(
            refused(&"a".repeat(65)),
            Some(Error::NameTooLong { .. })
        ));

        let read = Condition::read("  speed >= 0.1 and  not  jumped").expect("a condition");

        assert_eq!(read.to_string(), "speed >= 0.1 and not jumped");
        assert_eq!(
            Condition::read(&read.to_string()).expect("read again"),
            read
        );
    }
}
