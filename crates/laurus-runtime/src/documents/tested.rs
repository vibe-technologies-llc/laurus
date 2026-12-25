use laurus_script::Claimed;
use serde::Serialize;
use serde_json::json;

use super::{Document, Names, named};
use crate::{
    error::Result,
    rehearsal::{Came, Fell, Rehearsed},
};

#[derive(Serialize)]
struct Tested {
    failed: usize,
    passed_over: usize,
    of: usize,
    tests: Vec<Case>,
}

#[derive(Serialize)]
struct Case {
    file: String,
    case: Option<String>,
    holds: bool,
    seconds: f64,
    printed: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    passed_over: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fell: Option<Fallen>,
}

#[derive(Serialize)]
struct Fallen {
    #[serde(flatten)]
    what: Names,
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    column: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    seconds: Option<f64>,
    said: String,
}

fn of_the_claim(claimed: &Claimed) -> Names {
    match claimed {
        Claimed::NotSo => named([("claimed", json!("not_so"))]),
        Claimed::Another { found, wanted } => named([
            ("claimed", json!("another")),
            ("found", json!(found)),
            ("wanted", json!(wanted)),
        ]),
        Claimed::TooFar {
            found,
            wanted,
            within,
        } => named([
            ("claimed", json!("too_far")),
            ("found", json!(found)),
            ("wanted", json!(wanted)),
            ("within", json!(within)),
        ]),

        Claimed::NeverSo { waited } => {
            named([("claimed", json!("never_so")), ("waited", json!(waited))])
        }
    }
}

fn of_the_fell(fell: &Fell) -> Names {
    let (kind, mut names) = match fell {
        Fell::NotRead { .. } => ("not_read", Names::new()),
        Fell::NotBegun { .. } => ("not_begun", Names::new()),

        Fell::Missed(missed) => {
            let mut names = of_the_claim(&missed.claimed);

            names.insert("source".to_owned(), json!(missed.line));

            ("missed", names)
        }

        Fell::OfAScript { line, .. } => ("of_a_script", named([("source", json!(line))])),
        Fell::OfTheGame { .. } => ("of_the_game", Names::new()),

        Fell::BeforeTheCase { fell } => {
            let mut names = of_the_fell(fell);

            let of = names.remove("kind");

            names.insert("of".to_owned(), json!(of));

            ("before_the_case", names)
        }

        Fell::OfAJoiner { number, fell } => {
            let mut names = of_the_fell(fell);

            let of = names.remove("kind");

            names.insert("of".to_owned(), json!(of));
            names.insert("joiner".to_owned(), json!(number));

            ("of_a_joiner", names)
        }
    };

    names.insert("kind".to_owned(), json!(kind));

    names
}

fn fallen(fell: &Fell) -> Fallen {
    let stands_at = fell.stands_at();

    Fallen {
        what: of_the_fell(fell),
        file: stands_at.map(|(file, _)| file.to_owned()),
        line: stands_at.map(|(_, at)| at.line),
        column: stands_at.map(|(_, at)| at.column),
        seconds: fell.seconds(),
        said: fell.to_string(),
    }
}

fn case_of(rehearsed: &Rehearsed) -> Case {
    let Rehearsed {
        file,
        case,
        seconds,
        printed,
        came,
    } = rehearsed;
    let (holds, passed_over, fell) = match came {
        Came::Held => (true, None, None),
        Came::PassedOver(why) => (false, Some(why.clone()), None),
        Came::Fell(fell) => (false, None, Some(fallen(fell))),
    };

    Case {
        file: file.clone(),
        case: case.clone(),
        holds,
        seconds: *seconds,
        printed: printed.clone(),
        passed_over,
        fell,
    }
}

impl Rehearsed {
    pub fn document(all: &[Self]) -> Result<Document> {
        Document::of(Tested {
            failed: all.iter().filter(|one| one.came.fell().is_some()).count(),
            passed_over: all
                .iter()
                .filter(|one| matches!(one.came, Came::PassedOver(_)))
                .count(),
            of: all.len(),
            tests: all.iter().map(case_of).collect(),
        })
    }
}
