use laurus_scene::Registry;

use super::{Sort, tokens_in};
use crate::{
    Defined, Defines, Hook, Scripting, VERBS, Where, Wrong, defined_in, faults_of, script::Script,
    where_in,
};

fn scripting() -> Scripting {
    Scripting::of(&Registry::default().with::<Script>(), VERBS)
}

fn sorted(source: &str) -> Vec<(Sort, &str)> {
    scripting()
        .tokens_of(source)
        .into_iter()
        .map(|token| (token.sort, &source[token.span]))
        .collect()
}

#[test]
fn every_token_is_told_by_its_kind() {
    let source = "fn each_frame(seconds) {\n    // turns\n    let near = find(\"door\");\n    me.lamp.lumens = 3.5e2 + 0x1F; /* all /* of */ it */\n    near.parent = me;\n}";

    assert_eq!(
        sorted(source),
        [
            (Sort::Keyword, "fn"),
            (Sort::Hook, "each_frame"),
            (Sort::Punctuation, "("),
            (Sort::Name, "seconds"),
            (Sort::Punctuation, ")"),
            (Sort::Punctuation, "{"),
            (Sort::Remark, "// turns"),
            (Sort::Keyword, "let"),
            (Sort::Name, "near"),
            (Sort::Operator, "="),
            (Sort::Verb, "find"),
            (Sort::Punctuation, "("),
            (Sort::Text, "\"door\""),
            (Sort::Punctuation, ")"),
            (Sort::Punctuation, ";"),
            (Sort::Handle, "me"),
            (Sort::Operator, "."),
            (Sort::Part, "lamp"),
            (Sort::Operator, "."),
            (Sort::Part, "lumens"),
            (Sort::Operator, "="),
            (Sort::Number, "3.5e2"),
            (Sort::Operator, "+"),
            (Sort::Number, "0x1F"),
            (Sort::Punctuation, ";"),
            (Sort::Remark, "/* all /* of */ it */"),
            (Sort::Name, "near"),
            (Sort::Operator, "."),
            (Sort::Handle, "parent"),
            (Sort::Operator, "="),
            (Sort::Handle, "me"),
            (Sort::Punctuation, ";"),
            (Sort::Punctuation, "}"),
        ]
    );
}

#[test]
fn a_text_with_values_in_it_is_read_as_text_around_code() {
    let source = "let said = `at ${me.id} and ${#{ a: 1 }.a}`; 1..5 'x'";

    assert_eq!(
        sorted(source),
        [
            (Sort::Keyword, "let"),
            (Sort::Name, "said"),
            (Sort::Operator, "="),
            (Sort::Text, "`at "),
            (Sort::Punctuation, "${"),
            (Sort::Handle, "me"),
            (Sort::Operator, "."),
            (Sort::Handle, "id"),
            (Sort::Punctuation, "}"),
            (Sort::Text, " and "),
            (Sort::Punctuation, "${"),
            (Sort::Operator, "#"),
            (Sort::Punctuation, "{"),
            (Sort::Name, "a"),
            (Sort::Operator, ":"),
            (Sort::Number, "1"),
            (Sort::Punctuation, "}"),
            (Sort::Operator, "."),
            (Sort::Name, "a"),
            (Sort::Punctuation, "}"),
            (Sort::Text, "`"),
            (Sort::Punctuation, ";"),
            (Sort::Number, "1"),
            (Sort::Operator, ".."),
            (Sort::Number, "5"),
            (Sort::Text, "'x'"),
        ]
    );
}

#[test]
fn what_is_never_closed_runs_to_the_end_and_every_letter_is_kept_whole() {
    for source in [
        "\"never closed",
        "/* never closed",
        "`never ${ closed",
        "é ∑ ü",
    ] {
        let tokens = tokens_in(source);

        assert!(
            tokens
                .iter()
                .all(|token| source.get(token.span.clone()).is_some())
        );
        assert_eq!(
            tokens.last().map(|token| token.span.end),
            Some(source.len())
        );
    }
}

#[test]
fn a_fault_is_found_where_it_is_without_running_anything() {
    let unclosed = "fn begins() {\n    let a = 1;\n";
    let unexpected = "let a = 1;\nlet b = ;\n";
    let shaped = "fn begins() {}\n\nfn each_frame() {}\n";

    let [unclosed, unexpected, shaped] = [unclosed, unexpected, shaped].map(|source| {
        faults_of(source)
            .into_iter()
            .map(|fault| (source[fault.span.clone()].to_owned(), fault.at, fault.wrong))
            .collect::<Vec<_>>()
    });

    assert_eq!(unclosed.len(), 1);
    assert_eq!(unclosed[0].0, ";");
    assert!(matches!(unclosed[0].2, Wrong::DoesNotRead(_)));
    assert_eq!(unexpected.len(), 1);
    assert_eq!(unexpected[0].0, ";");
    assert_eq!(unexpected[0].1, Where { line: 2, column: 9 });
    assert_eq!(
        shaped,
        [(
            "each_frame".to_owned(),
            Where { line: 3, column: 4 },
            Wrong::AnotherShape {
                hook: Hook::EachFrame,
                written: 0
            }
        )]
    );
    assert!(faults_of("use \"helps.rhai\";\n\nfn begins() { print(1); }").is_empty());
}

#[test]
fn a_block_of_a_test_played_by_who_joined_reads_as_any_script_does() {
    let sound = "fn one_goes() {\n    let friend = joins(\"good\");\n\n    as_player(friend) {\n        stick(\"walk\", 0.0, 1.0);\n    }\n\n    leaves(friend);\n}\n";
    let unsound = sound.replace("1.0);", "1.0;");

    assert!(faults_of(sound).is_empty());
    assert_eq!(faults_of(&unsound).len(), 1);
}

#[test]
fn functions_and_variables_are_found_where_they_are_defined() {
    let source = "let speed = 2;\n\nfn each_frame(seconds) {\n    for (child, i) in me.children {}\n}\n\nfn helps(a, b) { a }";

    let found: Vec<_> = defined_in(source)
        .into_iter()
        .map(|Defined { name, what, span }| (name, what, &source[span]))
        .collect();

    let body = source.find("{\n    for").unwrap()..source.find("}\n\nfn helps").unwrap() + 1;
    let helps = source.rfind("{ a }").unwrap()..source.len();

    assert_eq!(
        found,
        [
            ("speed".to_owned(), Defines::Variable, "speed"),
            (
                "each_frame".to_owned(),
                Defines::Function { takes: 1, body },
                "each_frame"
            ),
            ("seconds".to_owned(), Defines::Variable, "seconds"),
            ("child".to_owned(), Defines::Variable, "child"),
            ("i".to_owned(), Defines::Variable, "i"),
            (
                "helps".to_owned(),
                Defines::Function {
                    takes: 2,
                    body: helps
                },
                "helps"
            ),
            ("a".to_owned(), Defines::Variable, "a"),
            ("b".to_owned(), Defines::Variable, "b"),
        ]
    );
}

#[test]
fn a_place_is_said_by_its_line_and_column_in_letters() {
    let source = "ab\nçd";

    assert_eq!(where_in(source, 0), Where { line: 1, column: 1 });
    assert_eq!(where_in(source, 3), Where { line: 2, column: 1 });
    assert_eq!(where_in(source, 5), Where { line: 2, column: 2 });
}
