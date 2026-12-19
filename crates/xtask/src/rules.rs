use std::collections::BTreeSet;

const HUMPS_OF_A_TYPE_AT_LEAST: usize = 2;
const SPAN: char = '`';
const PATH: &str = "::";
const CALL: &str = "()";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    pub gone: Vec<Gone>,
    pub set_aside_for_nothing: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gone {
    pub rule: String,
    pub name: String,
}

pub fn reading(
    rules: &[(String, String)],
    written: &BTreeSet<String>,
    written_by_others: &[&str],
) -> Reading {
    let mut named = BTreeSet::new();
    let mut gone = Vec::new();

    for (rule, text) in rules {
        for name in names_in(text) {
            if !written_by_others.contains(&name.as_str()) && !written.contains(&name) {
                gone.push(Gone {
                    rule: rule.clone(),
                    name: name.clone(),
                });
            }

            named.insert(name);
        }
    }

    Reading {
        gone,
        set_aside_for_nothing: written_by_others
            .iter()
            .filter(|name| !named.contains(**name))
            .map(|name| (*name).to_owned())
            .collect(),
    }
}

pub fn names_in(rule: &str) -> BTreeSet<String> {
    rule.split(SPAN)
        .skip(1)
        .step_by(2)
        .filter_map(name_of)
        .map(str::to_owned)
        .collect()
}

pub fn words_of(source: &str) -> impl Iterator<Item = &str> {
    source
        .split(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_')
        .filter(|word| !word.is_empty())
}

pub fn name_of(span: &str) -> Option<&str> {
    let called = span.strip_suffix(CALL).unwrap_or(span);

    if !called
        .chars()
        .all(|letter| letter.is_ascii_alphanumeric() || letter == '_' || letter == ':')
    {
        return None;
    }

    let last = called.rsplit(PATH).next()?;

    is_a_name(last).then_some(last)
}

fn is_a_name(word: &str) -> bool {
    is_snake_shaped(word, char::is_ascii_lowercase)
        || is_snake_shaped(word, char::is_ascii_uppercase)
        || is_camel_case(word)
}

fn is_snake_shaped(word: &str, cased: fn(&char) -> bool) -> bool {
    word.contains('_')
        && !word.starts_with('_')
        && !word.ends_with('_')
        && !word.contains("__")
        && word.starts_with(|first: char| cased(&first))
        && word
            .chars()
            .all(|letter| cased(&letter) || letter.is_ascii_digit() || letter == '_')
}

fn is_camel_case(word: &str) -> bool {
    let humps = word.chars().filter(char::is_ascii_uppercase).count();

    word.starts_with(|first: char| first.is_ascii_uppercase())
        && word.chars().all(|letter| letter.is_ascii_alphanumeric())
        && word.chars().any(|letter| letter.is_ascii_lowercase())
        && humps >= HUMPS_OF_A_TYPE_AT_LEAST
}
