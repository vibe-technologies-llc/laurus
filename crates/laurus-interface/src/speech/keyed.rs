use std::{collections::BTreeSet, ops::Range};

use toml_edit::{Document, Item, Key, TableLike};

use super::{
    phrase::{Phrase, is_a_name},
    vocabulary::quoted,
};
use crate::{
    error::{Error, Result},
    marked::said_but_for_marks,
};

const ENTITIES: &str = "entities";
const BRACES: [char; 2] = ['{', '}'];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keying {
    pub entity: String,
    pub part: &'static str,
    pub said_in: &'static str,
    pub key_in: &'static str,
    pub key: String,
}

fn within<'a>(table: &'a dyn TableLike, names: [&str; 3]) -> Option<&'a dyn TableLike> {
    names
        .into_iter()
        .try_fold(table, |table, name| table.get(name)?.as_table_like())
}

fn spans_of((key, value): (&Key, &Item)) -> Option<(Range<usize>, Range<usize>)> {
    Some((key.span()?, value.span()?))
}

impl Keying {
    fn replaces(&self, document: &Document<&str>) -> Option<[(Range<usize>, String); 2]> {
        let part = within(
            document.as_table(),
            [ENTITIES, self.entity.as_str(), self.part],
        )?;
        let (said_at, said) = spans_of(part.get_key_value(self.said_in)?)?;
        let key = quoted(&self.key);

        match part.get_key_value(self.key_in) {
            Some(there) => {
                let (_, empty) = spans_of(there)?;

                Some([(empty, key), (said, quoted(""))])
            }

            None => Some([(said_at, self.key_in.to_owned()), (said, key)]),
        }
    }
}

pub fn keyed_into(text: &str, keyings: &[Keying]) -> Result<String> {
    let document = Document::parse(text).map_err(|source| Error::NotWrittenInto {
        source: Box::new(source),
    })?;
    let mut replaced = Vec::with_capacity(keyings.len() * 2);

    for keying in keyings {
        let both = keying
            .replaces(&document)
            .ok_or_else(|| Error::NoPlaceForAKey {
                key: keying.key.clone(),
            })?;

        replaced.extend(both);
    }

    replaced.sort_by_key(|(at, _)| at.start);

    let mut written = text.to_owned();

    for (at, with) in replaced.into_iter().rev() {
        written.replace_range(at, &with);
    }

    Ok(written)
}

fn said_as_it_stands(says: &str) -> String {
    says.replace('{', "{{").replace('}', "}}")
}

pub fn phrase_saying_what_is_written(says: &str, given: &BTreeSet<String>) -> String {
    let mut phrase = String::with_capacity(says.len());
    let mut left = says;

    while let Some(at) = left.find(BRACES) {
        let (before, brace) = left.split_at(at);

        phrase.push_str(before);

        let (kept, after) = if let Some(after) = brace.strip_prefix('}') {
            ("}}".to_owned(), after)
        } else if let Some(within) = brace.strip_prefix("{{") {
            match within.split_once("}}").filter(|(name, _)| is_a_name(name)) {
                Some((name, after)) => (format!("{{{{{name}}}}}"), after),
                None => (said_as_it_stands("{{"), within),
            }
        } else {
            let within = &brace[1..];

            match within.split_once('}').filter(|(name, _)| is_a_name(name)) {
                Some((name, after)) if given.contains(name) => (format!("{{{{{name}}}}}"), after),
                Some((name, after)) => (format!("{{{name}}}"), after),
                None => (said_as_it_stands("{"), within),
            }
        };

        phrase.push_str(&kept);
        left = after;
    }

    phrase.push_str(left);
    phrase
}

pub fn phrase_saying_every_brace(says: &str) -> String {
    said_as_it_stands(says)
}

pub fn has_a_letter_of_its_own(phrase: &str, is_marked: bool) -> bool {
    let text = Phrase::read(phrase).0.text_alone();
    let shown = if is_marked {
        said_but_for_marks(&text)
    } else {
        text
    };

    shown.chars().any(char::is_alphabetic)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{Keying, has_a_letter_of_its_own, keyed_into, phrase_saying_what_is_written};
    use crate::error::Error;

    fn words(entity: &str, key: &str) -> Keying {
        Keying {
            entity: entity.to_owned(),
            part: "words",
            said_in: "says",
            key_in: "key",
            key: key.to_owned(),
        }
    }

    #[test]
    fn a_key_stands_where_the_words_stood_however_the_scene_spells_them() {
        let scene = "\
# the menu
[entities.play]
name = \"Play\" # what is chosen
words.says = \"Play\" # loud
words.size = 3

[entities.quit]
words = { says = 'Quit', size = 4 }

[entities.about.words]
# below
says = \"\"\"
About\"\"\"

[entities.\"gate/sign\"]
words = { key = \"\", says = \"Gate\" }
";

        let written = keyed_into(
            scene,
            &[
                words("play", "menu.play"),
                words("quit", "menu.quit"),
                words("about", "menu.about"),
                words("gate/sign", "menu.sign"),
            ],
        )
        .expect("written");

        assert_eq!(
            written,
            "\
# the menu
[entities.play]
name = \"Play\" # what is chosen
words.key = \"menu.play\" # loud
words.size = 3

[entities.quit]
words = { key = \"menu.quit\", size = 4 }

[entities.about.words]
# below
key = \"menu.about\"

[entities.\"gate/sign\"]
words = { key = \"menu.sign\", says = \"\" }
"
        );
    }

    #[test]
    fn a_phrase_says_what_the_words_showed_as_they_were_written() {
        let given = BTreeSet::from(["coins".to_owned()]);
        let phrase = |says| phrase_saying_what_is_written(says, &given);

        assert_eq!(phrase("Press {open}"), "Press {open}");
        assert_eq!(phrase("{coins} of {{open}}"), "{{coins}} of {{open}}");
        assert_eq!(phrase("a { b } c {}"), "a {{ b }} c {{}}");
        assert_eq!(phrase("{{ b"), "{{{{ b");
    }

    #[test]
    fn a_name_in_braces_and_a_mark_are_no_letters_of_the_words() {
        assert!(has_a_letter_of_its_own("Play", false));
        assert!(has_a_letter_of_its_own("<b>Play</b>", true));
        assert!(!has_a_letter_of_its_own("{open}: 100", false));
        assert!(!has_a_letter_of_its_own("<b>100</b>", true));
    }

    #[test]
    fn words_a_scene_does_not_hold_take_no_key() {
        assert!(matches!(
            keyed_into("[entities.a]\n", &[words("a", "menu.a")]),
            Err(Error::NoPlaceForAKey { key }) if key == "menu.a"
        ));
    }
}
