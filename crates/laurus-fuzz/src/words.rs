use crate::dice::Dice;

const CHANGES_AT_MOST: usize = 5;
const NESTED_AT_MOST: usize = 6000;
const REPEATED_AT_MOST: usize = 20_000;
const LINES_AT_MOST: usize = 8;
const NUMBERS: [&str; 26] = [
    "0",
    "-0",
    "-1",
    "1",
    "2",
    "255",
    "256",
    "65536",
    "2147483647",
    "-2147483648",
    "4294967295",
    "4294967296",
    "9007199254740993",
    "9223372036854775807",
    "-9223372036854775808",
    "18446744073709551615",
    "0.0",
    "-0.0",
    "1e-320",
    "1e-40",
    "1e38",
    "1e39",
    "-1e300",
    "1e400",
    "nan",
    "inf",
];
const TIMES: [f64; 9] = [-1.0, 0.001, 0.1, 0.5, 3.0, 10.0, 1e3, 1e6, 1e7];
const ODDITIES: [&str; 20] = [
    "\0",
    "\u{FEFF}",
    "\r",
    "\n",
    "\t",
    " ",
    "\"",
    "'",
    "\\",
    "\"\"\"",
    "'''",
    "#",
    "%2e%2e%2f",
    "../",
    "/",
    "\u{301}",
    "\u{202E}",
    "é",
    "🦀",
    "\u{10FFFF}",
];
const AROUND: [(&str, &str); 7] = [
    ("[", "]"),
    ("{", "}"),
    ("(", ")"),
    ("{ a = ", " }"),
    ("{\"a\":", "}"),
    ("-", ""),
    ("a.", ""),
];

pub fn broken(whole: &str, other: &str, words: &[String], dice: &mut Dice, most: usize) -> String {
    let mut text = whole.to_owned();

    for _ in 0..dice.few(CHANGES_AT_MOST) {
        text = changed(&text, other, words, dice, most);
        text.truncate(text.floor_char_boundary(most));
    }

    text
}

fn changed(text: &str, other: &str, words: &[String], dice: &mut Dice, most: usize) -> String {
    if dice.one_in(3) {
        lines_changed(text, other, dice)
    } else {
        pieces_changed(text, other, words, dice, most)
    }
}

fn lines_changed(text: &str, other: &str, dice: &mut Dice) -> String {
    let mut lines: Vec<&str> = text.split_inclusive('\n').collect();
    let others: Vec<&str> = other.split_inclusive('\n').collect();

    let at = dice.below(lines.len());
    let until = (at + dice.few(LINES_AT_MOST)).min(lines.len());

    match dice.below(6) {
        0 => {
            lines.drain(at..until);
        }

        1 => {
            let copied = lines[at..until].to_vec();

            lines.splice(at..at, copied);
        }

        2 => {
            let moved: Vec<&str> = lines.drain(at..until).collect();
            let to = dice.between(0, lines.len());

            lines.splice(to..to, moved);
        }

        3 => {
            let to = dice.below(lines.len());

            if at < lines.len() {
                lines.swap(at, to);
            }
        }

        4 => {
            let from = dice.below(others.len());
            let to = (from + dice.few(LINES_AT_MOST)).min(others.len());

            lines.splice(at..at, others[from..to].iter().copied());
        }

        _ => {
            let from = dice.below(others.len());

            lines.truncate(at);
            lines.extend(&others[from..]);
        }
    }

    lines.concat()
}

fn pieces_changed(
    text: &str,
    other: &str,
    words: &[String],
    dice: &mut Dice,
    most: usize,
) -> String {
    let mut pieces = pieces_of(text);

    let at = dice.below(pieces.len());

    let Some(here) = pieces.get(at).copied() else {
        return word_for("", words, dice);
    };

    let instead = match dice.below(12) {
        0 => String::new(),
        1 => format!("{here}{here}"),
        2 => dice.one_of(&pieces).copied().unwrap_or("").to_owned(),
        3 => dice
            .one_of(&pieces_of(other))
            .copied()
            .unwrap_or("")
            .to_owned(),
        4..=6 => word_for(here, words, dice),
        7 => nested(here, dice, most),
        8 => here.repeat(dice.few(REPEATED_AT_MOST).min(most / here.len() + 1)),
        9 => format!("{here}{}", ODDITIES[dice.below(ODDITIES.len())]),
        10 => format!("{}{here}", word_for(here, words, dice)),
        _ => cut_short(here, dice),
    };

    if dice.one_in(6) {
        let until = dice.between(at, pieces.len() - 1);

        pieces.drain(at + 1..=until.min(at + LINES_AT_MOST).max(at));
    }

    pieces[at] = &instead;
    pieces.concat()
}

fn word_for(here: &str, words: &[String], dice: &mut Dice) -> String {
    let a_number = here.starts_with(|first: char| first.is_ascii_digit());

    if a_number
        && dice.one_in(2)
        && let Ok(number) = here.parse::<f64>()
    {
        return (number * TIMES[dice.below(TIMES.len())]).to_string();
    }

    if words.is_empty() || (a_number && !dice.one_in(6)) || dice.one_in(6) {
        NUMBERS[dice.below(NUMBERS.len())].to_owned()
    } else {
        words[dice.below(words.len())].clone()
    }
}

fn nested(here: &str, dice: &mut Dice, most: usize) -> String {
    let (opened, closed) = AROUND[dice.below(AROUND.len())];

    let deep = dice
        .few(NESTED_AT_MOST)
        .min(most / (opened.len() + closed.len()));

    format!("{}{here}{}", opened.repeat(deep), closed.repeat(deep))
}

fn cut_short(here: &str, dice: &mut Dice) -> String {
    let at = here.floor_char_boundary(dice.below(here.len()));

    here[..at].to_owned()
}

fn pieces_of(text: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let mut rest = text;

    while let Some(first) = rest.chars().next() {
        let kind = kind_of(first);
        let length = if kind == Kind::Mark {
            first.len_utf8()
        } else {
            rest.find(|letter| kind_of(letter) != kind)
                .unwrap_or(rest.len())
        };
        let (piece, after) = rest.split_at(length);

        pieces.push(piece);
        rest = after;
    }

    pieces
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Word,
    Space,
    Mark,
}

fn kind_of(letter: char) -> Kind {
    if letter.is_alphanumeric() || matches!(letter, '_' | '.' | '-' | '+') {
        Kind::Word
    } else if letter.is_whitespace() {
        Kind::Space
    } else {
        Kind::Mark
    }
}

#[cfg(test)]
mod tests {
    use super::{broken, pieces_of};
    use crate::dice::Dice;

    const TEXT: &str = "[part]\nname = \"a\"\nsize = 1.5\nplaces = [1, 2]\n";

    #[test]
    fn a_text_is_the_sum_of_its_pieces() {
        assert_eq!(pieces_of(TEXT).concat(), TEXT);
        assert_eq!(pieces_of("a = -1.5"), ["a", " ", "=", " ", "-1.5"]);
    }

    #[test]
    fn whatever_is_broken_stays_within_the_most_and_is_seldom_left_whole() {
        let words = ["weight".to_owned()];
        let mut dice = Dice::new(5, "text");

        let left_whole = (0..5000)
            .map(|_| broken(TEXT, "other = 2\n", &words, &mut dice, 4000))
            .inspect(|text| assert!(text.len() <= 4000))
            .filter(|text| *text == TEXT)
            .count();

        assert!(left_whole < 500, "{left_whole}");
    }

    #[test]
    fn nothing_at_all_can_be_broken_too() {
        let mut dice = Dice::new(5, "nothing");

        for _ in 0..5000 {
            broken("", "", &[], &mut dice, 64);
            broken("é", "", &[], &mut dice, 64);
        }
    }

    #[test]
    fn text_is_nested_deep_and_made_huge_now_and_then() {
        let mut dice = Dice::new(5, "deep");

        let texts: Vec<String> = (0..5000)
            .map(|_| broken(TEXT, "", &[], &mut dice, 100_000))
            .collect();

        assert!(texts.iter().any(|text| text.contains(&"[".repeat(500))));
        assert!(texts.iter().any(|text| text.len() > 20_000));
    }
}
