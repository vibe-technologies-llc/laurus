use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use laurus_interface::{Gap, Refused};

use super::{
    super::{engine, tests::Scratch},
    Lacking, WordTables,
};
use crate::{error::Error, settings::languages};

mod further;

const PROJECT: &str = "laurus = \"project\"\nversion = 2\nname = \"Stall\"\nopens = \"scenes/first.toml\"\nlanguage = \"en\"\n";
const IN_ENGLISH: &str = "title = \"Fruit\"\nleave = \"Leave\"\ncoins = { one = \"{coins} coin\", other = \"{coins} coins\" }\n";

fn a_sample(named: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scenes")
        .join(named)
}

fn everything_under(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    fs::read_dir(folder)
        .expect("a folder")
        .map(|entry| {
            let path = entry.expect("a file").path();

            (
                path.file_name()
                    .expect("a name")
                    .to_string_lossy()
                    .into_owned(),
                fs::read(&path).expect("a file"),
            )
        })
        .collect()
}

fn copied(scratch: &Scratch, sample: &str) -> PathBuf {
    let from = a_sample(sample);
    let into = scratch.0.join(sample);

    fs::create_dir_all(into.join("words")).expect("a folder");
    fs::copy(from.join("project.toml"), into.join("project.toml")).expect("a project");

    for (name, bytes) in everything_under(&from.join("words")) {
        fs::write(into.join("words").join(name), bytes).expect("a table");
    }

    into
}

fn a_stall(named: &str) -> Scratch {
    let scratch = Scratch::new(named);

    scratch.says("project.toml", PROJECT);
    scratch.table("words/en.toml", IN_ENGLISH);

    scratch
}

fn is_put_in(path: &Path, before: &str, after: &str) {
    let text = fs::read_to_string(path).expect("a file");

    assert_eq!(text.matches(before).count(), 1, "{text}");

    fs::write(path, text.replace(before, after)).expect("a file");
}

fn said_of(lacking: &[Lacking]) -> Vec<String> {
    lacking
        .iter()
        .map(|lacking| format!("{}: {}", lacking.file, lacking.what))
        .collect()
}

#[test]
fn the_tables_of_the_samples_go_out_and_come_in_again_as_the_same_to_the_byte() {
    for sample in ["market", "parkour"] {
        let scratch = Scratch::new(&format!("out-{sample}"));
        let project = copied(&scratch, sample);
        let into = scratch.0.join("translated");
        let before = everything_under(&project.join("words"));
        let tables = WordTables::of(&project).expect("tables");

        let taken = tables.taken_out(&into, None).expect("translations");
        let brought = tables.brought_in(&into, None).expect("tables");

        assert_eq!(taken.len(), before.len());
        assert!(
            taken
                .iter()
                .all(|taken| taken.translated == taken.keys && taken.unsure == 0)
        );
        assert!(
            brought
                .iter()
                .all(|brought| brought.keys.is_empty() && brought.refused.is_empty())
        );
        assert_eq!(everything_under(&project.join("words")), before);

        let out = everything_under(&into);

        tables.taken_out(&into, None).expect("translations");

        assert_eq!(everything_under(&into), out);
    }
}

#[test]
fn one_word_changed_by_a_translator_changes_one_line_of_the_table() {
    let scratch = Scratch::new("one-word");
    let project = copied(&scratch, "market");
    let into = scratch.0.join("translated");
    let table = project.join("words/ar.toml");
    let before = fs::read_to_string(&table).expect("a table");

    let tables = WordTables::of(&project).expect("tables");

    tables.taken_out(&into, None).expect("translations");
    is_put_in(
        &into.join("ar.po"),
        "msgstr[3] \"فيها {apples} تفاحات\"",
        "msgstr[3] \"هنا {apples} تفاحات\"",
    );

    assert!(matches!(
        tables.taken_out(&into, None),
        Err(Error::TranslationsNotBroughtIn { keys: 1, .. })
    ));

    let brought = tables.brought_in(&into, None).expect("tables");
    let after = fs::read_to_string(&table).expect("a table");
    let differ: Vec<(&str, &str)> = before
        .lines()
        .zip(after.lines())
        .filter(|(before, after)| before != after)
        .collect();

    assert_eq!(before.lines().count(), after.lines().count());
    assert_eq!(
        differ,
        [(
            "few = \"فيها {apples} تفاحات\"",
            "few = \"هنا {apples} تفاحات\""
        )]
    );
    assert_eq!(
        brought
            .iter()
            .flat_map(|brought| &brought.keys)
            .collect::<Vec<_>>(),
        [(&"words/ar.toml".to_owned(), &1)]
    );
}

#[test]
fn a_language_there_was_no_table_of_comes_in_as_one_and_lacks_what_nobody_translated() {
    let scratch = a_stall("anew");
    let into = scratch.0.join("translated");
    let tables = WordTables::of(&scratch.0).expect("tables");

    let taken = tables.taken_out(&into, Some("pl")).expect("translations");

    assert_eq!((taken[0].keys, taken[0].translated), (3, 0));

    for (before, after) in [
        (
            "msgid \"Fruit\"\nmsgstr \"\"",
            "msgid \"Fruit\"\nmsgstr \"Owoce\"",
        ),
        ("msgstr[0] \"\"", "msgstr[0] \"{coins} moneta\""),
        ("msgstr[1] \"\"", "msgstr[1] \"{coins} monety\""),
        ("msgstr[3] \"\"", "msgstr[3] \"monety\""),
    ] {
        is_put_in(&into.join("pl.po"), before, after);
    }

    tables
        .brought_in(&into.join("pl.po"), None)
        .expect("a table");

    assert_eq!(
        fs::read_to_string(scratch.0.join("words/pl.toml")).expect("a table"),
        "laurus = \"words\"\nversion = 1\ntitle = \"Owoce\"\ncoins = {\n    one = \"{coins} moneta\",\n    few = \"{coins} monety\",\n    other = \"monety\"\n}\n"
    );

    let tables = WordTables::of(&scratch.0).expect("tables");

    assert_eq!(tables.languages(), ["en", "pl"]);
    assert_eq!(
        said_of(&tables.lacking()),
        [
            "words/pl.toml: `coins` in `pl` has no form called many, which that language counts by",
            "words/pl.toml: `coins` in `pl` leaves out the value `coins`, which it names in `en`",
            "words/pl.toml: `leave` is said in `en` and not in `pl`",
        ]
    );
}

#[test]
fn what_is_wrong_in_a_table_is_told_by_its_file_and_where_scenes_have_tables_of_their_own() {
    let scratch = a_stall("lacking");

    scratch.table(
        "words/de.toml",
        "title = \"{Obst\"\nleave = 3\ncoins = { one = \"{coins}\", other = \"{coins} {who}\" }\n",
    );
    scratch.table("scenes/words/en.toml", "near = \"Near\"\n");
    scratch.table("scenes/far/words/en.toml", "far = \"Far\"\n");

    let tables = WordTables::of(&scratch.0).expect("tables");
    let lacking = tables.lacking();

    assert_eq!(
        said_of(&lacking),
        [
            "words/de.toml: `leave` in `de` is neither a text nor a table of keys",
            "words/de.toml: `title` in `de` has a brace that names no value; a brace that is meant is written twice",
            "words/de.toml: `coins` in `de` names the value `who`, which it does not in `en`",
            "words/de.toml: `leave` is said in `en` and not in `de`",
            "scenes/words/de.toml: `near` is said in `en` and not in `de`",
        ]
    );
    assert!(matches!(
        lacking[3].what.gap,
        Gap::Missing { instead: "en" }
    ));
    assert_eq!(tables.heard_only_elsewhere(), ["scenes/far/words/en.toml"]);

    scratch.says("scenes/far/there.toml", "laurus = \"scene\"\nversion = 1\n");

    let there = WordTables::of(&scratch.0.join("scenes/far/there.toml")).expect("tables");

    assert!(
        said_of(&there.lacking()).contains(
            &"scenes/far/words/de.toml: `far` is said in `en` and not in `de`".to_owned()
        )
    );
}

#[test]
fn a_translation_that_is_refused_is_told_and_one_for_no_language_brings_nothing() {
    let scratch = a_stall("refused");
    let into = scratch.0.join("translated");
    let tables = WordTables::of(&scratch.0).expect("tables");

    tables.taken_out(&into, Some("pl")).expect("translations");
    is_put_in(
        &into.join("pl.po"),
        "msgid \"Leave\"\nmsgstr \"\"",
        "msgid \"Leave\"\nmsgstr \"{\"",
    );

    let brought = tables.brought_in(&into, None).expect("a table");

    assert!(matches!(
        &brought[0].refused[..],
        [(key, Refused::Wrong(_))] if key == "leave"
    ));
    assert!(!scratch.0.join("words/pl.toml").exists());

    fs::rename(into.join("pl.po"), into.join("klingon.po")).expect("another name");

    assert!(matches!(
        tables.brought_in(&into, None),
        Err(Error::OfNoLanguage { .. })
    ));
    assert!(
        tables
            .brought_in(&into.join("klingon.po"), Some("pl"))
            .is_ok()
    );

    fs::write(into.join("klingon.po"), "msgid \"a\"\nmsgstr \"b\"\n").expect("a file");

    assert!(matches!(
        tables.brought_in(&into.join("klingon.po"), Some("pl")),
        Err(Error::Translations { .. })
    ));
    assert!(matches!(
        tables.brought_in(&scratch.0.join("words"), None),
        Err(Error::NoTranslations { .. })
    ));
}

#[test]
fn a_project_without_tables_and_a_table_that_makes_no_sense_are_refused() {
    let scratch = Scratch::new("no-tables");

    scratch.says("project.toml", PROJECT);

    assert!(matches!(
        WordTables::of(&scratch.0),
        Err(Error::NoTablesOfWords { .. })
    ));

    scratch.says("words/en.toml", "laurus = \"scene\"\nversion = 1\n");

    assert!(matches!(
        WordTables::of(&scratch.0),
        Err(Error::Words { .. })
    ));
}

#[test]
fn tools_are_told_how_every_language_a_game_can_be_in_counts() {
    for language in languages() {
        assert!(
            laurus_interface::is_counted_by_a_rule(language),
            "{language}"
        );
    }

    assert!(engine::words_in("en").is_some());
}

#[test]
fn what_a_key_says_is_written_in_one_language_and_nothing_else_is_touched() {
    let scratch = a_stall("one-key-said");

    let says = |of: (&'static str, &str), says: &str| {
        WordTables::there(&scratch.0)
            .expect("a project")
            .says(of, says)
            .expect("words")
    };
    let read = |language: &str| {
        fs::read_to_string(scratch.0.join("words").join(language)).expect("a table")
    };

    let into = says(("pl", "leave"), "Wyjdź");

    assert_eq!(into.file_name(), Some("pl.toml".as_ref()));
    assert!(read("pl.toml").contains("leave = \"Wyjdź\""));
    assert!(read("en.toml").ends_with(IN_ENGLISH));

    says(("en", "leave"), "Go \"away\"");
    says(("en", "gate.hello.1"), "Halt!");

    let english = read("en.toml");

    assert!(english.contains(r#"leave = "Go \"away\"""#), "{english}");
    assert!(english.contains("title = \"Fruit\""), "{english}");
    assert!(english.contains("Halt!"), "{english}");
}

#[test]
fn a_project_with_no_table_yet_is_given_its_first_by_what_a_key_says() {
    let scratch = Scratch::new("first-table");

    scratch.says("project.toml", PROJECT);

    assert!(matches!(
        WordTables::of(&scratch.0),
        Err(Error::NoTablesOfWords { .. })
    ));

    WordTables::there(&scratch.0)
        .expect("a project")
        .says(("en", "gate.hello.1"), "Halt!")
        .expect("words");

    assert_eq!(
        WordTables::of(&scratch.0).expect("tables").languages(),
        ["en"]
    );
}
