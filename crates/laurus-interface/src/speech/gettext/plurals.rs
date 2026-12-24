use crate::speech::language::forms_in;

const ALWAYS_THE_SAME: &str = "0";

const BY_LANGUAGE: [(&[&str], &str); 11] = [
    (
        &["en", "de", "nl", "sv", "da", "nb", "fi", "hu", "el", "tr"],
        "(n != 1)",
    ),
    (&["fa", "hi", "vi"], "(n > 1)"),
    (&["th", "id", "ja", "ko", "zh"], ALWAYS_THE_SAME),
    (
        &["fr", "pt"],
        "(n == 0 || n == 1 ? 0 : n % 1000000 == 0 ? 1 : 2)",
    ),
    (
        &["es", "it"],
        "(n == 1 ? 0 : n != 0 && n % 1000000 == 0 ? 1 : 2)",
    ),
    (&["he"], "(n == 1 ? 0 : n == 2 ? 1 : 2)"),
    (&["cs"], "(n == 1 ? 0 : n >= 2 && n <= 4 ? 1 : 3)"),
    (
        &["ro"],
        "(n == 1 ? 0 : n == 0 || (n % 100 >= 1 && n % 100 <= 19) ? 1 : 2)",
    ),
    (
        &["pl"],
        "(n == 1 ? 0 : n % 10 >= 2 && n % 10 <= 4 && (n % 100 < 12 || n % 100 > 14) ? 1 : 2)",
    ),
    (
        &["ru", "uk"],
        "(n % 10 == 1 && n % 100 != 11 ? 0 : n % 10 >= 2 && n % 10 <= 4 && (n % 100 < 12 || n % 100 > 14) ? 1 : 2)",
    ),
    (
        &["ar"],
        "(n == 0 ? 0 : n == 1 ? 1 : n == 2 ? 2 : n % 100 >= 3 && n % 100 <= 10 ? 3 : n % 100 >= 11 ? 4 : 5)",
    ),
];

fn rule_of(language: &str) -> Option<&'static str> {
    BY_LANGUAGE
        .iter()
        .find(|(languages, _)| languages.contains(&language))
        .map(|(_, rule)| *rule)
}

pub fn told_to_tools(language: &str) -> String {
    format!(
        "nplurals={}; plural={};",
        forms_in(language).len(),
        rule_of(language).unwrap_or(ALWAYS_THE_SAME)
    )
}

pub fn has_a_rule(language: &str) -> bool {
    rule_of(language).is_some()
}

#[cfg(test)]
mod tests {
    use std::{iter::Peekable, str::Chars};

    use super::{BY_LANGUAGE, told_to_tools};
    use crate::speech::language::{Number, form_of, forms_in};

    const JOINS: [&[&str]; 5] = [
        &["||"],
        &["&&"],
        &["==", "!="],
        &["<=", ">=", "<", ">"],
        &["%"],
    ];

    struct Reckons<'a> {
        left: Peekable<Chars<'a>>,
        n: u64,
    }

    impl Reckons<'_> {
        fn takes(&mut self, sign: &str) -> bool {
            while self.left.peek() == Some(&' ') {
                self.left.next();
            }

            let ahead: String = self.left.clone().take(sign.len()).collect();

            if ahead != sign {
                return false;
            }

            self.left.nth(sign.len() - 1);

            true
        }

        fn whole(&mut self) -> u64 {
            let asked = self.joined(0);

            if !self.takes("?") {
                return asked;
            }

            let then = self.whole();

            assert!(self.takes(":"));

            let or_else = self.whole();

            if asked != 0 { then } else { or_else }
        }

        fn joined(&mut self, deep: usize) -> u64 {
            let Some(signs) = JOINS.get(deep) else {
                return self.one();
            };

            let mut reckoned = self.joined(deep + 1);

            while let Some(sign) = signs.iter().find(|sign| self.takes(sign)) {
                let other = self.joined(deep + 1);

                reckoned = match *sign {
                    "||" => u64::from(reckoned != 0 || other != 0),
                    "&&" => u64::from(reckoned != 0 && other != 0),
                    "==" => u64::from(reckoned == other),
                    "!=" => u64::from(reckoned != other),
                    "<=" => u64::from(reckoned <= other),
                    ">=" => u64::from(reckoned >= other),
                    "<" => u64::from(reckoned < other),
                    ">" => u64::from(reckoned > other),
                    _ => reckoned % other,
                };
            }

            reckoned
        }

        fn one(&mut self) -> u64 {
            if self.takes("(") {
                let within = self.whole();

                assert!(self.takes(")"));

                return within;
            }

            if self.takes("n") {
                return self.n;
            }

            self.takes(" ");

            let mut number = 0;

            while let Some(digit) = self.left.peek().and_then(|letter| letter.to_digit(10)) {
                number = number * 10 + u64::from(digit);
                self.left.next();
            }

            number
        }
    }

    #[test]
    fn a_tool_is_told_to_count_as_the_language_does_in_every_language_there_is() {
        let counts = (0..1200).chain([10_000, 1_000_000, 1_000_001, 3_000_000, 1_000_000_000]);

        for language in BY_LANGUAGE.iter().flat_map(|(languages, _)| *languages) {
            let forms = forms_in(language);
            let told = told_to_tools(language);
            let rule = told.split_once("plural=(").map(|(_, rule)| rule);

            for n in counts.clone() {
                let at = rule.map_or(0, |rule| {
                    Reckons {
                        left: rule.trim_end_matches([';', ')']).chars().peekable(),
                        n,
                    }
                    .whole()
                });
                let number = Number {
                    is: n as f64,
                    decimals: None,
                };

                assert_eq!(
                    forms.get(at as usize),
                    Some(&form_of(language, &number)),
                    "{language} {n}"
                );
            }
        }

        assert_eq!(told_to_tools("en"), "nplurals=2; plural=(n != 1);");
        assert_eq!(told_to_tools("ja"), "nplurals=1; plural=0;");
    }
}
