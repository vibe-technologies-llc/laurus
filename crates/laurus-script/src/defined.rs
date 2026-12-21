use std::ops::Range;

use crate::token::{Sort, Token, tokens_in};

const OPENS: [&str; 2] = ["{", "${"];
const CLOSES: &str = "}";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Defines {
    Function { takes: usize, body: Range<usize> },
    Variable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Defined {
    pub name: String,
    pub what: Defines,
    pub span: Range<usize>,
}

struct Walk<'a> {
    source: &'a str,
    tokens: Vec<Token>,
    at: usize,
    found: Vec<Defined>,
}

pub fn defined_in(source: &str) -> Vec<Defined> {
    let tokens = tokens_in(source)
        .into_iter()
        .filter(|token| token.sort != Sort::Remark)
        .collect();
    let mut walk = Walk {
        source,
        tokens,
        at: 0,
        found: Vec::new(),
    };

    walk.walks();
    walk.found.sort_by_key(|defined| defined.span.start);
    walk.found
}

impl Walk<'_> {
    fn said(&self, at: usize) -> Option<(Sort, &str)> {
        let token = self.tokens.get(at)?;

        Some((token.sort, &self.source[token.span.clone()]))
    }

    fn name_at(&self, at: usize) -> Option<(String, Range<usize>)> {
        let token = self
            .tokens
            .get(at)
            .filter(|token| token.sort == Sort::Name)?;

        Some((
            self.source[token.span.clone()].to_owned(),
            token.span.clone(),
        ))
    }

    fn variable_at(&mut self, at: usize) -> bool {
        let Some((name, span)) = self.name_at(at) else {
            return false;
        };

        self.found.push(Defined {
            name,
            what: Defines::Variable,
            span,
        });

        true
    }

    fn walks(&mut self) {
        while let Some((sort, said)) = self.said(self.at) {
            match (sort, said) {
                (Sort::Keyword, "fn") => self.function(),

                (Sort::Keyword, "let" | "const") => {
                    self.variable_at(self.at + 1);
                }

                (Sort::Keyword, "for" | "catch") => self.loop_names(),
                _ => {}
            }

            self.at += 1;
        }
    }

    fn loop_names(&mut self) {
        let mut at = self.at + 1;

        let is_in_brackets = self.said(at) == Some((Sort::Punctuation, "("));

        if is_in_brackets {
            at += 1;
        }

        while self.variable_at(at) {
            at += 1;

            if !is_in_brackets || self.said(at) != Some((Sort::Punctuation, ",")) {
                break;
            }

            at += 1;
        }
    }

    fn function(&mut self) {
        let Some((name, span)) = self.name_at(self.at + 1) else {
            return;
        };
        let mut at = self.at + 2;
        let mut takes = 0;

        if self.said(at) == Some((Sort::Punctuation, "(")) {
            at += 1;

            while let Some((sort, said)) = self.said(at) {
                match (sort, said) {
                    (Sort::Punctuation, ")") => {
                        at += 1;
                        break;
                    }

                    (Sort::Name, _) => {
                        self.variable_at(at);
                        takes += 1;
                    }

                    (Sort::Punctuation, ",") => {}
                    _ => break,
                }

                at += 1;
            }
        }

        let body = self.body_from(at);

        self.found.push(Defined {
            name,
            what: Defines::Function { takes, body },
            span,
        });
    }

    fn body_from(&self, at: usize) -> Range<usize> {
        let Some(opens) = self
            .tokens
            .get(at)
            .filter(|token| &self.source[token.span.clone()] == "{")
        else {
            let after = self
                .tokens
                .get(at.saturating_sub(1))
                .map_or(self.source.len(), |token| token.span.end);

            return after..after;
        };

        let mut deep = 0_usize;

        for token in &self.tokens[at..] {
            let said = &self.source[token.span.clone()];

            if token.sort != Sort::Punctuation {
                continue;
            }

            if OPENS.contains(&said) {
                deep += 1;
            } else if said == CLOSES {
                deep -= 1;

                if deep == 0 {
                    return opens.span.start..token.span.end;
                }
            }
        }

        opens.span.start..self.source.len()
    }
}
