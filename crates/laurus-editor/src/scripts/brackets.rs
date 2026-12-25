use std::ops::Range;

use laurus_script::{Sort, Token};

const OPENERS: [char; 3] = ['(', '[', '{'];
const CLOSERS: [char; 3] = [')', ']', '}'];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Beside {
    Paired { this: usize, other: usize },
    Alone(usize),
}

impl Beside {
    pub fn marked(&self) -> Vec<Range<usize>> {
        match *self {
            Self::Paired { this, other } => vec![this..this + 1, other..other + 1],
            Self::Alone(_) => Vec::new(),
        }
    }

    pub fn wrong(&self) -> Option<Range<usize>> {
        match *self {
            Self::Alone(at) => Some(at..at + 1),
            Self::Paired { .. } => None,
        }
    }
}

fn brackets_of<'a>(text: &'a str, tokens: &'a [Token]) -> impl Iterator<Item = (usize, char)> + 'a {
    tokens
        .iter()
        .filter(|token| token.sort == Sort::Punctuation)
        .filter_map(|token| {
            let (at, letter) = text.get(token.span.clone())?.char_indices().next_back()?;

            (OPENERS.contains(&letter) || CLOSERS.contains(&letter))
                .then_some((token.span.start + at, letter))
        })
}

fn opens(closer: char) -> char {
    match closer {
        ')' => '(',
        ']' => '[',
        _ => '{',
    }
}

pub fn pair_of(text: &str, tokens: &[Token], at: usize) -> Option<Beside> {
    let mut open: Vec<(usize, char)> = Vec::new();
    let mut is_a_bracket = false;

    for (here, letter) in brackets_of(text, tokens) {
        is_a_bracket |= here == at;

        if OPENERS.contains(&letter) {
            open.push((here, letter));

            continue;
        }

        let opener = open.iter().rposition(|(_, held)| *held == opens(letter));
        let Some(opener) = opener else {
            continue;
        };
        let (from, _) = open[opener];

        open.truncate(opener);

        if at == from {
            return Some(Beside::Paired {
                this: from,
                other: here,
            });
        }

        if at == here {
            return Some(Beside::Paired {
                this: here,
                other: from,
            });
        }
    }

    is_a_bracket.then_some(Beside::Alone(at))
}

pub fn beside(text: &str, tokens: &[Token], caret: usize) -> Option<Beside> {
    let before = text.get(..caret)?.char_indices().next_back();

    [Some(caret), before.map(|(at, _)| at)]
        .into_iter()
        .flatten()
        .find_map(|at| pair_of(text, tokens, at))
}

#[cfg(test)]
mod tests {
    use laurus_script::tokens_in;

    use super::{Beside, beside};

    fn at(text: &str, caret: usize) -> Option<Beside> {
        beside(text, &tokens_in(text), caret)
    }

    #[test]
    fn the_other_of_a_bracket_is_found_from_either_side_of_either() {
        let text = "fn a() { [1, #{ b: (2) }] }";
        let opened = text.find('{').expect("a brace");
        let closed = text.len() - 1;
        let pair = Some(Beside::Paired {
            this: opened,
            other: closed,
        });
        let back = Some(Beside::Paired {
            this: closed,
            other: opened,
        });

        assert_eq!(at(text, opened), pair);
        assert_eq!(at(text, opened + 1), pair);
        assert_eq!(at(text, closed), back);
        assert_eq!(at(text, closed + 1), back);
        assert_eq!(
            at(text, text.find("#{").expect("a map") + 1),
            Some(Beside::Paired {
                this: text.find("#{").expect("a map") + 1,
                other: text.find("}]").expect("its end"),
            })
        );
    }

    #[test]
    fn a_bracket_in_a_string_or_a_comment_is_none() {
        let text = "let a = \"(\"; // )\nlet b = (1);";

        assert_eq!(at(text, text.find('"').expect("a string") + 1), None);
        assert_eq!(at(text, text.find(')').expect("a remark")), None);
    }

    #[test]
    fn one_with_no_other_is_told_as_alone_and_what_is_inside_still_pairs() {
        let text = "{ ( }";

        assert_eq!(at(text, 2), Some(Beside::Alone(2)));
        assert_eq!(
            at(text, 0),
            Some(Beside::Paired { this: 0, other: 4 })
        );
        assert_eq!(at(")", 0), Some(Beside::Alone(0)));
    }
}
