use std::{iter::Peekable, str::Chars};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Quoted {
    pub line: usize,
    pub text: String,
}

struct Reader<'a> {
    rest: Peekable<Chars<'a>>,
    line: usize,
    found: Vec<Quoted>,
    braces_within: Vec<usize>,
}

pub fn quoted_in(script: &str) -> Vec<Quoted> {
    let mut reader = Reader {
        rest: script.chars().peekable(),
        line: 1,
        found: Vec::new(),
        braces_within: Vec::new(),
    };

    reader.reads();
    reader.found
}

impl Reader<'_> {
    fn next(&mut self) -> Option<char> {
        let next = self.rest.next();

        self.line += usize::from(next == Some('\n'));

        next
    }

    fn goes_past(&mut self, what: char) -> bool {
        let is_there = self.rest.peek() == Some(&what);

        if is_there {
            self.next();
        }

        is_there
    }

    fn reads(&mut self) {
        while let Some(letter) = self.next() {
            match letter {
                '"' => self.text(),
                '`' => self.text_with_values(true),
                '\'' => self.letter(),
                '/' if self.goes_past('/') => while !matches!(self.next(), None | Some('\n')) {},
                '/' if self.goes_past('*') => self.remark(),

                '{' => {
                    if let Some(deep) = self.braces_within.last_mut() {
                        *deep += 1;
                    }
                }

                '}' => match self.braces_within.last_mut() {
                    Some(0) => {
                        self.braces_within.pop();
                        self.text_with_values(false);
                    }

                    Some(deep) => *deep -= 1,
                    None => {}
                },

                _ => {}
            }
        }
    }

    fn text(&mut self) {
        let line = self.line;
        let mut text = String::new();

        while let Some(letter) = self.next() {
            match letter {
                '"' => {
                    self.found.push(Quoted { line, text });

                    return;
                }

                '\\' => {
                    text.push(letter);
                    text.extend(self.next());
                }

                _ => text.push(letter),
            }
        }
    }

    fn text_with_values(&mut self, begins: bool) {
        let line = self.line;
        let mut text = String::new();

        while let Some(letter) = self.next() {
            match letter {
                '`' => {
                    if begins {
                        self.found.push(Quoted { line, text });
                    }

                    return;
                }

                '$' if self.goes_past('{') => {
                    self.braces_within.push(0);

                    return;
                }

                _ => text.push(letter),
            }
        }
    }

    fn letter(&mut self) {
        while let Some(letter) = self.next() {
            match letter {
                '\'' | '\n' => return,

                '\\' => {
                    self.next();
                }

                _ => {}
            }
        }
    }

    fn remark(&mut self) {
        let mut deep = 1;

        while deep > 0
            && let Some(letter) = self.next()
        {
            if letter == '*' && self.goes_past('/') {
                deep -= 1;
            } else if letter == '/' && self.goes_past('*') {
                deep += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::quoted_in;

    #[test]
    fn what_stands_in_quotes_is_found_with_its_line_and_what_stands_in_a_remark_is_not() {
        let script = "let door = entity(\"hut/door\"); // \"not-this\"
/* \"nor\" /* nested \"this\" */ \"or this\" */ let mark = '\"';
let said = `lamp`;
let other = `the ${if lit { \"lamp-2\" } else { `lamp-${3}` }} is
lit`; let after = \"with \\\" in it\";
\"never closed";

        let found: Vec<_> = quoted_in(script)
            .into_iter()
            .map(|quoted| (quoted.line, quoted.text))
            .collect();

        assert_eq!(
            found,
            [
                (1, "hut/door".to_owned()),
                (3, "lamp".to_owned()),
                (4, "lamp-2".to_owned()),
                (5, "with \\\" in it".to_owned()),
            ]
        );
    }

    #[test]
    fn values_within_values_are_read_however_deep_they_go() {
        let script = format!("{}\"lamp\"", "`${".repeat(200_000));

        assert_eq!(quoted_in(&script).len(), 1);
    }
}
