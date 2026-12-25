use std::{collections::BTreeSet, fmt, sync::Arc};

use parking_lot::Mutex;
use rhai::Engine;

use crate::{
    handle::{HANDLES, Handle, Way},
    own_tools::VERBS_OF_TOOLS,
    tongue::{self, Host},
    trials::VERBS_OF_TESTS,
};

const PRINTED: [&str; 2] = ["to_string", "to_debug"];
const INDEXERS: [&str; 2] = ["index$get$", "index$set$"];
const READ_BY_INDEXER: [&str; 2] = ["entity", "part"];
const GETTER: &str = "get$";
const SETTER: &str = "set$";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Function {
    name: String,
    arity: usize,
}

#[derive(Debug, PartialEq, Eq)]
enum Unsaid {
    NeverDeclared(Function),
    NeverGiven(Function),
}

impl fmt::Display for Function {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}/{}", self.name, self.arity)
    }
}

impl fmt::Display for Unsaid {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NeverDeclared(function) => {
                write!(
                    formatter,
                    "{function} is given to a handle and never declared"
                )
            }

            Self::NeverGiven(function) => {
                write!(
                    formatter,
                    "{function} is declared of a handle and never given"
                )
            }
        }
    }
}

fn function(name: &str, arity: usize) -> Function {
    Function {
        name: name.to_owned(),
        arity,
    }
}

fn given_by(engine: &Engine) -> BTreeSet<Function> {
    engine
        .collect_fn_metadata(
            None,
            |info| Some(function(&info.metadata.name, info.metadata.num_params)),
            false,
        )
        .into_iter()
        .filter(|given| !PRINTED.contains(&given.name.as_str()))
        .filter(|given| !INDEXERS.contains(&given.name.as_str()))
        .filter(|given| {
            VERBS_OF_TESTS
                .iter()
                .chain(VERBS_OF_TOOLS)
                .all(|verb| verb.name != given.name)
        })
        .collect()
}

fn declared_by(handles: &[Handle]) -> BTreeSet<Function> {
    let mut declared = BTreeSet::new();

    for handle in handles {
        for member in handle.members {
            let takes = member.takes.len();

            match member.way {
                Way::Made => {
                    declared.insert(function(member.name, takes));
                }

                Way::Called | Way::Operator => {
                    declared.insert(function(member.name, takes + 1));
                }

                Way::Read if !READ_BY_INDEXER.contains(&handle.name) => {
                    declared.insert(function(&format!("{GETTER}{}", member.name), 1));
                }

                Way::ReadAndSet if !READ_BY_INDEXER.contains(&handle.name) => {
                    declared.insert(function(&format!("{GETTER}{}", member.name), 1));
                    declared.insert(function(&format!("{SETTER}{}", member.name), 2));
                }

                Way::Read | Way::ReadAndSet => {}
            }
        }
    }

    declared
}

fn unsaid(given: &BTreeSet<Function>, declared: &BTreeSet<Function>) -> Vec<Unsaid> {
    given
        .difference(declared)
        .cloned()
        .map(Unsaid::NeverDeclared)
        .chain(declared.difference(given).cloned().map(Unsaid::NeverGiven))
        .collect()
}

fn engine_of_the_crate() -> Engine {
    tongue::engine(
        &Arc::new(Mutex::new(Host::default())),
        &Arc::new(Mutex::new(Vec::new())),
        [],
    )
}

#[test]
fn every_function_given_to_a_handle_is_declared_and_every_one_declared_is_given() {
    let found = unsaid(&given_by(&engine_of_the_crate()), &declared_by(&HANDLES));

    assert!(
        found.is_empty(),
        "{}",
        found
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn a_function_given_to_a_handle_and_never_declared_is_found() {
    let mut given = given_by(&engine_of_the_crate());

    given.insert(function("shout", 1));

    assert_eq!(
        unsaid(&given, &declared_by(&HANDLES)),
        [Unsaid::NeverDeclared(function("shout", 1))]
    );
}

#[test]
fn a_function_declared_of_a_handle_and_never_given_is_found() {
    let mut given = given_by(&engine_of_the_crate());

    assert!(given.remove(&function("normalized", 1)));

    assert_eq!(
        unsaid(&given, &declared_by(&HANDLES)),
        [Unsaid::NeverGiven(function("normalized", 1))]
    );
}

#[test]
fn the_indexers_and_the_printing_of_a_handle_are_not_counted_among_what_is_given() {
    let given = given_by(&engine_of_the_crate());

    assert!(given.iter().all(|given| !given.name.contains("index$")));
    assert!(given.iter().all(|given| given.name != "to_string"));
}
