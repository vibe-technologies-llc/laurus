#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    Value(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Phrase {
    pieces: Vec<Piece>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NamesNoValue;

const OPENS: char = '{';
const CLOSES: char = '}';

pub fn is_a_name(word: &str) -> bool {
    !word.is_empty()
        && word
            .chars()
            .all(|letter| letter.is_alphanumeric() || matches!(letter, '_' | '-'))
}

impl Phrase {
    pub fn read(text: &str) -> (Self, Option<NamesNoValue>) {
        let mut pieces = Vec::new();
        let mut plain = String::new();
        let mut wrong = None;
        let mut left = text;

        while let Some(at) = left.find([OPENS, CLOSES]) {
            let (before, brace) = left.split_at(at);

            plain.push_str(before);

            if let Some(after) = ["{{", "}}"]
                .iter()
                .find_map(|twice| brace.strip_prefix(twice))
            {
                plain.push_str(&brace[..1]);
                left = after;

                continue;
            }

            let named = brace
                .strip_prefix(OPENS)
                .and_then(|within| within.split_once(CLOSES))
                .filter(|(name, _)| is_a_name(name));

            if let Some((name, after)) = named {
                if !plain.is_empty() {
                    pieces.push(Piece::Text(std::mem::take(&mut plain)));
                }

                pieces.push(Piece::Value(name.to_owned()));
                left = after;
            } else {
                plain.push_str(&brace[..1]);
                left = &brace[1..];
                wrong = Some(NamesNoValue);
            }
        }

        plain.push_str(left);

        if !plain.is_empty() {
            pieces.push(Piece::Text(plain));
        }

        (Self { pieces }, wrong)
    }

    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.pieces.iter().filter_map(|piece| match piece {
            Piece::Value(name) => Some(name.as_str()),
            Piece::Text(_) => None,
        })
    }

    pub fn text_alone(&self) -> String {
        let pieces: Vec<&str> = self
            .pieces
            .iter()
            .filter_map(|piece| match piece {
                Piece::Text(text) => Some(text.as_str()),
                Piece::Value(_) => None,
            })
            .collect();

        pieces.join(" ")
    }

    pub fn as_written(&self) -> String {
        self.pieces
            .iter()
            .map(|piece| match piece {
                Piece::Text(text) => text.replace(OPENS, "{{").replace(CLOSES, "}}"),
                Piece::Value(name) => format!("{OPENS}{name}{CLOSES}"),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{NamesNoValue, Phrase, Piece};

    fn text(text: &str) -> Piece {
        Piece::Text(text.to_owned())
    }

    fn value(name: &str) -> Piece {
        Piece::Value(name.to_owned())
    }

    #[test]
    fn a_name_in_braces_stands_for_a_value_and_a_brace_written_twice_for_itself() {
        let (phrase, wrong) = Phrase::read("{who} has {coins} {{coins}}");

        assert_eq!(wrong, None);
        assert_eq!(
            phrase.pieces(),
            [
                value("who"),
                text(" has "),
                value("coins"),
                text(" {coins}")
            ]
        );
        assert_eq!(phrase.names().collect::<Vec<_>>(), ["who", "coins"]);
        assert_eq!(phrase.as_written(), "{who} has {coins} {{coins}}");
    }

    #[test]
    fn a_brace_that_names_nothing_is_written_as_it_is_and_told_of() {
        for says in ["{", "a {", "{} left", "{a b}", "}", "{{}", "over {who"] {
            let (phrase, wrong) = Phrase::read(says);

            assert_eq!(wrong, Some(NamesNoValue), "{says}");
            assert_eq!(phrase.names().count(), 0, "{says}");
        }

        assert_eq!(Phrase::read("{} left").0.pieces(), [text("{} left")]);
        assert_eq!(Phrase::read("").0.pieces(), []);
    }
}
