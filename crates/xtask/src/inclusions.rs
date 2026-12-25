use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Component, Path, PathBuf},
};

use crate::{
    Result,
    changes::Graph,
    source::{self, Token, Tongue},
};

const INCLUDING: [&str; 3] = ["include", "include_str", "include_bytes"];
const MANIFEST_FOLDER: &str = "CARGO_MANIFEST_DIR";
const NOT_SOURCES: [&str; 3] = ["target", ".git", "worktrees"];

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Inclusion {
    pub by: PathBuf,
    pub taken: PathBuf,
}

enum Spelled {
    BesideTheSource(String),
    UnderTheManifest(String),
}

pub fn read(root: &Path, graph: &Graph) -> Result<Vec<Inclusion>> {
    let folders: Vec<PathBuf> = graph
        .members
        .iter()
        .map(|member| root.join(&member.folder))
        .collect();

    let mut sources = BTreeMap::new();

    for path in source::files_under(&folders, &NOT_SOURCES)? {
        if Tongue::of(&path) != Some(Tongue::Rust) {
            continue;
        }

        let text = source::read(&path)?;
        let place = path.strip_prefix(root).unwrap_or(&path).to_path_buf();

        sources.insert(place, text);
    }

    Ok(found_in(&sources, graph))
}

fn may_spell_an_inclusion(text: &str) -> bool {
    text.contains("include")
        || text.contains(MANIFEST_FOLDER)
        || (text.contains('#') && text.contains('[') && text.contains("path") && text.contains('='))
}

pub fn found_in(sources: &BTreeMap<PathBuf, String>, graph: &Graph) -> Vec<Inclusion> {
    let mut found = BTreeSet::new();
    let mut under_manifests = Vec::new();

    for (by, text) in sources {
        if !may_spell_an_inclusion(text) {
            continue;
        }

        for spelled in spelled_in(&source::tokens_of(text)) {
            match spelled {
                Spelled::BesideTheSource(path) => {
                    let folder = by.parent().unwrap_or(Path::new(""));

                    found.extend(resolved(folder, &path).map(|taken| Inclusion {
                        by: by.clone(),
                        taken,
                    }));
                }

                Spelled::UnderTheManifest(path) => under_manifests.push((by, path)),
            }
        }
    }

    let beside: Vec<Inclusion> = found.iter().cloned().collect();

    for (by, path) in under_manifests {
        let compiling = std::iter::once(by.as_path())
            .chain(takers_of(by, &beside))
            .filter_map(|source| graph.owner_of(source));

        for member in compiling {
            let beneath = path.trim_start_matches('/');

            found.extend(resolved(&member.folder, beneath).map(|taken| Inclusion {
                by: by.clone(),
                taken,
            }));
        }
    }

    found.into_iter().collect()
}

pub fn takers_of<'found>(path: &Path, inclusions: &'found [Inclusion]) -> BTreeSet<&'found Path> {
    let mut takers = BTreeSet::new();
    let mut waiting = vec![path];

    while let Some(next) = waiting.pop() {
        for inclusion in inclusions {
            if next.starts_with(&inclusion.taken) && takers.insert(inclusion.by.as_path()) {
                waiting.push(&inclusion.by);
            }
        }
    }

    takers
}

fn spelled_in(tokens: &[Token]) -> Vec<Spelled> {
    (0..tokens.len())
        .filter_map(|at| {
            let rest = &tokens[at..];

            path_attribute(rest)
                .or_else(|| including_macro(rest))
                .or_else(|| concatenated_under_the_manifest(rest))
        })
        .collect()
}

fn path_attribute(tokens: &[Token]) -> Option<Spelled> {
    match tokens {
        [
            Token::Mark('#'),
            Token::Mark('['),
            Token::Word(name),
            Token::Mark('='),
            Token::Text(path),
            Token::Mark(']'),
            ..,
        ] if name == "path" => Some(Spelled::BesideTheSource(path.clone())),

        _ => None,
    }
}

fn including_macro(tokens: &[Token]) -> Option<Spelled> {
    match tokens {
        [
            Token::Word(name),
            Token::Mark('!'),
            Token::Mark('(' | '[' | '{'),
            Token::Text(path),
            Token::Mark(')' | ']' | '}' | ','),
            ..,
        ] if INCLUDING.contains(&name.as_str()) => Some(Spelled::BesideTheSource(path.clone())),

        _ => None,
    }
}

fn concatenated_under_the_manifest(tokens: &[Token]) -> Option<Spelled> {
    let [
        Token::Word(concat),
        Token::Mark('!'),
        Token::Mark('('),
        Token::Word(env),
        Token::Mark('!'),
        Token::Mark('('),
        Token::Text(variable),
        Token::Mark(')'),
        rest @ ..,
    ] = tokens
    else {
        return None;
    };

    if concat != "concat" || env != "env" || variable != MANIFEST_FOLDER {
        return None;
    }

    let mut path = String::new();
    let mut rest = rest;

    loop {
        match rest {
            [Token::Mark(')'), ..] | [Token::Mark(','), Token::Mark(')'), ..] => {
                return Some(Spelled::UnderTheManifest(path));
            }

            [Token::Mark(','), Token::Text(piece), after @ ..] => {
                path.push_str(piece);
                rest = after;
            }

            _ => return None,
        }
    }
}

fn resolved(folder: &Path, path: &str) -> Option<PathBuf> {
    let mut place = PathBuf::new();

    for component in folder.join(path).components() {
        match component {
            Component::Normal(name) => place.push(name),
            Component::CurDir => {}

            Component::ParentDir => {
                if !place.pop() {
                    return None;
                }
            }

            Component::RootDir | Component::Prefix(_) => return None,
        }
    }

    Some(place)
}
