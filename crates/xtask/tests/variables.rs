use std::{collections::BTreeSet, path::PathBuf};

use xtask::variables::{Gap, gaps, named_in};

const README: &str = "README.md";
const SOURCE_ROOTS: [&str; 3] = ["crates", ".cargo", ".config"];
const SOURCE_EXTENSIONS: [&str; 5] = ["rs", "toml", "slang", "sh", "yml"];
const NOT_SOURCE: [&str; 2] = ["target", ".git"];
const THIS_CHECK: &str = "xtask";

fn names(words: &[&str]) -> BTreeSet<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

fn read_by_the_source() -> BTreeSet<String> {
    let root = crate::root();
    let roots: Vec<PathBuf> = SOURCE_ROOTS
        .iter()
        .map(|name| root.join(name))
        .filter(|path| path.exists())
        .collect();

    xtask::source::files_under(&roots, &NOT_SOURCE)
        .expect("a readable workspace")
        .into_iter()
        .filter(|file| !file.starts_with(root.join("crates").join(THIS_CHECK)))
        .filter(|file| {
            file.extension()
                .is_some_and(|extension| SOURCE_EXTENSIONS.iter().any(|known| extension == *known))
        })
        .flat_map(|file| named_in(&xtask::source::read(&file).expect("a readable source")))
        .collect()
}

fn documented_in_the_readme() -> BTreeSet<String> {
    named_in(&xtask::source::read(&crate::root().join(README)).expect("the readme"))
}

#[test]
fn every_variable_the_source_reads_is_documented_and_every_one_documented_is_read() {
    let read = read_by_the_source();
    let found: Vec<String> = gaps(&read, &documented_in_the_readme())
        .iter()
        .map(ToString::to_string)
        .collect();

    assert!(!read.is_empty(), "no variable was found in the source");
    assert!(
        found.is_empty(),
        "variables and the readme disagree:\n{}",
        found.join("\n")
    );
}

#[test]
fn a_variable_is_told_from_a_word_that_only_starts_like_one() {
    let text = "\
LAURUS_GPU=skip passes over them, `LAURUS_LOG`, LAURUS_HOSTED_SOUND.
LAURUS_ alone, LAURUS_lower, XLAURUS_GPU, LAURUS_TRAILING_ and laurus_runtime=debug are not.
const FOLDER: &str = \"LAURUS_FSR\";
LAURUS_PAD_2 follows.";

    assert_eq!(
        named_in(text),
        names(&[
            "LAURUS_FSR",
            "LAURUS_GPU",
            "LAURUS_HOSTED_SOUND",
            "LAURUS_LOG",
            "LAURUS_PAD_2",
        ])
    );
}

#[test]
fn a_variable_read_and_not_documented_is_reported_by_name() {
    let found = gaps(
        &names(&["LAURUS_GPU", "LAURUS_FSR"]),
        &names(&["LAURUS_GPU"]),
    );

    assert_eq!(
        found,
        [Gap::Undocumented {
            name: "LAURUS_FSR".to_owned()
        }]
    );
}

#[test]
fn a_variable_documented_and_read_by_nothing_is_reported_by_name() {
    let found = gaps(
        &names(&["LAURUS_GPU"]),
        &names(&["LAURUS_GPU", "LAURUS_GONE"]),
    );

    assert_eq!(
        found,
        [Gap::Unread {
            name: "LAURUS_GONE".to_owned()
        }]
    );
}

#[test]
fn variables_that_agree_leave_nothing_to_report() {
    let both = names(&["LAURUS_GPU", "LAURUS_LOG"]);

    assert_eq!(gaps(&both, &both), []);
}

#[test]
fn a_gap_says_which_side_it_is_missing_from() {
    let undocumented = Gap::Undocumented {
        name: "LAURUS_FSR".to_owned(),
    };
    let unread = Gap::Unread {
        name: "LAURUS_GONE".to_owned(),
    };

    assert_eq!(
        undocumented.to_string(),
        "LAURUS_FSR is read by the source and not documented"
    );
    assert_eq!(
        unread.to_string(),
        "LAURUS_GONE is documented and read by nothing"
    );
}
