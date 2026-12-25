use std::rc::Rc;

use super::NotUntold;

pub const MOST_BYTES_OF_A_TEXT: usize = 1 << 20;
pub const MOST_WORDS_OF_A_TEXT: usize = 1 << 17;

const PAIRS: [&str; 19] = [
    "<<=", ">>=", "==", "!=", "<=", ">=", "&&", "||", "<<", ">>", "+=", "-=", "*=", "/=", "%=",
    "&=", "|=", "^=", "::",
];
const DOUBLED: [&str; 2] = ["++", "--"];
const SINGLE: &str = "+-*/%=<>!&|^~?:;,.(){}[]#";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Name,
    Number,
    Text,
    Sign,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub kind: Kind,
    pub says: Rc<str>,
    pub from: usize,
    pub to: usize,
    pub line: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    pub line: u32,
    pub says: String,
}

#[derive(Clone, Debug, Default)]
pub struct Words {
    pub each: Vec<Word>,
    pub comments: Vec<Comment>,
}

fn ends_a_comment(rest: &str) -> usize {
    rest.find('\n').unwrap_or(rest.len())
}

fn ends_a_number(rest: &str) -> usize {
    let bytes = rest.as_bytes();
    let mut at = 0;

    while at < bytes.len() {
        let byte = bytes[at];
        let is_of_an_exponent = matches!(byte, b'+' | b'-')
            && at > 0
            && matches!(bytes[at - 1], b'e' | b'E')
            && !rest.starts_with("0x")
            && !rest.starts_with("0X");

        if !(byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'_' || is_of_an_exponent) {
            break;
        }

        at += 1;
    }

    at
}

fn ends_a_name(rest: &str) -> usize {
    rest.find(|letter: char| !(letter.is_alphanumeric() || letter == '_'))
        .unwrap_or(rest.len())
}

fn ends_a_text(rest: &str) -> Option<usize> {
    let mut letters = rest.char_indices().skip(1);

    while let Some((at, letter)) = letters.next() {
        match letter {
            '"' => return Some(at + 1),

            '\\' => {
                letters.next();
            }

            '\n' => return None,
            _ => {}
        }
    }

    None
}

fn sign_at(rest: &str) -> Option<&str> {
    PAIRS
        .iter()
        .chain(&DOUBLED)
        .find(|sign| rest.starts_with(**sign))
        .map(|sign| &rest[..sign.len()])
        .or_else(|| {
            let first = rest.chars().next()?;

            SINGLE.contains(first).then(|| &rest[..first.len_utf8()])
        })
}

impl Words {
    pub fn of(text: &str) -> Result<Self, NotUntold> {
        if text.len() > MOST_BYTES_OF_A_TEXT {
            return Err(NotUntold::IsTooLong);
        }

        let mut words = Self::default();
        let mut at = 0;
        let mut line = 1;

        while at < text.len() {
            let rest = &text[at..];
            let Some(first) = rest.chars().next() else {
                break;
            };

            if first == '\n' {
                line += 1;
                at += 1;
                continue;
            }

            if first.is_whitespace() || first == '\\' {
                at += first.len_utf8();
                continue;
            }

            if rest.starts_with("//") {
                let end = ends_a_comment(rest);

                words.comments.push(Comment {
                    line,
                    says: rest[..end].to_owned(),
                });
                at += end;
                continue;
            }

            if let Some(body) = rest.strip_prefix("/*") {
                let end = body
                    .find("*/")
                    .map(|end| end + 4)
                    .ok_or(NotUntold::IsNotClosed { line })?;

                words.comments.push(Comment {
                    line,
                    says: rest[..end].to_owned(),
                });
                line += rest[..end].matches('\n').count() as u32;
                at += end;
                continue;
            }

            let is_a_number = first.is_ascii_digit()
                || first == '.' && rest[1..].starts_with(|next: char| next.is_ascii_digit());

            let (kind, length) = if is_a_number {
                (Kind::Number, ends_a_number(rest))
            } else if first.is_alphabetic() || first == '_' {
                (Kind::Name, ends_a_name(rest))
            } else if first == '"' {
                (
                    Kind::Text,
                    ends_a_text(rest).ok_or(NotUntold::IsNotClosed { line })?,
                )
            } else {
                let sign = sign_at(rest).ok_or(NotUntold::HasAStrangeLetter { line })?;

                (Kind::Sign, sign.len())
            };

            if words.each.len() == MOST_WORDS_OF_A_TEXT {
                return Err(NotUntold::IsTooLong);
            }

            words.each.push(Word {
                kind,
                says: Rc::from(&rest[..length]),
                from: at,
                to: at + length,
                line,
            });
            at += length;
        }

        Ok(words)
    }
}
