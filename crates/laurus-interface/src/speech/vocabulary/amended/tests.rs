use std::collections::BTreeMap;

use super::{Said, Vocabulary};
use crate::{error::Error, speech::language::Form};

const TABLE: &str = r#"# The words of a stall.
laurus = "words"
version = 1
loose = 'It is loose'

[stall] # where one buys
title = "Fruit"   # above the door
buy = { one = "Buy {n}", other = "Buy {n}" }
sign.over = """
Come
in"""

[stall.holds]
one = "one"
other = "more" # than one

[last]
word = "Bye"
# And that is all.
"#;

fn plain(text: &str) -> Said {
    Said::Plain(text.to_owned())
}

fn counted<const FORMS: usize>(forms: [(Form, &str); FORMS]) -> Said {
    Said::Counted {
        by: None,
        forms: forms
            .into_iter()
            .map(|(form, text)| (form, text.to_owned()))
            .collect(),
    }
}

fn amended<const KEYS: usize>(
    text: &str,
    changes: [(&str, Said); KEYS],
) -> crate::error::Result<String> {
    let order: Vec<String> = changes.iter().map(|(key, _)| (*key).to_owned()).collect();
    let changes: BTreeMap<String, Said> = changes
        .into_iter()
        .map(|(key, said)| (key.to_owned(), said))
        .collect();

    Vocabulary::amended(text, &changes, &order)
}

fn lines_that_differ<'a>(one: &'a str, other: &'a str) -> Vec<(&'a str, &'a str)> {
    assert_eq!(one.lines().count(), other.lines().count(), "{other}");

    one.lines()
        .zip(other.lines())
        .filter(|(one, other)| one != other)
        .collect()
}

#[test]
fn a_table_told_nothing_new_is_the_same_to_the_byte() {
    for text in [TABLE, &TABLE.replace('\n', "\r\n")] {
        assert_eq!(amended(text, []).expect("a table"), text);
    }
}

#[test]
fn one_word_changed_changes_its_line_and_keeps_the_remark_beside_it() {
    for (key, said, before, after) in [
        (
            "stall.title",
            plain("Fruit \"and\" more\n"),
            "title = \"Fruit\"   # above the door",
            "title = \"Fruit \\\"and\\\" more\\n\"   # above the door",
        ),
        (
            "loose",
            plain("Free"),
            "loose = 'It is loose'",
            "loose = \"Free\"",
        ),
        (
            "stall.buy",
            counted([(Form::Other, "Buy all {n}")]),
            "buy = { one = \"Buy {n}\", other = \"Buy {n}\" }",
            "buy = { one = \"Buy {n}\", other = \"Buy all {n}\" }",
        ),
        (
            "stall.holds",
            counted([(Form::Other, "many")]),
            "other = \"more\" # than one",
            "other = \"many\" # than one",
        ),
    ] {
        let changed = amended(TABLE, [(key, said.clone())]).expect("a table");

        assert_eq!(lines_that_differ(TABLE, &changed), [(before, after)]);

        let as_windows_ends = TABLE.replace('\n', "\r\n");
        let changed_there = amended(&as_windows_ends, [(key, said)]).expect("a table");

        assert_eq!(changed_there, changed.replace('\n', "\r\n"));
    }
}

#[test]
fn what_is_new_is_put_beside_what_it_belongs_to_and_the_rest_stays() {
    let changed = amended(
        TABLE,
        [
            ("stall.leave", plain("Leave")),
            ("stall.buy", counted([(Form::Many, "Buy a lot")])),
            ("stall.sign.under", plain("Out")),
            ("first", plain("Hello")),
            ("fresh.deep.word", plain("New")),
            (
                "last.count",
                counted([
                    (Form::One, "one"),
                    (Form::Few, "few"),
                    (Form::Other, "other"),
                ]),
            ),
        ],
    )
    .expect("a table");

    let expected = r#"# The words of a stall.
laurus = "words"
version = 1
loose = 'It is loose'
first = "Hello"

[stall] # where one buys
title = "Fruit"   # above the door
buy = { one = "Buy {n}", other = "Buy {n}", many = "Buy a lot" }
sign.over = """
Come
in"""
sign.under = "Out"
leave = "Leave"

[stall.holds]
one = "one"
other = "more" # than one

[last]
word = "Bye"
count = {
    one = "one",
    few = "few",
    other = "other"
}

[fresh.deep]
word = "New"
# And that is all.
"#;

    assert_eq!(changed, expected);
}

#[test]
fn a_form_is_added_to_forms_on_lines_of_their_own_as_they_lie() {
    let text =
        "laurus = \"words\"\nversion = 1\ncoins = {\n    one = \"1\",\n    other = \"n\"\n}\n";

    assert_eq!(
        amended(text, [("coins", counted([(Form::Few, "2")]))]).expect("a table"),
        "laurus = \"words\"\nversion = 1\ncoins = {\n    one = \"1\",\n    other = \"n\",\n    few = \"2\"\n}\n"
    );
}

#[test]
fn a_new_table_is_laid_out_as_one_is_written_by_hand() {
    let text = amended(
        &Vocabulary::begun(),
        [
            ("play", plain("Graj")),
            ("menu.leave", plain("Wyjdź")),
            (
                "menu.left",
                counted([(Form::One, "jeden"), (Form::Other, "więcej")]),
            ),
        ],
    )
    .expect("a table");

    assert_eq!(
        text,
        "laurus = \"words\"\nversion = 1\nplay = \"Graj\"\n\n[menu]\nleave = \"Wyjdź\"\nleft = { one = \"jeden\", other = \"więcej\" }\n"
    );
}

#[test]
fn a_key_whose_name_is_taken_by_something_else_is_refused_and_nothing_is_written() {
    for (key, said) in [
        ("loose.more", plain("x")),
        ("stall", plain("x")),
        ("stall.holds", plain("x")),
        ("stall.holds.few.deep", plain("x")),
        ("version", plain("x")),
    ] {
        assert!(
            matches!(
                amended(TABLE, [(key, said)]),
                Err(Error::NoRoomFor { key: refused }) if refused == key
            ),
            "{key}"
        );
    }

    assert!(matches!(
        amended("laurus = \"words\"\nversion = 1\n[", []),
        Err(Error::NotWrittenInto { .. })
    ));
}

#[test]
fn the_keys_of_a_table_are_listed_as_they_lie_in_it() {
    assert_eq!(
        Vocabulary::keys_as_they_lie(TABLE).expect("keys"),
        [
            "loose",
            "stall.title",
            "stall.buy",
            "stall.sign.over",
            "stall.holds",
            "last.word"
        ]
    );
}
