use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    path::Path,
};

const READS: [&str; 23] = [
    "fs::read(",
    "files::read(",
    "settings::read(",
    "read_to_string(",
    "read_to_end(",
    "read_exact(",
    "read_exact_at(",
    "File::open(",
    "from_le_bytes(",
    "from_be_bytes(",
    "from_utf8(",
    "from_utf8_lossy(",
    "from_str(",
    "serde_json::from_",
    ".parse(",
    ".parse::<",
    "Decoder::new(",
    "Transcoder::new(",
    "ZipArchive::new(",
    "block::read(",
    "Bits::of(",
    "undated(",
    "toml::Table",
];
const OF_TESTS: [&str; 2] = ["tests", TARGETS];
const FOR_TESTS: &str = "#[cfg(test)]";
const A_TEST: &str = "#[test]";
const TRIES: [&str; 2] = [".each(", ".texts("];
const TARGETS: &str = "fuzzed";
const FUNCTION: &str = "fn ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer<'a, Reason> {
    TriedBy(&'a [&'a str]),
    LeftOut(Reason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Slip {
    Untried { file: String },
    Gone { file: String },
    LeftOutThoughItReadsNothing { file: String },
    NoSuchTarget { file: String, target: String },
    TargetOfNothing { target: String },
}

impl fmt::Display for Slip {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Untried { file } => write!(
                formatter,
                "{file} reads what comes from outside and no target gives it broken input"
            ),

            Self::Gone { file } => write!(formatter, "{file} is listed and is no source"),

            Self::LeftOutThoughItReadsNothing { file } => {
                write!(formatter, "{file} is left out and reads nothing")
            }

            Self::NoSuchTarget { file, target } => write!(
                formatter,
                "{file} is said to be tried by {target}, which is no target"
            ),

            Self::TargetOfNothing { target } => {
                write!(
                    formatter,
                    "{target} is a target and no file is said to be tried by it"
                )
            }
        }
    }
}

fn is_within(path: &Path, modules: &[&str]) -> bool {
    path.with_extension("")
        .components()
        .any(|part| modules.iter().any(|name| part.as_os_str() == *name))
}

pub fn is_of_tests(path: &Path) -> bool {
    is_within(path, &OF_TESTS)
}

pub fn holds_targets(path: &Path) -> bool {
    is_within(path, &[TARGETS])
}

fn without_its_tests(source: &str) -> &str {
    let opens_a_module = |rest: &str| {
        rest.lines().nth(1).is_some_and(|line| {
            line.trim_start_matches("pub ").starts_with("mod ") && line.ends_with('{')
        })
    };

    source
        .match_indices(FOR_TESTS)
        .find(|(at, _)| opens_a_module(&source[*at..]))
        .map_or(source, |(at, _)| &source[..at])
}

pub fn reads(source: &str) -> bool {
    let shipped = without_its_tests(source);

    READS.iter().any(|read| shipped.contains(read))
}

pub fn targets_in(source: &str) -> BTreeSet<String> {
    source
        .split(A_TEST)
        .skip(1)
        .filter(|test| TRIES.iter().any(|tries| test.contains(tries)))
        .filter_map(|test| {
            let name = test.split_once(FUNCTION)?.1.split_once('(')?.0;

            Some(name.to_owned())
        })
        .collect()
}

pub fn slips<Reason>(
    reading_by_file: &BTreeMap<String, bool>,
    targets: &BTreeSet<String>,
    listed: &[(&str, Answer<'_, Reason>)],
) -> Vec<Slip> {
    let answers: BTreeMap<&str, &Answer<'_, Reason>> = listed
        .iter()
        .map(|(file, answer)| (*file, answer))
        .collect();
    let mut tried = BTreeSet::new();
    let mut slips = Vec::new();

    for (file, reads) in reading_by_file {
        if *reads && !answers.contains_key(file.as_str()) {
            slips.push(Slip::Untried { file: file.clone() });
        }
    }

    for (file, answer) in answers {
        let file = file.to_owned();

        match (reading_by_file.get(&file), answer) {
            (None, _) => slips.push(Slip::Gone { file }),

            (Some(false), Answer::LeftOut(_)) => {
                slips.push(Slip::LeftOutThoughItReadsNothing { file });
            }

            (Some(true), Answer::LeftOut(_)) => {}

            (Some(_), Answer::TriedBy(by)) => {
                for target in *by {
                    if !targets.contains(*target) {
                        slips.push(Slip::NoSuchTarget {
                            file: file.clone(),
                            target: (*target).to_owned(),
                        });
                    }

                    tried.insert(*target);
                }
            }
        }
    }

    let idle = targets
        .iter()
        .filter(|target| !tried.contains(target.as_str()))
        .map(|target| Slip::TargetOfNothing {
            target: target.clone(),
        });

    slips.extend(idle);
    slips
}
