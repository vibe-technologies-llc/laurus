pub mod gettext;
pub mod given;
pub mod keyed;
pub mod keys;
pub mod language;
pub mod made_up;
mod phrase;
pub mod translated;
mod vocabulary;

use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    fmt,
    sync::Arc,
};

use bevy_ecs::resource::Resource;

pub use self::vocabulary::{
    Fault, KIND, MOST_BYTES_OF_ONE, MOST_BYTES_OF_WORDS, Said, Saying, Vocabulary, Wrong,
};
use self::{
    given::{Given, Values},
    keys::{KeysOf, Named, Writing, none_of_the_keys},
    language::{
        ENGLISH, Form, form_of, forms_in, is_written_from_right_to_left, number_in, running_as,
        set_apart,
    },
    made_up::MadeUp,
    phrase::{Phrase, Piece},
};
use crate::{
    faces::is_built_in_or_of,
    marked::{MOST_COLOURS, Marking, Named as NamedColours, marks_in},
};

pub const OF_THE_ENGINE: &str = "engine.";

pub type Language = &'static str;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tongue {
    pub language: Language,
    pub of_the_game: Vec<Arc<Vocabulary>>,
    pub of_the_engine: Option<Arc<Vocabulary>>,
}

#[derive(Debug, Default)]
struct Held {
    tongues: Vec<Tongue>,
    made_in: Option<Language>,
    fonts: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Resource)]
pub struct Speech {
    held: Arc<Held>,
    order: Arc<[usize]>,
    asked: Option<Language>,
    language: Language,
    laid_as: Language,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lack {
    SaidIn {
        language: Language,
        instead: Language,
    },
    Nowhere,
    Ungiven {
        name: String,
    },
    MakesNoSense,
    Mark {
        mark: String,
    },
    NoColours,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unsaid {
    pub key: String,
    pub lacks: Lack,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub says: Option<String>,
    pub lacks: Vec<Lack>,
    pub named: Named,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gap {
    Missing { instead: Language },
    WithoutForm { form: Form },
    NamesAlone { name: String, beside: Language },
    LeavesOut { name: String, beside: Language },
    MarksDiffer { beside: Language },
    Wrong(Wrong),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Incomplete {
    pub language: Language,
    pub key: String,
    pub gap: Gap,
}

impl Default for Speech {
    fn default() -> Self {
        Self {
            held: Arc::default(),
            order: Arc::default(),
            asked: None,
            language: ENGLISH,
            laid_as: ENGLISH,
        }
    }
}

impl PartialEq for Speech {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.held, &other.held)
            && self.asked == other.asked
            && self.language == other.language
            && self.laid_as == other.laid_as
    }
}

impl fmt::Display for Unsaid {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let key = &self.key;

        match &self.lacks {
            Lack::SaidIn { language, instead } => write!(
                formatter,
                "no table of `{language}` says `{key}`, which is shown in `{instead}`"
            ),
            Lack::Nowhere => write!(
                formatter,
                "no table says `{key}`, which is shown as it is written"
            ),

            Lack::Ungiven { name } => {
                write!(
                    formatter,
                    "`{key}` names the value `{name}`, which is not given"
                )
            }

            Lack::Mark { mark } if key.is_empty() => write!(
                formatter,
                "words have the mark `{mark}`, which is not understood and is shown as it is written"
            ),

            Lack::Mark { mark } => write!(
                formatter,
                "`{key}` has the mark `{mark}`, which is not understood and is shown as it is written"
            ),

            Lack::NoColours => write!(
                formatter,
                "the colours of `{key}` make no sense, a line each as `warn = [1, 0.4, 0.2]`, at most {MOST_COLOURS}"
            ),

            Lack::MakesNoSense => write!(
                formatter,
                "the values given to `{key}` make no sense, a line each as `coins = 3`"
            ),
        }
    }
}

impl fmt::Display for Incomplete {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { language, key, gap } = self;

        match gap {
            Gap::Missing { instead } => {
                write!(
                    formatter,
                    "`{key}` is said in `{instead}` and not in `{language}`"
                )
            }

            Gap::WithoutForm { form } => write!(
                formatter,
                "`{key}` in `{language}` has no form called {}, which that language counts by",
                form.name()
            ),
            Gap::NamesAlone { name, beside } => write!(
                formatter,
                "`{key}` in `{language}` names the value `{name}`, which it does not in `{beside}`"
            ),
            Gap::LeavesOut { name, beside } => write!(
                formatter,
                "`{key}` in `{language}` leaves out the value `{name}`, which it names in `{beside}`"
            ),
            Gap::MarksDiffer { beside } => write!(
                formatter,
                "`{key}` in `{language}` is not marked as it is in `{beside}`"
            ),
            Gap::Wrong(wrong) => write!(formatter, "`{key}` in `{language}` {wrong}"),
        }
    }
}

impl Tongue {
    fn has_words_of_the_game(&self) -> bool {
        self.of_the_game
            .iter()
            .flat_map(|vocabulary| vocabulary.keys())
            .any(|key| !key.starts_with(OF_THE_ENGINE))
    }

    fn says(&self, key: &str) -> Option<&Saying> {
        self.of_the_game
            .iter()
            .chain(&self.of_the_engine)
            .find_map(|vocabulary| vocabulary.says(key))
    }

    fn keys_of_the_game(&self) -> impl Iterator<Item = &str> {
        self.of_the_game
            .iter()
            .flat_map(|vocabulary| vocabulary.keys())
            .filter(|key| !key.starts_with(OF_THE_ENGINE))
    }
}

fn names_in(saying: &Saying) -> BTreeSet<&str> {
    saying
        .phrases()
        .into_iter()
        .flat_map(Phrase::names)
        .collect()
}

fn names_of_the_rest_in(saying: &Saying) -> BTreeSet<&str> {
    match saying {
        Saying::Plain(phrase) => Some(phrase),
        Saying::Counted { forms, .. } => forms.get(&Form::Other),
    }
    .into_iter()
    .flat_map(Phrase::names)
    .collect()
}

fn marks_of(saying: &Saying) -> BTreeSet<String> {
    saying
        .phrases()
        .into_iter()
        .flat_map(|phrase| marks_in(&phrase.as_written()))
        .collect()
}

fn phrase_for<'a>(language: Language, saying: &'a Saying, values: &Values) -> Option<&'a Phrase> {
    let forms = match saying {
        Saying::Plain(phrase) => return Some(phrase),
        Saying::Counted { forms, .. } => forms,
    };
    let is_a_number = |name: &str| matches!(values.get(name), Some(Given::Number(_)));

    let form = saying
        .counted_by(is_a_number)
        .and_then(|name| values.get(name))
        .map_or(Form::Other, |given| match given {
            Given::Number(number) if number.is == 0.0 && forms.contains_key(&Form::Zero) => {
                Form::Zero
            }

            Given::Number(number) => form_of(language, number),
            Given::Text(_) => Form::Other,
        });

    forms.get(&form).or_else(|| forms.get(&Form::Other))
}

fn said_with(
    (language, made_up): (Language, Option<MadeUp>),
    saying: &Saying,
    values: &Values,
    keys: KeysOf<'_>,
    mut marking: Option<&mut Marking<'_>>,
) -> Answer {
    let Some(phrase) = phrase_for(language, saying, values) else {
        return Answer::default();
    };

    let laid_as = made_up.map_or(language, MadeUp::language);
    let pieces = made_up.map_or_else(
        || Cow::Borrowed(phrase.pieces()),
        |made_up| Cow::Owned(made_up.says(phrase)),
    );
    let mut lacks = Vec::new();
    let mut writing = Writing::default();

    for piece in pieces.iter() {
        match piece {
            Piece::Text(text) => match &mut marking {
                Some(marking) => marking.reads(text, |text, style| {
                    writing.styles(style);
                    writing.writes(text);
                }),
                None => writing.writes(text),
            },

            Piece::Value(name) => match values.get(name) {
                Some(Given::Number(number)) => writing.writes(&number_in(language, number)),
                Some(Given::Text(text)) => writing.writes(&set_apart(laid_as, text)),

                None => match keys(name) {
                    Some(shows) => writing.names(&shows),

                    None => {
                        writing.writes(&format!("{{{name}}}"));
                        lacks.push(Lack::Ungiven { name: name.clone() });
                    }
                },
            },
        }
    }

    let (says, named) = writing.laid_within(|says| running_as(laid_as, says));

    Answer {
        says: Some(says),
        lacks,
        named,
    }
}

impl Held {
    fn tongue(&self, language: Language) -> Option<(usize, &Tongue)> {
        self.tongues
            .iter()
            .enumerate()
            .find(|(_, tongue)| tongue.language == language)
    }

    fn order_after(&self, asked: Option<Language>) -> Arc<[usize]> {
        let mut order: Vec<usize> = [asked, self.made_in, Some(ENGLISH)]
            .into_iter()
            .flatten()
            .filter_map(|language| self.tongue(language))
            .map(|(place, _)| place)
            .chain(0..self.tongues.len())
            .collect();
        let mut passed = BTreeSet::new();

        order.retain(|place| passed.insert(*place));

        order.into()
    }
}

impl Speech {
    pub fn of(
        tongues: Vec<Tongue>,
        made_in: Option<Language>,
        fonts: BTreeMap<String, String>,
    ) -> Self {
        let held = Arc::new(Held {
            tongues,
            made_in,
            fonts,
        });

        Self {
            held,
            ..Self::default()
        }
        .speaking(None)
    }

    #[must_use]
    pub fn speaking(&self, asked: Option<Language>) -> Self {
        let mut speech = Self {
            held: Arc::clone(&self.held),
            order: self.held.order_after(asked),
            asked,
            language: ENGLISH,
            laid_as: ENGLISH,
        };

        if let Some(language) = speech.spoken_by_the_game() {
            speech.language = language;
            speech.laid_as = speech.laid_as_one_of(language);
        }

        speech
    }

    fn made_up(&self) -> Option<MadeUp> {
        self.asked.and_then(MadeUp::named)
    }

    fn laid_as_one_of(&self, language: Language) -> Language {
        self.made_up().map_or(language, MadeUp::language)
    }

    fn spoken_by_the_game(&self) -> Option<Language> {
        self.in_order()
            .find(|tongue| tongue.has_words_of_the_game())
            .map(|tongue| tongue.language)
    }

    #[must_use]
    pub fn as_it_says(&self, key: &str) -> Self {
        let Some((language, _)) = self.saying(key) else {
            return self.clone();
        };

        Self {
            language,
            laid_as: self.laid_as_one_of(language),
            ..self.clone()
        }
    }

    pub const fn asked(&self) -> Option<Language> {
        self.asked
    }

    pub const fn language(&self) -> Language {
        self.language
    }

    pub fn runs_left(&self) -> bool {
        is_written_from_right_to_left(self.laid_as)
    }

    pub fn fonts(&self) -> &BTreeMap<String, String> {
        &self.held.fonts
    }

    pub fn has_a_font_for(&self, letter: char) -> bool {
        is_built_in_or_of(letter, self.fonts())
    }

    pub fn languages_of_the_game(&self) -> Vec<Language> {
        self.held
            .tongues
            .iter()
            .filter(|tongue| tongue.has_words_of_the_game())
            .map(|tongue| tongue.language)
            .collect()
    }

    pub fn keys_said_by_the_game(&self) -> BTreeSet<&str> {
        self.held
            .tongues
            .iter()
            .flat_map(|tongue| &tongue.of_the_game)
            .flat_map(|vocabulary| vocabulary.keys())
            .collect()
    }

    pub fn keys(&self) -> BTreeSet<&str> {
        self.held
            .tongues
            .iter()
            .flat_map(Tongue::keys_of_the_game)
            .collect()
    }

    fn in_order(&self) -> impl Iterator<Item = &Tongue> {
        self.order
            .iter()
            .filter_map(|place| self.held.tongues.get(*place))
    }

    pub fn saying(&self, key: &str) -> Option<(Language, &Saying)> {
        self.in_order()
            .find_map(|tongue| Some((tongue.language, tongue.says(key)?)))
    }

    pub fn saying_in(&self, language: Language, key: &str) -> Option<&Saying> {
        let (_, tongue) = self.held.tongue(language)?;

        tongue
            .of_the_game
            .iter()
            .find_map(|vocabulary| vocabulary.says(key))
    }

    pub fn made_in(&self) -> Language {
        self.held.made_in.unwrap_or(ENGLISH)
    }

    pub fn says(&self, key: &str, values: &Values) -> Answer {
        self.says_naming(key, values, &none_of_the_keys)
    }

    pub fn says_without_marks(&self, key: &str, values: &Values) -> Answer {
        let mut marking = Marking::over(NamedColours::Unknown);

        self.says_marked(key, values, &none_of_the_keys, Some(&mut marking))
    }

    pub fn says_naming(&self, key: &str, values: &Values, keys: KeysOf<'_>) -> Answer {
        self.says_marked(key, values, keys, None)
    }

    pub fn says_marked(
        &self,
        key: &str,
        values: &Values,
        keys: KeysOf<'_>,
        marking: Option<&mut Marking<'_>>,
    ) -> Answer {
        let Some((language, saying)) = self.saying(key) else {
            return Answer {
                lacks: vec![Lack::Nowhere],
                ..Answer::default()
            };
        };

        let made_up = self.made_up();
        let mut answer = said_with((language, made_up), saying, values, keys, marking);

        let asked = self
            .asked
            .filter(|_| made_up.is_none())
            .unwrap_or(self.language);

        if language != asked && self.is_spoken_beside(asked, key) {
            answer.lacks.push(Lack::SaidIn {
                language: asked,
                instead: language,
            });
        }

        answer
    }

    fn is_spoken_beside(&self, language: Language, key: &str) -> bool {
        self.held.tongue(language).is_some_and(|(_, tongue)| {
            if key.starts_with(OF_THE_ENGINE) {
                tongue.of_the_engine.is_some()
            } else {
                tongue.has_words_of_the_game()
            }
        })
    }

    pub fn incomplete(&self) -> Vec<Incomplete> {
        let as_it_is_made = self.speaking(None);
        let keys = self.keys();

        self.held
            .tongues
            .iter()
            .flat_map(|tongue| {
                let wrong = tongue
                    .of_the_game
                    .iter()
                    .flat_map(|vocabulary| vocabulary.faults())
                    .map(|fault| Incomplete {
                        language: tongue.language,
                        key: fault.key.clone(),
                        gap: Gap::Wrong(fault.wrong),
                    });
                let gaps = keys
                    .iter()
                    .filter(|_| tongue.has_words_of_the_game())
                    .flat_map(|key| as_it_is_made.gaps_of(tongue, key));

                wrong.chain(gaps).collect::<Vec<_>>()
            })
            .collect()
    }

    fn gaps_of(&self, tongue: &Tongue, key: &str) -> Vec<Incomplete> {
        let gap = |gap| Incomplete {
            language: tongue.language,
            key: key.to_owned(),
            gap,
        };
        let Some((beside, source)) = self.saying(key) else {
            return Vec::new();
        };

        let Some(saying) = tongue.says(key) else {
            return vec![gap(Gap::Missing { instead: beside })];
        };

        let lacking: Vec<Form> = match saying {
            Saying::Plain(_) => Vec::new(),
            Saying::Counted { forms, .. } => forms_in(tongue.language)
                .into_iter()
                .filter(|form| !forms.contains_key(form))
                .collect(),
        };
        let named = |name: &str| name.to_owned();
        let alone: BTreeSet<String> = names_in(saying)
            .difference(&names_in(source))
            .copied()
            .map(named)
            .collect();
        let left_out: BTreeSet<String> = names_of_the_rest_in(source)
            .difference(&names_of_the_rest_in(saying))
            .copied()
            .map(named)
            .collect();

        let is_marked_otherwise = marks_of(saying) != marks_of(source);

        lacking
            .into_iter()
            .map(|form| Gap::WithoutForm { form })
            .chain(
                alone
                    .into_iter()
                    .map(|name| Gap::NamesAlone { name, beside }),
            )
            .chain(
                left_out
                    .into_iter()
                    .map(|name| Gap::LeavesOut { name, beside }),
            )
            .chain(is_marked_otherwise.then_some(Gap::MarksDiffer { beside }))
            .map(gap)
            .collect()
    }
}

#[cfg(test)]
mod tests;
