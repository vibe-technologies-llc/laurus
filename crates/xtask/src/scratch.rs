use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    path::Path,
};

use crate::{
    decoders::is_of_tests,
    source::{Token, tokens_of},
};

const FOR_TESTS: &str = "#[cfg(test)]";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ByProcess {
    InTests { file: String },
    Unlisted { file: String },
    Unused { file: String },
}

impl fmt::Display for ByProcess {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InTests { file } => write!(
                formatter,
                "{file} calls process::id() in tests instead of laurus_fuzz::Scratch"
            ),

            Self::Unlisted { file } => write!(
                formatter,
                "{file} calls process::id() outside the listed shipped files"
            ),

            Self::Unused { file } => write!(
                formatter,
                "{file} is listed as calling process::id() and no longer does"
            ),
        }
    }
}

pub fn calls_process_id(source: &str) -> bool {
    if !source.contains("process") || !source.contains("id") {
        return false;
    }

    tokens_of(source).windows(6).any(|window| {
        matches!(
            window,
            [
                Token::Word(process),
                Token::Mark(':'),
                Token::Mark(':'),
                Token::Word(id),
                Token::Mark('('),
                Token::Mark(')'),
            ] if process == "process" && id == "id"
        )
    })
}

fn split_inline_tests(source: &str) -> (&str, &str) {
    let opens_a_module = |rest: &str| {
        rest.lines().nth(1).is_some_and(|line| {
            let trimmed = line.trim_start();
            let after_vis = trimmed
                .strip_prefix("pub ")
                .or_else(|| trimmed.strip_prefix("pub(crate) "))
                .or_else(|| trimmed.strip_prefix("pub(super) "))
                .unwrap_or(trimmed);

            after_vis.starts_with("mod ") && after_vis.ends_with('{')
        })
    };

    source
        .match_indices(FOR_TESTS)
        .find(|(at, _)| opens_a_module(&source[*at..]))
        .map_or((source, ""), |(at, _)| (&source[..at], &source[at..]))
}

fn crate_of(file: &str) -> Option<&str> {
    file.strip_prefix("crates/")?.split('/').next()
}

pub fn findings(
    files: &BTreeMap<String, String>,
    skipped_crates: &[&str],
    allowed_shipped: &[&str],
) -> Vec<ByProcess> {
    let allowed: BTreeSet<&str> = allowed_shipped.iter().copied().collect();
    let mut found = Vec::new();
    let mut seen_allowed = BTreeSet::new();

    for (file, source) in files {
        if crate_of(file).is_some_and(|name| skipped_crates.contains(&name)) {
            continue;
        }

        let is_allowed = allowed.contains(file.as_str());

        if is_of_tests(Path::new(file)) {
            if calls_process_id(source) {
                found.push(ByProcess::InTests { file: file.clone() });
            }

            if is_allowed {
                seen_allowed.insert(file.as_str());
                found.push(ByProcess::Unused { file: file.clone() });
            }

            continue;
        }

        let (shipped, in_tests) = split_inline_tests(source);

        if calls_process_id(in_tests) {
            found.push(ByProcess::InTests { file: file.clone() });
        }

        let in_shipped = calls_process_id(shipped);

        if in_shipped {
            if is_allowed {
                seen_allowed.insert(file.as_str());
            } else {
                found.push(ByProcess::Unlisted { file: file.clone() });
            }
        } else if is_allowed {
            seen_allowed.insert(file.as_str());
            found.push(ByProcess::Unused { file: file.clone() });
        }
    }

    for &listed in &allowed {
        if !seen_allowed.contains(listed) {
            found.push(ByProcess::Unused {
                file: listed.to_owned(),
            });
        }
    }

    found
}
