use std::ops::Range;

use bevy_ecs::{resource::Resource, world::World};

use super::phrase::is_a_name;
use crate::{
    emphasis::{Emphasis, Emphasised},
    marked::Marking,
};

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
    spans: Vec<(Range<usize>, Emphasis)>,
    style: Emphasis,
}

pub fn none_of_the_keys(_: &str) -> Option<Vec<Shows>> {
    None
}

impl Writing {
    pub const fn styles(&mut self, style: Emphasis) {
        self.style = style;
    }

    fn marks_from(&mut self, from: usize, emphasis: Emphasis) {
        if emphasis != Emphasis::default() && self.shown.len() > from {
            self.spans.push((from..self.shown.len(), emphasis));
        }
    }

    pub fn writes(&mut self, text: &str) {
        let from = self.shown.len();

        self.shown.push_str(text);
        self.marks_from(from, self.style);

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

        let starts = self.shown.len();

        self.shown.push(OPENS);

        self.marks_from(starts, self.style);

        for (at, key) in keys.iter().enumerate() {
            if at > 0 {
                let between = self.shown.len();

                self.shown.push(NEVER_BROKEN);
                self.marks_from(between, self.style);
            }

            let from = self.shown.len();
            let letters = key.letters.replace(' ', &NEVER_BROKEN.to_string());

            if key.around == Around::Nothing {
                self.shown.push_str(&letters);
                self.marks_from(from, self.style);
            } else {
                self.shown
                    .extend([NEVER_BROKEN.to_string(), letters, NEVER_BROKEN.to_string()]);
                self.marks_from(
                    from,
                    Emphasis {
                        around: key.around,
                        ..self.style
                    },
                );
            }
        }

        let ends = self.shown.len();

        self.shown.push(CLOSES);
        self.marks_from(ends, self.style);
    }

    pub fn laid_within(self, whole: impl FnOnce(String) -> String) -> (String, Named) {
        let long = self.shown.len();
        let shown = whole(self.shown);

        let moved = shown.len() - long;

        let mut spans = Vec::new();
        let mut from = 0;

        for (range, emphasis) in self.spans {
            let [starts, ends] = [range.start, range.end].map(|at| at + moved);

            spans.push((&shown[from..starts], Emphasis::default()));
            spans.push((&shown[starts..ends], emphasis));
            from = ends;
        }

        spans.push((&shown[from..], Emphasis::default()));

        let (_, emphasised) = Emphasised::read(spans);

        let named = Named {
            emphasised,
            aloud: self.aloud,
        };

        (shown, named)
    }
}

fn writes_naming(writing: &mut Writing, says: &str, keys: KeysOf<'_>) -> bool {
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

    names_one
}

pub fn named_within(says: &str, keys: KeysOf<'_>) -> Option<(String, Named)> {
    if !says.contains('{') {
        return None;
    }

    let mut writing = Writing::default();

    writes_naming(&mut writing, says, keys).then(|| writing.laid_within(|shown| shown))
}

pub fn marked_within(says: &str, keys: KeysOf<'_>, marking: &mut Marking<'_>) -> (String, Named) {
    let mut writing = Writing::default();

    marking.reads(says, |text, style| {
        writing.styles(style);
        writes_naming(&mut writing, text, keys);
    });

    writing.laid_within(|shown| shown)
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
