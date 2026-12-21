#[cfg(test)]
mod tests;

use std::ops::Range;

use crate::{handle::Way, scripting::Scripting};

pub const ME: &str = "me";

const KEYWORDS: &[&str] = &[
    "true",
    "false",
    "let",
    "const",
    "if",
    "else",
    "switch",
    "do",
    "while",
    "until",
    "loop",
    "for",
    "in",
    "continue",
    "break",
    "return",
    "throw",
    "try",
    "catch",
    "fn",
    "private",
    "import",
    "export",
    "as",
    "global",
    "this",
    "use",
    "Fn",
    "call",
    "curry",
    "print",
    "debug",
    "type_of",
    "is_def_var",
    "is_def_fn",
    "is_shared",
];
const OPERATORS: &[&str] = &[
    "..=", "**=", "<<=", ">>=", "...", "..", "::", "=>", "==", "!=", "<=", ">=", "&&", "||", "+=",
    "-=", "*=", "/=", "%=", "^=", "&=", "|=", "**", "<<", ">>", "?.", "??", "->",
];
const DOTS: [&str; 2] = [".", "?."];
const FN: &str = "fn";

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Sort {
    Keyword,
    Name,
    Verb,
    Hook,
    Handle,
    Part,
    Text,
    Number,
    Operator,
    Punctuation,
    Remark,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct Token {
    pub sort: Sort,
    pub span: Range<usize>,
}

struct Lexer<'a> {
    source: &'a str,
    at: usize,
    tokens: Vec<Token>,
    braces_within: Vec<usize>,
}

pub fn tokens_in(source: &str) -> Vec<Token> {
    let mut lexer = Lexer {
        source,
        at: 0,
        tokens: Vec::new(),
        braces_within: Vec::new(),
    };

    lexer.reads();
    lexer.tokens
}

pub fn is_a_letter_of_a_name(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

impl Lexer<'_> {
    fn peek(&self) -> Option<char> {
        self.source[self.at..].chars().next()
    }

    fn peek_second(&self) -> Option<char> {
        self.source[self.at..].chars().nth(1)
    }

    fn bump(&mut self) -> Option<char> {
        let letter = self.peek()?;

        self.at += letter.len_utf8();

        Some(letter)
    }

    fn bump_while(&mut self, keeps: impl Fn(char) -> bool) {
        while self.peek().is_some_and(&keeps) {
            self.bump();
        }
    }

    fn push(&mut self, sort: Sort, from: usize) {
        if from < self.at {
            self.tokens.push(Token {
                sort,
                span: from..self.at,
            });
        }
    }

    fn reads(&mut self) {
        while let Some(letter) = self.peek() {
            let from = self.at;

            match letter {
                letter if letter.is_whitespace() => {
                    self.bump();
                }

                '/' if self.peek_second() == Some('/') => {
                    self.bump_while(|letter| letter != '\n');
                    self.push(Sort::Remark, from);
                }

                '/' if self.peek_second() == Some('*') => self.remark(from),
                '"' => self.text(from, '"'),
                '\'' => self.text(from, '\''),

                '`' => {
                    self.bump();
                    self.text_with_values(from);
                }

                letter if letter.is_ascii_digit() => self.number(from),
                letter if is_a_letter_of_a_name(letter) => self.word(from),

                '{' => {
                    if let Some(deep) = self.braces_within.last_mut() {
                        *deep += 1;
                    }

                    self.bump();
                    self.push(Sort::Punctuation, from);
                }

                '}' => {
                    self.bump();
                    self.push(Sort::Punctuation, from);

                    match self.braces_within.last_mut() {
                        Some(0) => {
                            self.braces_within.pop();
                            self.text_with_values(self.at);
                        }

                        Some(deep) => *deep -= 1,
                        None => {}
                    }
                }

                '(' | ')' | '[' | ']' | ',' | ';' => {
                    self.bump();
                    self.push(Sort::Punctuation, from);
                }

                _ => self.operator(from),
            }
        }
    }

    fn remark(&mut self, from: usize) {
        let mut deep = 0_usize;

        while let Some(letter) = self.bump() {
            match letter {
                '/' if self.peek() == Some('*') => {
                    self.bump();
                    deep += 1;
                }

                '*' if self.peek() == Some('/') => {
                    self.bump();
                    deep -= 1;

                    if deep == 0 {
                        break;
                    }
                }

                _ => {}
            }
        }

        self.push(Sort::Remark, from);
    }

    fn text(&mut self, from: usize, closes: char) {
        self.bump();

        while let Some(letter) = self.bump() {
            match letter {
                '\\' => {
                    self.bump();
                }

                '\n' if closes == '\'' => break,
                letter if letter == closes => break,
                _ => {}
            }
        }

        self.push(Sort::Text, from);
    }

    fn text_with_values(&mut self, from: usize) {
        while let Some(letter) = self.peek() {
            match letter {
                '`' => {
                    self.bump();
                    self.push(Sort::Text, from);

                    return;
                }

                '$' if self.peek_second() == Some('{') => {
                    self.push(Sort::Text, from);

                    let opens = self.at;

                    self.bump();
                    self.bump();
                    self.push(Sort::Punctuation, opens);
                    self.braces_within.push(0);

                    return;
                }

                _ => {
                    self.bump();
                }
            }
        }

        self.push(Sort::Text, from);
    }

    fn number(&mut self, from: usize) {
        let rest = &self.source[self.at..];
        let is_another_base = ["0x", "0o", "0b"].iter().any(|base| rest.starts_with(base));

        if is_another_base {
            self.bump();
            self.bump();
            self.bump_while(|letter| letter.is_ascii_alphanumeric() || letter == '_');
            self.push(Sort::Number, from);

            return;
        }

        let is_a_digit = |letter: char| letter.is_ascii_digit() || letter == '_';

        self.bump_while(is_a_digit);

        if self.peek() == Some('.') && self.peek_second().is_some_and(|next| next.is_ascii_digit())
        {
            self.bump();
            self.bump_while(is_a_digit);
        }

        let has_an_exponent = matches!(self.peek(), Some('e' | 'E'))
            && match self.peek_second() {
                Some('+' | '-') => self.source[self.at..]
                    .chars()
                    .nth(2)
                    .is_some_and(|letter| letter.is_ascii_digit()),
                Some(letter) => letter.is_ascii_digit(),
                None => false,
            };

        if has_an_exponent {
            self.bump();

            if matches!(self.peek(), Some('+' | '-')) {
                self.bump();
            }

            self.bump_while(is_a_digit);
        }

        self.push(Sort::Number, from);
    }

    fn word(&mut self, from: usize) {
        self.bump_while(is_a_letter_of_a_name);

        let sort = if KEYWORDS.contains(&&self.source[from..self.at]) {
            Sort::Keyword
        } else {
            Sort::Name
        };

        self.push(sort, from);
    }

    fn operator(&mut self, from: usize) {
        let rest = &self.source[self.at..];

        match OPERATORS
            .iter()
            .find(|operator| rest.starts_with(**operator))
        {
            Some(operator) => self.at += operator.len(),

            None => {
                self.bump();
            }
        }

        self.push(Sort::Operator, from);
    }
}

impl Scripting {
    pub fn tokens_of(&self, source: &str) -> Vec<Token> {
        let mut tokens = tokens_in(source);
        let mut before: Option<&str> = None;

        for token in &mut tokens {
            let said = &source[token.span.clone()];

            if token.sort == Sort::Name {
                token.sort = self.sort_of_a_name(said, before);
            }

            if token.sort != Sort::Remark {
                before = Some(said);
            }
        }

        tokens
    }

    fn sort_of_a_name(&self, name: &str, before: Option<&str>) -> Sort {
        if before.is_some_and(|before| DOTS.contains(&before)) {
            let is_a_field = self
                .parts
                .iter()
                .any(|part| part.fields.iter().any(|field| field.name == name));

            return if self.part_named(name).is_some() || is_a_field {
                Sort::Part
            } else if self.is_a_member(name) {
                Sort::Handle
            } else {
                Sort::Name
            };
        }

        if before == Some(FN) {
            return if self.hook_named(name).is_some() {
                Sort::Hook
            } else {
                Sort::Name
            };
        }

        let is_made = self.handles.iter().any(|handle| {
            handle
                .members
                .iter()
                .any(|member| member.way == Way::Made && member.name == name)
        });

        if name == ME {
            Sort::Handle
        } else if is_made || self.verbs_named(name).next().is_some() {
            Sort::Verb
        } else {
            Sort::Name
        }
    }

    fn is_a_member(&self, name: &str) -> bool {
        self.handles.iter().any(|handle| {
            handle.members.iter().any(|member| {
                member.name == name
                    && matches!(member.way, Way::Read | Way::ReadAndSet | Way::Called)
            })
        })
    }
}
