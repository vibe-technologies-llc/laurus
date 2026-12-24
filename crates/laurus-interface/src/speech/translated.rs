use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use super::{
    Language, Saying, Speech,
    gettext::{Catalogue, Entry, Worded, told_to_tools},
    language::{Form, forms_in},
    phrase::{NamesNoValue, Phrase},
    vocabulary::{MOST_BYTES_OF_ONE, Said, Wrong},
};

const FOR_NONE: &str = "#zero";

const OF_US: [&str; 6] = [
    "Project-Id-Version",
    "Language",
    "MIME-Version",
    "Content-Type",
    "Content-Transfer-Encoding",
    "Plural-Forms",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    NobodySays,
    OtherForms { are: usize, needed: usize },
    Wrong(Wrong),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Brought {
    pub changes: BTreeMap<String, Said>,
    pub refused: Vec<(String, Refused)>,
    pub unsure: BTreeSet<String>,
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NobodySays => formatter.write_str("is a key no table has"),

            Self::OtherForms { are, needed } => write!(
                formatter,
                "is translated in {are} forms, where the language has {needed}"
            ),

            Self::Wrong(wrong) => wrong.fmt(formatter),
        }
    }
}

fn plainly(saying: &Saying, form: Form) -> Option<String> {
    match saying {
        Saying::Plain(phrase) => Some(phrase.as_written()),
        Saying::Counted { forms, .. } => forms.get(&form).map(Phrase::as_written),
    }
}

const fn is_counted(saying: &Saying) -> bool {
    matches!(saying, Saying::Counted { .. })
}

fn worded(source: &Saying, is_counted: bool) -> Worded {
    let of_many = source.as_written();

    if is_counted {
        Worded {
            says: plainly(source, Form::One).unwrap_or_else(|| of_many.clone()),
            of_many: Some(of_many),
        }
    } else {
        Worded {
            says: of_many,
            of_many: None,
        }
    }
}

pub fn is_the_form_for_none(key: &str) -> bool {
    key.ends_with(FOR_NONE)
}

fn said_for_none(saying: &Saying) -> Option<String> {
    match saying {
        Saying::Plain(_) => None,
        Saying::Counted { forms, .. } => forms.get(&Form::Zero).map(Phrase::as_written),
    }
}

fn counts_for_none_by_itself(language: Language) -> bool {
    forms_in(language).contains(&Form::Zero)
}

fn by_of(source: &Saying) -> Option<String> {
    match source {
        Saying::Counted { by, .. } => by.clone(),
        Saying::Plain(_) => None,
    }
}

fn what_is_wrong_with(text: &str) -> Option<Wrong> {
    if text.len() > MOST_BYTES_OF_ONE {
        return Some(Wrong::TooLong);
    }

    matches!(Phrase::read(text).1, Some(NamesNoValue)).then_some(Wrong::NamesNoValue)
}

fn is_the_same(text: &str, said: Option<String>) -> bool {
    said.is_some_and(|said| said == text || Phrase::read(text).0.as_written() == said)
}

fn is_as_it_was_told(worded: &Worded, form: Form, text: &str) -> bool {
    match (form, &worded.of_many) {
        (Form::One, Some(_)) | (Form::Other, None) => text == worded.says,
        (Form::Other, Some(of_many)) => text == of_many,
        _ => false,
    }
}

fn change_by(
    entry: &Entry,
    language: Language,
    (made_in, source): (Language, &Saying),
    now: Option<&Saying>,
) -> Result<Option<Said>, Refused> {
    if !entry.is_translated() {
        return Ok(None);
    }

    if let Some(wrong) = entry
        .translated
        .iter()
        .find_map(|text| what_is_wrong_with(text))
    {
        return Err(Refused::Wrong(wrong));
    }

    let is_untouched = |form: Form, text: &str| {
        language == made_in && is_as_it_was_told(&entry.worded, form, text)
    };
    let forms = forms_in(language);
    let other_forms = Refused::OtherForms {
        are: entry.translated.len(),
        needed: forms.len(),
    };

    if entry.worded.of_many.is_none() {
        let [text] = &entry.translated[..] else {
            return Err(other_forms);
        };

        return match now {
            Some(_) if is_untouched(Form::Other, text) => Ok(None),
            Some(Saying::Counted { .. }) => Err(other_forms),
            Some(now) if is_the_same(text, plainly(now, Form::Other)) => Ok(None),
            _ => Ok(Some(Said::Plain(text.clone()))),
        };
    }

    if forms.len() != entry.translated.len() {
        return Err(other_forms);
    }

    let given: BTreeMap<Form, String> = forms
        .into_iter()
        .zip(entry.translated.iter().cloned())
        .filter(|(_, text)| !text.is_empty())
        .collect();
    let differ: BTreeMap<Form, String> = given
        .iter()
        .filter(|(form, text)| {
            !now.is_some_and(|now| {
                is_untouched(**form, text) || is_the_same(text, plainly(now, **form))
            })
        })
        .map(|(form, text)| (*form, text.clone()))
        .collect();

    if differ.is_empty() {
        return Ok(None);
    }

    if now.is_some_and(is_counted) {
        return Ok(Some(Said::Counted {
            by: None,
            forms: differ,
        }));
    }

    let mut texts = given.values();

    let first = texts.next();

    if now.is_some() && texts.all(|text| Some(text) == first) {
        return Ok(first.cloned().map(Said::Plain));
    }

    if !given.contains_key(&Form::Other) {
        return Err(Refused::Wrong(Wrong::NoFormForTheOthers));
    }

    Ok(Some(Said::Counted {
        by: by_of(source),
        forms: given,
    }))
}

fn zero_translated_by(
    entry: &Entry,
    is_made_in_it: bool,
    now: Option<&Saying>,
) -> Result<Option<String>, Refused> {
    if !entry.is_translated() {
        return Ok(None);
    }

    let [text] = &entry.translated[..] else {
        return Err(Refused::OtherForms {
            are: entry.translated.len(),
            needed: 1,
        });
    };

    if let Some(wrong) = what_is_wrong_with(text) {
        return Err(Refused::Wrong(wrong));
    }

    let is_untouched = is_made_in_it && now.is_some() && *text == entry.worded.says;
    let is_said_already = is_the_same(text, now.and_then(said_for_none));

    Ok((!is_untouched && !is_said_already).then(|| text.clone()))
}

fn with_the_form_for_none(
    text: String,
    change: Option<&Said>,
    source: &Saying,
    now: Option<&Saying>,
) -> Result<Said, Refused> {
    let (by, mut forms) = match (change, now) {
        (Some(Said::Counted { by, forms }), _) => (by.clone(), forms.clone()),

        (Some(Said::Plain(others)), _) => (by_of(source), [(Form::Other, others.clone())].into()),
        (None, Some(Saying::Counted { .. })) => (None, BTreeMap::new()),

        (None, Some(Saying::Plain(others))) => {
            (by_of(source), [(Form::Other, others.as_written())].into())
        }

        (None, None) => return Err(Refused::Wrong(Wrong::NoFormForTheOthers)),
    };

    forms.insert(Form::Zero, text);

    Ok(Said::Counted { by, forms })
}

fn remembers(entry: &mut Entry, before: &Entry) {
    entry.notes.clone_from(&before.notes);

    if before.is_fuzzy
        && !entry.is_translated()
        && before.translated.len() == entry.translated.len()
    {
        entry.translated.clone_from(&before.translated);
    }

    if entry.translated != before.translated || !entry.is_translated() {
        return;
    }

    if entry.worded != before.worded {
        entry.is_fuzzy = true;
        entry.worded_before = Some(before.worded.clone());
    } else if before.is_fuzzy {
        entry.is_fuzzy = true;
        entry.worded_before.clone_from(&before.worded_before);
    }
}

impl Speech {
    fn said_by_the_game_in(&self, language: Language, key: &str) -> Option<&Saying> {
        let (_, tongue) = self.held.tongue(language)?;

        tongue
            .of_the_game
            .iter()
            .find_map(|vocabulary| vocabulary.says(key))
    }

    fn entry_for(&self, language: Language, key: &str) -> Option<Entry> {
        let (_, source) = self.saying(key)?;
        let now = self.said_by_the_game_in(language, key);

        let is_counted = is_counted(source) || now.is_some_and(is_counted);
        let forms = if is_counted {
            forms_in(language)
        } else {
            vec![Form::Other]
        };

        Some(Entry {
            key: key.to_owned(),
            worded: worded(source, is_counted),
            translated: forms
                .into_iter()
                .map(|form| now.and_then(|now| plainly(now, form)).unwrap_or_default())
                .collect(),
            ..Entry::default()
        })
    }

    fn entry_for_none(&self, language: Language, key: &str) -> Option<Entry> {
        let marked = format!("{key}{FOR_NONE}");

        if counts_for_none_by_itself(language) || self.saying(&marked).is_some() {
            return None;
        }

        let (_, source) = self.saying(key)?;
        let of_source = said_for_none(source);
        let now = self
            .said_by_the_game_in(language, key)
            .and_then(said_for_none);

        (of_source.is_some() || now.is_some()).then(|| Entry {
            key: marked,
            worded: Worded {
                says: of_source.unwrap_or_else(|| source.as_written()),
                of_many: None,
            },
            translated: vec![now.unwrap_or_default()],
            ..Entry::default()
        })
    }

    fn key_it_is_the_form_for_none_of<'a>(
        &self,
        language: Language,
        marked: &'a str,
    ) -> Option<&'a str> {
        marked.strip_suffix(FOR_NONE).filter(|key| {
            !counts_for_none_by_itself(language)
                && self.saying(marked).is_none()
                && self.saying(key).is_some()
        })
    }

    fn says_already(&self, language: Language, told_as: &str) -> bool {
        if self.said_by_the_game_in(language, told_as).is_some() {
            return true;
        }

        self.key_it_is_the_form_for_none_of(language, told_as)
            .and_then(|key| self.said_by_the_game_in(language, key))
            .and_then(said_for_none)
            .is_some()
    }

    pub fn taken_out(
        &self,
        language: Language,
        of: &str,
        keys: &[String],
        before: Option<&Catalogue>,
    ) -> Catalogue {
        let as_it_is_made = self.speaking(None);
        let known: BTreeMap<&str, &Entry> = before
            .iter()
            .flat_map(|before| &before.entries)
            .map(|entry| (entry.key.as_str(), entry))
            .collect();

        let entries = keys
            .iter()
            .flat_map(|key| {
                as_it_is_made
                    .entry_for(language, key)
                    .into_iter()
                    .chain(as_it_is_made.entry_for_none(language, key))
            })
            .map(|mut entry| {
                if let Some(before) = known.get(entry.key.as_str()) {
                    remembers(&mut entry, before);
                }

                entry
            })
            .collect();

        let says = [
            of.lines().next().unwrap_or_default(),
            language,
            "1.0",
            "text/plain; charset=UTF-8",
            "8bit",
            &told_to_tools(language),
        ];
        let of_others = before
            .iter()
            .flat_map(|before| &before.head)
            .filter(|(name, _)| !OF_US.contains(&name.as_str()))
            .cloned();

        Catalogue {
            head: OF_US
                .into_iter()
                .zip(says)
                .map(|(name, says)| (name.to_owned(), says.to_owned()))
                .chain(of_others)
                .collect(),
            notes: before
                .map(|before| before.notes.clone())
                .unwrap_or_default(),
            entries,
        }
    }

    pub fn keys_that_would_be_lost(&self, language: Language, catalogue: &Catalogue) -> usize {
        let Brought {
            changes,
            refused,
            unsure,
        } = self.brought_in(language, catalogue);
        let of_keys_there_are = refused
            .iter()
            .filter(|(_, refused)| *refused != Refused::NobodySays);
        let beside_words_there_are = unsure
            .iter()
            .filter(|key| self.speaking(None).says_already(language, key));

        changes.len() + of_keys_there_are.count() + beside_words_there_are.count()
    }

    pub fn brought_in(&self, language: Language, catalogue: &Catalogue) -> Brought {
        let as_it_is_made = self.speaking(None);
        let mut brought = Brought::default();
        let mut for_none = Vec::new();

        for entry in &catalogue.entries {
            let key = &entry.key;

            if let Some(of) = as_it_is_made.key_it_is_the_form_for_none_of(language, key) {
                for_none.push((of, entry));

                continue;
            }

            let now = self.said_by_the_game_in(language, key);

            let change = as_it_is_made
                .saying(key)
                .ok_or(Refused::NobodySays)
                .and_then(|source| change_by(entry, language, source, now));

            match change {
                Ok(None) => {}

                Ok(Some(_)) if entry.is_fuzzy => {
                    brought.unsure.insert(key.clone());
                }

                Ok(Some(said)) => {
                    brought.changes.insert(key.clone(), said);
                }

                Err(_) if entry.is_fuzzy => {
                    brought.unsure.insert(key.clone());
                }

                Err(refused) => brought.refused.push((key.clone(), refused)),
            }
        }

        for (key, entry) in for_none {
            let Some((made_in, source)) = as_it_is_made.saying(key) else {
                continue;
            };
            let now = self.said_by_the_game_in(language, key);

            let change = zero_translated_by(entry, language == made_in, now).and_then(|text| {
                text.map(|text| with_the_form_for_none(text, brought.changes.get(key), source, now))
                    .transpose()
            });

            match change {
                Ok(None) => {}

                Ok(Some(_)) | Err(_)
                    if entry.is_fuzzy || (now.is_none() && brought.unsure.contains(key)) =>
                {
                    brought.unsure.insert(entry.key.clone());
                }

                Ok(Some(said)) => {
                    brought.changes.insert(key.to_owned(), said);
                }

                Err(refused) => brought.refused.push((entry.key.clone(), refused)),
            }
        }

        brought
    }
}

#[cfg(test)]
mod tests;
