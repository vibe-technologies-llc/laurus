use std::ops::Range;

use bevy_ecs::{resource::Resource, world::World};

use super::phrase::is_a_name;
use crate::emphasis::{Emphasis, Emphasised};

const OPENS: char = '\u{2068}';
const CLOSES: char = '\u{2069}';
const NEVER_BROKEN: char = '\u{a0}';

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum Around {
    #[default]
    Nothing,
    Cap,
    Disc,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shows {
    pub letters: String,
    pub around: Around,
    pub called: String,
}

#[derive(Clone, Copy, Debug, Resource)]
pub struct Keys(pub fn(&World, &str) -> Option<Vec<Shows>>);

pub type KeysOf<'a> = &'a dyn Fn(&str) -> Option<Vec<Shows>>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Named {
    pub emphasised: Emphasised,
    pub aloud: Option<String>,
}

#[derive(Default)]
pub struct Writing {
    pub shown: String,
    aloud: Option<String>,
    around: Vec<(Range<usize>, Around)>,
}

pub fn none_of_the_keys(_: &str) -> Option<Vec<Shows>> {
    None
}

impl Writing {
    pub fn writes(&mut self, text: &str) {
        self.shown.push_str(text);

        if let Some(aloud) = &mut self.aloud {
            aloud.push_str(text);
        }
    }

    pub fn names(&mut self, keys: &[Shows]) {
        let called: Vec<&str> = keys.iter().map(|key| key.called.as_str()).collect();
        let before = &self.shown;

        self.aloud
            .get_or_insert_with(|| before.clone())
            .push_str(&called.join(" "));
        self.shown.push(OPENS);

        for (at, key) in keys.iter().enumerate() {
            if at > 0 {
                self.shown.push(NEVER_BROKEN);
            }

            let from = self.shown.len();
            let letters = key.letters.replace(' ', &NEVER_BROKEN.to_string());

            if key.around == Around::Nothing {
                self.shown.push_str(&letters);
            } else {
                self.shown
                    .extend([NEVER_BROKEN.to_string(), letters, NEVER_BROKEN.to_string()]);
                self.around.push((from..self.shown.len(), key.around));
            }
        }

        self.shown.push(CLOSES);
    }

    pub fn laid_within(self, whole: impl FnOnce(String) -> String) -> (String, Named) {
        let long = self.shown.len();
        let shown = whole(self.shown);

        let moved = shown.len() - long;

        let mut spans = Vec::new();
        let mut from = 0;

        for (range, around) in self.around {
            let [starts, ends] = [range.start, range.end].map(|at| at + moved);

            spans.push((&shown[from..starts], Emphasis::default()));
            spans.push((
                &shown[starts..ends],
                Emphasis {
                    around,
                    ..Emphasis::default()
                },
            ));
            from = ends;
        }

        let (_, emphasised) = Emphasised::read(spans);

        let named = Named {
            emphasised,
            aloud: self.aloud,
        };

        (shown, named)
    }
}

pub fn named_within(says: &str, keys: KeysOf<'_>) -> Option<(String, Named)> {
    if !says.contains('{') {
        return None;
    }

    let mut writing = Writing::default();
    let mut left = says;
    let mut names_one = false;

    while let Some(at) = left.find('{') {
        let (before, brace) = left.split_at(at);
        let is_meant = brace.starts_with("{{");

        let named = brace[if is_meant { 2 } else { 1 }..]
            .split_once(if is_meant { "}}" } else { "}" })
            .filter(|(name, _)| is_a_name(name))
            .and_then(|(name, after)| Some((name, after, keys(name)?)));

        writing.writes(before);

        let Some((name, after, shows)) = named else {
            let twice = usize::from(is_meant) + 1;

            writing.writes(&brace[..twice]);
            left = &brace[twice..];

            continue;
        };

        if is_meant {
            writing.writes(&format!("{{{name}}}"));
        } else {
            writing.names(&shows);
        }

        names_one = true;
        left = after;
    }

    writing.writes(left);

    names_one.then(|| writing.laid_within(|shown| shown))
}

#[cfg(test)]
mod tests {
    use super::{Around, Shows, named_within};

    fn keys(name: &str) -> Option<Vec<Shows>> {
        (name == "open").then(|| {
            vec![Shows {
                letters: "Left Shift".to_owned(),
                around: Around::Cap,
                called: "Left Shift".to_owned(),
            }]
        })
    }

    #[test]
    fn a_name_in_braces_that_is_an_action_is_its_key_and_every_other_brace_is_left() {
        let (shown, named) = named_within("Hold {open}, {who} {}", &keys).expect("one is named");

        assert_eq!(
            shown,
            "Hold \u{2068}\u{a0}Left\u{a0}Shift\u{a0}\u{2069}, {who} {}"
        );
        assert_eq!(named.aloud.as_deref(), Some("Hold Left Shift, {who} {}"));

        let around: Vec<_> = named
            .emphasised
            .within(&shown, 0..shown.len())
            .into_iter()
            .filter(|(_, emphasis)| emphasis.around == Around::Cap)
            .map(|(range, _)| &shown[range])
            .collect();

        assert_eq!(around, ["\u{a0}Left\u{a0}Shift\u{a0}"]);
    }

    #[test]
    fn a_brace_written_twice_around_an_action_is_meant() {
        let (shown, _) = named_within("Write {{open}} for {open}", &keys).expect("one is named");

        assert!(shown.starts_with("Write {open} for \u{2068}"), "{shown}");

        for as_written in ["{who}", "{{who}}", "{", "a { b", "{{open}", "", "plain"] {
            assert_eq!(named_within(as_written, &keys), None, "{as_written}");
        }
    }
}
