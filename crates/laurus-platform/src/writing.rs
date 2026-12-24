use crate::geometry::Position;

pub const MOST_BYTES_AROUND_A_CARET: usize = 4000;

#[derive(Clone, Debug, PartialEq)]
pub struct Writing {
    pub caret: Position,
    pub high: f64,
    pub is_of_lines: bool,
    pub is_secret: bool,
    pub around: Option<Surrounding>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Surrounding {
    says: String,
    caret: usize,
    chosen_from: usize,
}

impl Surrounding {
    pub fn of(text: &str, caret: usize, chosen_from: usize) -> Self {
        let caret = text.floor_char_boundary(caret);
        let from = text.floor_char_boundary(chosen_from);

        let (mut begins, mut ends) = (caret.min(from), caret.max(from));

        if ends - begins > MOST_BYTES_AROUND_A_CARET {
            if caret == begins {
                ends = text.floor_char_boundary(begins + MOST_BYTES_AROUND_A_CARET);
            } else {
                begins = text.ceil_char_boundary(ends - MOST_BYTES_AROUND_A_CARET);
            }
        }

        let room = MOST_BYTES_AROUND_A_CARET - (ends - begins);
        let after = (text.len() - ends).min(room - begins.min(room / 2));

        let before = begins.min(room - after);

        let first = text.ceil_char_boundary(begins - before);
        let last = text.floor_char_boundary(ends + after);

        Self {
            says: text[first..last].to_owned(),
            caret: caret - first,
            chosen_from: from.clamp(begins, ends) - first,
        }
    }

    pub fn says(&self) -> &str {
        &self.says
    }

    pub const fn caret(&self) -> usize {
        self.caret
    }

    pub const fn chosen_from(&self) -> usize {
        self.chosen_from
    }

    pub fn whole_letters_within(&self, bytes_before: usize, bytes_after: usize) -> [usize; 2] {
        let begins = self.caret.min(self.chosen_from);
        let ends = self.caret.max(self.chosen_from);

        let first = self
            .says
            .ceil_char_boundary(begins.saturating_sub(bytes_before));
        let last = self
            .says
            .floor_char_boundary(ends.saturating_add(bytes_after));

        [&self.says[first..begins], &self.says[ends..last]].map(|part| part.chars().count())
    }
}

#[cfg(test)]
mod tests {
    use super::{MOST_BYTES_AROUND_A_CARET, Surrounding};

    #[test]
    fn a_short_text_is_told_whole_with_its_caret_and_what_is_chosen() {
        let around = Surrounding::of("日本語", 6, 3);

        assert_eq!(around.says(), "日本語");
        assert_eq!([around.caret(), around.chosen_from()], [6, 3]);
    }

    #[test]
    fn a_long_text_is_cut_around_the_caret_between_letters_and_never_longer_than_can_be_told() {
        let text = "あ".repeat(5000);

        for (caret, from) in [
            (0, 0),
            (3, 0),
            (7500, 7500),
            (7500, 7503),
            (15_000, 15_000),
            (15_000, 0),
            (0, 15_000),
            (7501, 7502),
            (usize::MAX, 0),
        ] {
            let around = Surrounding::of(&text, caret, from);
            let long = around.says().len();
            let [at, chosen] = [around.caret(), around.chosen_from()];

            assert!(long <= MOST_BYTES_AROUND_A_CARET);
            assert!(long > MOST_BYTES_AROUND_A_CARET - 6, "{caret} of {long}");
            assert!(around.says().is_char_boundary(at) && at <= long);
            assert!(around.says().is_char_boundary(chosen) && chosen <= long);
            assert_eq!(at < chosen, caret < from && caret / 3 != from / 3);
        }
    }

    #[test]
    fn any_number_of_bytes_is_so_many_whole_letters_beside_what_is_chosen_and_no_more() {
        let around = Surrounding::of("aéb日c", 4, 3);

        assert_eq!(around.whole_letters_within(0, 0), [0, 0]);
        assert_eq!(around.whole_letters_within(1, 2), [0, 0]);
        assert_eq!(around.whole_letters_within(2, 3), [1, 1]);
        assert_eq!(around.whole_letters_within(3, 4), [2, 2]);
        assert_eq!(around.whole_letters_within(usize::MAX, usize::MAX), [2, 2]);
    }
}
