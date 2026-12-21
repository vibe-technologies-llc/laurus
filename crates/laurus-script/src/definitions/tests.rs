use std::collections::BTreeSet;

use laurus_scene::Registry;

use super::type_of_part;
use crate::{script::Script, scripting::Scripting, tongue::is_reached_by_a_dot, verbs::VERBS};

const BUILT_IN: [&str; 7] = ["bool", "int", "float", "String", "Array", "Map", "?"];
const OPERATORS: [&str; 6] = ["+", "-", "*", "/", "==", "!="];

#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Word(String),
    Mark(&'static str),
    Doc,
}

fn tokens(text: &str) -> Vec<Token> {
    const MARKS: [&str; 18] = [
        "...", "->", "#{", "==", "!=", "(", ")", "[", "]", "{", "}", ",", ":", ";", "|", "=", "?",
        "+",
    ];
    const LONE: [&str; 3] = ["-", "*", "/"];

    let mut tokens = Vec::new();
    let mut rest = text;

    while let Some(letter) = rest.chars().next() {
        if letter.is_whitespace() {
            rest = &rest[letter.len_utf8()..];
        } else if rest.starts_with("///") {
            tokens.push(Token::Doc);
            rest = rest.find('\n').map_or("", |end| &rest[end..]);
        } else if let Some(mark) = MARKS
            .iter()
            .chain(&LONE)
            .find(|mark| rest.starts_with(**mark))
        {
            tokens.push(Token::Mark(mark));
            rest = &rest[mark.len()..];
        } else {
            let end = rest
                .find(|letter: char| !(letter.is_alphanumeric() || letter == '_'))
                .unwrap_or(rest.len());

            assert!(end > 0, "a letter no definition holds: {letter:?}");

            tokens.push(Token::Word(rest[..end].to_owned()));
            rest = &rest[end..];
        }
    }

    tokens
}

struct Reading {
    tokens: Vec<Token>,
    at: usize,
    types_used: BTreeSet<String>,
    types_declared: BTreeSet<String>,
    functions: BTreeSet<String>,
    getters: BTreeSet<String>,
    operators: BTreeSet<String>,
}

impl Reading {
    fn next(&mut self) -> Token {
        let token = self.tokens.get(self.at).cloned().expect("more to read");

        self.at += 1;
        token
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn mark(&mut self, mark: &'static str) {
        assert_eq!(self.next(), Token::Mark(mark), "at {}", self.at);
    }

    fn word(&mut self) -> String {
        match self.next() {
            Token::Word(word) => word,
            other => panic!("a word, not {other:?} at {}", self.at),
        }
    }

    fn docs(&mut self) {
        while self.peek() == Some(&Token::Doc) {
            self.at += 1;
        }
    }

    fn a_type(&mut self) {
        loop {
            match self.next() {
                Token::Mark("?") => {}

                Token::Mark("(") => self.mark(")"),

                Token::Mark("[") => {
                    self.a_type();
                    self.mark("]");
                }

                Token::Mark("#{") => loop {
                    self.word();
                    self.mark(":");
                    self.a_type();

                    match self.next() {
                        Token::Mark(",") => {}
                        Token::Mark("}") => break,
                        other => panic!("{other:?} in a table's type"),
                    }
                },

                Token::Word(word) => {
                    self.types_used.insert(word);
                }

                other => panic!("{other:?} is no type"),
            }

            if self.peek() == Some(&Token::Mark("|")) {
                self.at += 1;
            } else {
                return;
            }
        }
    }

    fn function(&mut self) {
        let name = self.word();

        if name == "get" || name == "set" {
            let named = self.word();

            if name == "get" {
                self.getters.insert(named);
            }
        } else {
            self.functions.insert(name);
        }

        self.mark("(");

        while self.peek() != Some(&Token::Mark(")")) {
            self.word();
            self.mark(":");
            self.a_type();

            if self.peek() == Some(&Token::Mark(",")) {
                self.at += 1;
            }
        }

        self.mark(")");

        if self.peek() == Some(&Token::Mark("->")) {
            self.at += 1;
            self.a_type();
        }
    }

    fn operator(&mut self) {
        let Token::Mark(operator) = self.next() else {
            panic!("an operator");
        };

        self.operators.insert(operator.to_owned());
        self.mark("(");

        while self.peek() != Some(&Token::Mark(")")) {
            self.a_type();

            if self.peek() == Some(&Token::Mark(",")) {
                self.at += 1;
            }
        }

        self.mark(")");
        self.mark("->");
        self.a_type();
    }

    fn statement(&mut self) {
        self.docs();

        match self.word().as_str() {
            "fn" => self.function(),
            "op" => self.operator(),

            "let" => {
                self.word();
                self.mark(":");
                self.a_type();
            }

            "type" => {
                let name = self.word();

                self.types_declared.insert(name);
                self.mark("=");
                self.mark("...");
            }

            "module" => {
                self.word();
                self.mark("{");

                while self.peek() != Some(&Token::Mark("}")) {
                    self.statement();
                }

                self.mark("}");

                return;
            }

            other => panic!("{other} begins no definition"),
        }

        self.mark(";");
    }

    fn read(text: &str) -> Self {
        let mut reading = Self {
            tokens: tokens(text),
            at: 0,
            types_used: BTreeSet::new(),
            types_declared: BTreeSet::new(),
            functions: BTreeSet::new(),
            getters: BTreeSet::new(),
            operators: BTreeSet::new(),
        };

        reading.docs();

        assert_eq!(reading.word(), "module");
        assert_eq!(reading.word(), "static");

        reading.mark(";");

        while reading.peek().is_some() {
            reading.statement();
        }

        reading
    }
}

fn scripting() -> Scripting {
    Scripting::of(&Registry::default().with::<Script>(), VERBS)
}

#[test]
fn the_definitions_read_as_a_rhai_language_server_reads_them() {
    let scripting = scripting();
    let written = scripting.definitions();

    let reading = Reading::read(&written);

    let unknown: Vec<&String> = reading
        .types_used
        .iter()
        .filter(|used| {
            !BUILT_IN.contains(&used.as_str()) && !reading.types_declared.contains(*used)
        })
        .collect();

    assert!(unknown.is_empty(), "types nothing declares: {unknown:?}");
    assert!(written.starts_with("/// "));
    assert!(written.contains("\nmodule static;\n"));
    assert!(written.contains("\nlet me: entity;\n"));
}

#[test]
fn the_definitions_hold_every_verb_hook_handle_part_and_field() {
    let scripting = scripting();
    let reading = Reading::read(&scripting.definitions());

    for verb in &scripting.verbs {
        assert!(reading.functions.contains(verb.name), "{}", verb.name);
    }

    for hook in &scripting.hooks {
        assert!(reading.functions.contains(hook.name()), "{}", hook.name());
    }

    for handle in &scripting.handles {
        assert!(
            reading.types_declared.contains(handle.name),
            "{}",
            handle.name
        );

        for member in handle.members {
            let found = reading.functions.contains(member.name)
                || reading.getters.contains(member.name)
                || reading.operators.contains(member.name);

            assert!(found, "{}.{}", handle.name, member.name);
        }
    }

    for part in scripting
        .parts
        .iter()
        .filter(|part| is_reached_by_a_dot(part.name))
    {
        assert!(
            reading.types_declared.contains(&type_of_part(part)),
            "{}",
            part.name
        );
        assert!(reading.getters.contains(part.name), "{}", part.name);

        for field in part
            .fields
            .iter()
            .filter(|field| is_reached_by_a_dot(field.name))
        {
            assert!(
                reading.getters.contains(field.name),
                "{}.{}",
                part.name,
                field.name
            );
        }
    }

    assert!(
        OPERATORS
            .iter()
            .all(|operator| reading.operators.contains(*operator))
    );
}

#[test]
fn the_definitions_say_what_every_part_and_field_is_for() {
    let scripting = scripting();
    let written = scripting.definitions();

    for part in scripting
        .parts
        .iter()
        .filter(|part| is_reached_by_a_dot(part.name))
    {
        assert!(written.contains(part.says), "{}", part.name);

        for field in part.fields {
            assert!(written.contains(field.says), "{}.{}", part.name, field.name);
        }
    }
}

#[test]
fn what_rhai_keeps_for_itself_is_left_out_and_a_wrong_definition_is_caught() {
    let scripting = scripting();

    assert!(!is_reached_by_a_dot("static"));
    assert!(is_reached_by_a_dot("lamp"));
    assert!(scripting.part_named("static").is_some());
    assert!(!scripting.definitions().contains("fn get static("));

    for wrong in [
        "module static;\nfn find(id String) -> entity;",
        "module static;\nfn find(id: String) -> entity",
        "module static;\ntype entity = entity;",
        "fn find(id: String);",
    ] {
        let read = std::panic::catch_unwind(|| Reading::read(wrong));

        assert!(read.is_err(), "{wrong}");
    }
}
