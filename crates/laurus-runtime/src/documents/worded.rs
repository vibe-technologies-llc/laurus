use laurus_interface::{Gap, Language, Wrong};
use serde::Serialize;
use serde_json::json;

use super::{Document, Names, named};
use crate::{
    error::Result,
    speech::tables::{Lacking, LookedThrough, Unasked, Unlettered, WordTables},
};

#[derive(Serialize)]
struct Worded<'a> {
    lacking: usize,
    languages: Vec<String>,
    findings: Vec<Entry>,
    not_looked_at: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    unasked: Option<Vec<AskedByNothing>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unlettered: Option<Vec<WithoutAFont>>,
}

#[derive(Serialize)]
struct AskedByNothing {
    kind: &'static str,
    fails: bool,
    table: String,
    key: String,
    said: String,
}

#[derive(Serialize)]
struct WithoutAFont {
    kind: &'static str,
    fails: bool,
    language: String,
    script: &'static str,
    letters: Vec<String>,
    more: usize,
    table: String,
    key: String,
    said: String,
}

#[derive(Serialize)]
struct Entry {
    kind: &'static str,
    fails: bool,
    language: String,
    table: String,
    key: String,
    #[serde(flatten)]
    names: Names,
    said: String,
}

fn of_the_wrong(wrong: Wrong) -> &'static str {
    match wrong {
        Wrong::NoText => "no_text",
        Wrong::NoFormForTheOthers => "no_form_for_the_others",
        Wrong::NamesNoValue => "names_no_value",
        Wrong::CountsWhatIsNoName => "counts_what_is_no_name",
        Wrong::SaidTwice => "said_twice",
        Wrong::TooLong => "too_long",
        Wrong::TooDeep => "too_deep",
    }
}

fn beside_of(name: &str, beside: Language) -> Names {
    named([("name", json!(name)), ("beside", json!(beside.to_string()))])
}

fn of_the_gap(gap: &Gap) -> (&'static str, Names) {
    match gap {
        Gap::Missing { instead } => ("missing", named([("instead", json!(instead.to_string()))])),
        Gap::WithoutForm { form } => ("without_form", named([("form", json!(form.name()))])),
        Gap::NamesAlone { name, beside } => ("names_alone", beside_of(name, beside)),
        Gap::LeavesOut { name, beside } => ("leaves_out", beside_of(name, beside)),
        Gap::MarksDiffer { beside } => (
            "marks_differ",
            named([("beside", json!(beside.to_string()))]),
        ),
        Gap::Wrong(wrong) => ("wrong", named([("wrong", json!(of_the_wrong(*wrong)))])),
    }
}

fn entry_of(lacking: &Lacking) -> Entry {
    let (kind, names) = of_the_gap(&lacking.what.gap);

    Entry {
        kind,
        fails: true,
        language: lacking.what.language.to_string(),
        table: lacking.file.clone(),
        key: lacking.what.key.clone(),
        names,
        said: lacking.what.to_string(),
    }
}

fn entry_of_the_unasked(unasked: &Unasked) -> AskedByNothing {
    AskedByNothing {
        kind: "unasked",
        fails: false,
        table: unasked.file.clone(),
        key: unasked.key.clone(),
        said: unasked.to_string(),
    }
}

fn entry_of_the_unlettered(unlettered: &Unlettered) -> WithoutAFont {
    WithoutAFont {
        kind: "unlettered",
        fails: false,
        language: unlettered.language.to_string(),
        script: unlettered.script,
        letters: unlettered.letters.iter().map(char::to_string).collect(),
        more: unlettered.more,
        table: unlettered.file.clone(),
        key: unlettered.key.clone(),
        said: unlettered.to_string(),
    }
}

impl WordTables {
    fn worded<'a>(&self, lacking: &[Lacking], not_looked_at: &'a [String]) -> Worded<'a> {
        Worded {
            lacking: lacking.len(),
            languages: self
                .languages()
                .into_iter()
                .map(|language| language.to_string())
                .collect(),
            findings: lacking.iter().map(entry_of).collect(),
            not_looked_at,
            unasked: None,
            unlettered: None,
        }
    }

    pub fn document(&self, lacking: &[Lacking], not_looked_at: &[String]) -> Result<Document> {
        Document::of(self.worded(lacking, not_looked_at))
    }

    pub fn document_of(&self, found: &LookedThrough) -> Result<Document> {
        let LookedThrough {
            lacking,
            unasked,
            unlettered,
            not_looked_at,
        } = found;

        Document::of(Worded {
            unasked: Some(unasked.iter().map(entry_of_the_unasked).collect()),
            unlettered: Some(unlettered.iter().map(entry_of_the_unlettered).collect()),
            ..self.worded(lacking, not_looked_at)
        })
    }
}
