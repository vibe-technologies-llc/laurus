use std::ops::Range;

use laurus_script::is_a_letter_of_a_name;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words {
    pub sought: String,
    pub matches_case: bool,
    pub whole_word: bool,
}

struct Folded {
    text: String,
    back: Option<Vec<Option<usize>>>,
}

impl Folded {
    fn as_it_is(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            back: None,
        }
    }

    fn lowered(text: &str) -> Self {
        let mut lowered = String::with_capacity(text.len());
        let is_as_long = text.chars().all(|letter| {
            letter.to_lowercase().map(char::len_utf8).sum::<usize>() == letter.len_utf8()
        });

        if is_as_long {
            lowered.extend(text.chars().flat_map(char::to_lowercase));

            return Self {
                text: lowered,
                back: None,
            };
        }

        let mut back = Vec::with_capacity(text.len() + 1);

        for (at, letter) in text.char_indices() {
            back.resize(lowered.len(), None);
            back.push(Some(at));
            lowered.extend(letter.to_lowercase());
        }

        back.resize(lowered.len(), None);
        back.push(Some(text.len()));

        Self {
            text: lowered,
            back: Some(back),
        }
    }

    fn back_to(&self, at: usize) -> Option<usize> {
        match &self.back {
            Some(back) => back.get(at).copied().flatten(),
            None => Some(at),
        }
    }
}

fn is_a_word_of_its_own(text: &str, span: &Range<usize>) -> bool {
    let joins = |one: Option<char>, other: Option<char>| {
        one.is_some_and(is_a_letter_of_a_name) && other.is_some_and(is_a_letter_of_a_name)
    };
    let within = &text[span.clone()];

    !joins(
        text[..span.start].chars().next_back(),
        within.chars().next(),
    ) && !joins(within.chars().next_back(), text[span.end..].chars().next())
}

impl Words {
    fn folds(&self, text: &str) -> Folded {
        if self.matches_case {
            Folded::as_it_is(text)
        } else {
            Folded::lowered(text)
        }
    }

    pub fn found_in(&self, text: &str, most: usize) -> Vec<Range<usize>> {
        let mut found = Vec::new();

        if self.sought.is_empty() {
            return found;
        }

        let within = self.folds(text);
        let sought = self.folds(&self.sought).text;
        let mut from = 0;

        while found.len() < most
            && let Some(at) = within.text[from..].find(&sought)
        {
            let start = from + at;
            let span = within
                .back_to(start)
                .zip(within.back_to(start + sought.len()))
                .map(|(start, end)| start..end)
                .filter(|span| !self.whole_word || is_a_word_of_its_own(text, span));

            match span {
                Some(span) => {
                    found.push(span);
                    from = start + sought.len();
                }

                None => {
                    from = start
                        + within.text[start..]
                            .chars()
                            .next()
                            .map_or(1, char::len_utf8)
                }
            }
        }

        found
    }

    pub fn replaced_in(&self, text: &str, with: &str) -> Option<(String, usize)> {
        let found = self.found_in(text, usize::MAX);

        if found.is_empty() {
            return None;
        }

        let mut replaced = String::with_capacity(text.len());
        let mut left = 0;

        for span in &found {
            replaced.push_str(&text[left..span.start]);
            replaced.push_str(with);
            left = span.end;
        }

        replaced.push_str(&text[left..]);

        Some((replaced, found.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::Words;

    fn words(sought: &str) -> Words {
        Words {
            sought: sought.to_owned(),
            ..Words::default()
        }
    }

    fn found<'a>(words: &Words, text: &'a str) -> Vec<&'a str> {
        words
            .found_in(text, usize::MAX)
            .into_iter()
            .map(|span| &text[span])
            .collect()
    }

    #[test]
    fn a_plain_search_takes_no_notice_of_case_until_it_is_asked_to() {
        let plain = words("lamp");
        let cased = Words {
            matches_case: true,
            ..words("lamp")
        };

        assert_eq!(found(&plain, "Lamp lamp LAMP"), ["Lamp", "lamp", "LAMP"]);
        assert_eq!(found(&cased, "Lamp lamp LAMP"), ["lamp"]);
        assert!(found(&words(""), "lamp").is_empty());
    }

    #[test]
    fn letters_of_several_bytes_are_found_where_they_stand() {
        assert_eq!(found(&words("żó"), "ŻÓŁW żółw za żo"), ["ŻÓ", "żó"]);
        assert_eq!(words("b").found_in("İİb", usize::MAX), vec![4..5]);
        assert_eq!(found(&words("i̇"), "aİa"), ["İ"]);
        assert!(found(&words("i"), "İ").is_empty());
    }

    #[test]
    fn matches_side_by_side_are_each_found_and_none_over_another() {
        assert_eq!(words("aa").found_in("aaaaa", usize::MAX), [0..2, 2..4]);
        assert_eq!(words("a").found_in("aaaa", 2), [0..1, 1..2]);
    }

    #[test]
    fn a_whole_word_has_no_letter_digit_or_underscore_beside_it() {
        let whole = Words {
            whole_word: true,
            ..words("at")
        };

        assert_eq!(
            whole.found_in("at at_ _at cat at2 (at) żat at", usize::MAX),
            [0..2, 20..22, 29..31]
        );

        let dotted = Words {
            whole_word: true,
            ..words(".at")
        };
        let spaced = Words {
            whole_word: true,
            ..words("a a")
        };

        assert_eq!(found(&dotted, "me.at me.atlas"), [".at"]);
        assert_eq!(spaced.found_in("xa a a", usize::MAX), vec![3..6]);
    }

    #[test]
    fn what_replaces_may_hold_what_is_sought() {
        assert_eq!(
            words("a").replaced_in("banana", "aa"),
            Some(("baanaanaa".to_owned(), 3))
        );
        assert_eq!(words("z").replaced_in("banana", "aa"), None);
        assert_eq!(
            words("na").replaced_in("banana", ""),
            Some(("ba".to_owned(), 2))
        );
    }
}
