use std::{collections::BTreeSet, fmt};

use crate::rules::words_of;

const PREFIX: &str = "LAURUS_";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gap {
    Undocumented { name: String },
    Unread { name: String },
}

impl fmt::Display for Gap {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Undocumented { name } => {
                write!(formatter, "{name} is read by the source and not documented")
            }

            Self::Unread { name } => {
                write!(formatter, "{name} is documented and read by nothing")
            }
        }
    }
}

pub fn named_in(text: &str) -> BTreeSet<String> {
    if !text.contains(PREFIX) {
        return BTreeSet::new();
    }

    words_of(text)
        .filter(|word| is_a_variable(word))
        .map(str::to_owned)
        .collect()
}

pub fn gaps(read: &BTreeSet<String>, documented: &BTreeSet<String>) -> Vec<Gap> {
    let undocumented = read
        .difference(documented)
        .map(|name| Gap::Undocumented { name: name.clone() });
    let unread = documented
        .difference(read)
        .map(|name| Gap::Unread { name: name.clone() });

    undocumented.chain(unread).collect()
}

fn is_a_variable(word: &str) -> bool {
    word.strip_prefix(PREFIX).is_some_and(|rest| {
        !rest.is_empty()
            && !rest.ends_with('_')
            && rest.chars().all(|letter| {
                letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_'
            })
    })
}
