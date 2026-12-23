use std::path::Path;

use super::{Comment, Token, Tongue, comments_of, tokens_of};

fn lines(source: &str, tongue: Tongue) -> Vec<usize> {
    comments_of(source, tongue)
        .into_iter()
        .map(|comment| comment.line)
        .collect()
}

fn silent(source: &str, tongue: Tongue) -> bool {
    comments_of(source, tongue).is_empty()
}

#[test]
fn a_tongue_is_told_by_the_file_s_ending() {
    let told = [
        ("crates/xtask/src/main.rs", Some(Tongue::Rust)),
        ("shaders/lighting.slang", Some(Tongue::Slang)),
        ("Cargo.toml", Some(Tongue::Toml)),
        ("scripts/run.sh", Some(Tongue::Shell)),
        ("ci.yml", Some(Tongue::Yaml)),
        ("ci.yaml", Some(Tongue::Yaml)),
        ("CLAUDE.md", None),
        ("LICENSE", None),
    ];

    for (path, tongue) in told {
        assert_eq!(Tongue::of(Path::new(path)), tongue, "{path}");
    }
}

#[test]
fn every_kind_of_rust_comment_is_found_where_it_starts() {
    let source = "\
fn main() {
    let x = 1; // trailing
    /// a doc line
    //! an inner doc line
    /* a block */
    let y = 2;
}
";

    assert_eq!(
        comments_of(source, Tongue::Rust),
        [
            Comment {
                line: 2,
                text: "// trailing".to_owned()
            },
            Comment {
                line: 3,
                text: "/// a doc line".to_owned()
            },
            Comment {
                line: 4,
                text: "//! an inner doc line".to_owned()
            },
            Comment {
                line: 5,
                text: "/* a block */".to_owned()
            },
        ]
    );
}

#[test]
fn a_rust_block_nests_and_is_counted_once_where_it_opens() {
    let source = "let a = 1;\n/* outer /* inner */ still outer\n*/ let b = 2; // after\n";

    assert_eq!(lines(source, Tongue::Rust), [2, 3]);
}

#[test]
fn a_slang_block_ends_at_its_first_close() {
    let source = "/* one /* two */ float x; // three\n";
    let found = comments_of(source, Tongue::Slang);

    assert_eq!(found.len(), 2);
    assert_eq!(found[0].text, "/* one /* two */");
    assert_eq!(found[1].text, "// three");
}

#[test]
fn slashes_inside_a_rust_string_are_text() {
    assert!(silent(
        r#"const LINK: &str = "https://example.org/a/*b*/c";"#,
        Tongue::Rust
    ));
    assert!(silent(
        r#"let quoted = "she said \"// no\" twice";"#,
        Tongue::Rust
    ));
    assert!(silent(
        r#"let bytes = b"// bytes"; let c = c"/* c */";"#,
        Tongue::Rust
    ));
    assert!(silent(
        "let spread = \"first\n// second line of one string\n\";",
        Tongue::Rust
    ));
}

#[test]
fn slashes_inside_a_raw_string_are_text_until_its_own_close() {
    assert!(silent(r###"let raw = r"// raw";"###, Tongue::Rust));
    assert!(silent(
        r###"let raw = r#"a "quoted" // part"#;"###,
        Tongue::Rust
    ));
    assert!(silent(
        r###"let raw = br##"one "# two // three"##;"###,
        Tongue::Rust
    ));
    assert_eq!(
        lines(r###"let raw = r#"inside"#; // outside"###, Tongue::Rust),
        [1]
    );
}

#[test]
fn a_raw_identifier_opens_no_string() {
    assert_eq!(
        lines("let r#type = 1; // seen\nlet more = \"x\";\n", Tongue::Rust),
        [1]
    );
}

#[test]
fn a_quote_in_a_character_opens_no_string() {
    assert_eq!(lines("let q = '\"'; // seen\n", Tongue::Rust), [1]);
    assert_eq!(lines("let q = '\\''; // seen\n", Tongue::Rust), [1]);
    assert_eq!(
        lines("let q = b'/'; let s = '/'; // seen\n", Tongue::Rust),
        [1]
    );
    assert_eq!(lines("let q = '\\u{2f}'; // seen\n", Tongue::Rust), [1]);
}

#[test]
fn a_lifetime_opens_no_character() {
    let source =
        "fn held<'a>(text: &'a str) -> &'a str { text } // seen\n'outer: loop { break 'outer; }\n";

    assert_eq!(lines(source, Tongue::Rust), [1]);
}

#[test]
fn a_division_is_no_comment() {
    assert!(silent(
        "let half = whole / 2; let rate = a / b / c;",
        Tongue::Rust
    ));
}

#[test]
fn a_block_left_open_runs_to_the_end_without_hanging() {
    assert_eq!(
        lines("let a = 1;\n/* never closed\nlet b = 2;\n", Tongue::Rust),
        [2]
    );
    assert!(silent(
        "let open = \"never closed\n// inside it",
        Tongue::Rust
    ));
}

#[test]
fn a_toml_hash_is_a_comment_wherever_no_string_holds_it() {
    let source = "\
[package]
name = \"laurus\" # trailing
# whole line
version = \"0.1.0\"
";

    assert_eq!(lines(source, Tongue::Toml), [2, 3]);
}

#[test]
fn a_hash_inside_a_toml_string_is_text() {
    assert!(silent("colour = \"#ff8800\"\n", Tongue::Toml));
    assert!(silent("literal = 'a # b'\n", Tongue::Toml));
    assert!(silent("escaped = \"a \\\" # b\"\n", Tongue::Toml));
    assert!(silent(
        "long = \"\"\"\nfirst # line\n\"quoted\" # too\n\"\"\"\n",
        Tongue::Toml
    ));
    assert!(silent("long = '''\nfirst # line\n'''\n", Tongue::Toml));
    assert_eq!(
        lines("long = \"\"\"\ninside # it\n\"\"\" # after\n", Tongue::Toml),
        [3]
    );
}

#[test]
fn a_shell_hash_is_a_comment_only_where_a_word_starts() {
    let source = "\
#!/bin/sh
echo \"$#\" ${#name} a#b
echo done # trailing
# whole line
echo '# quoted' \"# quoted\" \\# escaped
run;# after a break
";

    assert_eq!(lines(source, Tongue::Shell), [3, 4, 6]);
}

#[test]
fn a_shebang_is_allowed_on_the_first_line_alone() {
    assert!(silent("#!/usr/bin/env bash\nset -e\n", Tongue::Shell));
    assert_eq!(lines("set -e\n#!/usr/bin/env bash\n", Tongue::Shell), [2]);
}

#[test]
fn a_yaml_hash_is_a_comment_only_after_a_space() {
    let source = "\
name: build # trailing
# whole line
colour: \"#ff8800\"
anchor: a#b
said: don't # still seen
quoted: 'it''s # inside'
";

    assert_eq!(lines(source, Tongue::Yaml), [1, 2, 5]);
}

#[test]
fn tokens_keep_what_a_string_says_and_drop_what_is_in_a_comment() {
    let source = r###"let a = "x\"y"; // include
/* "b" */ let c = r#"d "e" f"#; 'g'"###;

    let texts: Vec<Token> = tokens_of(source)
        .into_iter()
        .filter(|token| matches!(token, Token::Text(_)))
        .collect();

    assert_eq!(
        texts,
        [
            Token::Text("x\"y".to_owned()),
            Token::Text("d \"e\" f".to_owned()),
        ]
    );
}

#[test]
fn a_string_left_open_is_no_end_of_the_tokens_it_hangs_on() {
    assert_eq!(
        tokens_of("a \""),
        [Token::Word("a".to_owned()), Token::Text(String::new())]
    );
}
