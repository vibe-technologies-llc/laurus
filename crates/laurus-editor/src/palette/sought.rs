const AT_THE_START: i32 = 24;
const AT_A_WORD: i32 = 12;
const AFTER_THE_LAST: i32 = 10;
const FOR_A_LETTER: i32 = 1;
const FOR_A_WORD_PASSED: i32 = 2;
const FOR_THE_WHOLE: i32 = 40;
const IN_WHAT_STANDS_ASIDE: i32 = -30;
const LETTERS_A_POINT: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Matched {
    pub score: i32,
    pub at: Vec<usize>,
}

struct Letters {
    said: Vec<(usize, char)>,
    sought: Vec<char>,
    leads_nowhere: Vec<bool>,
}

impl Letters {
    fn is(&self, at: usize, sought: usize) -> bool {
        self.said
            .get(at)
            .is_some_and(|(_, letter)| letter.to_lowercase().eq([self.sought[sought]]))
    }

    fn begins_a_word(&self, at: usize) -> bool {
        let Some(before) = at.checked_sub(1).map(|before| self.said[before].1) else {
            return true;
        };
        let letter = self.said[at].1;

        !before.is_alphanumeric()
            || before.is_lowercase() && letter.is_uppercase()
            || before.is_alphabetic() && letter.is_numeric()
    }

    fn run_from(&self, at: usize) -> Option<Vec<usize>> {
        (0..self.sought.len())
            .all(|sought| self.is(at + sought, sought))
            .then(|| (at..at + self.sought.len()).collect())
    }

    fn over_words(&mut self, from: usize, found: &mut Vec<usize>) -> bool {
        let sought = found.len();

        if sought == self.sought.len() {
            return true;
        }

        let known = from * self.sought.len() + sought;

        if from >= self.said.len() || self.leads_nowhere[known] {
            return false;
        }

        for at in from..self.said.len() {
            let goes_on = found.last().is_some_and(|last| last + 1 == at);

            if self.is(at, sought) && (goes_on || self.begins_a_word(at)) {
                found.push(at);

                if self.over_words(at + 1, found) {
                    return true;
                }

                found.pop();
            }
        }

        self.leads_nowhere[known] = true;

        false
    }

    fn scored(&self, found: &[usize]) -> Matched {
        let mut score = -((self.said.len() / LETTERS_A_POINT) as i32);

        for (order, at) in found.iter().enumerate() {
            score += FOR_A_LETTER;

            if *at == 0 {
                score += AT_THE_START;
            } else if self.begins_a_word(*at) {
                score += AT_A_WORD;
            }

            let Some(last) = order.checked_sub(1).map(|before| found[before]) else {
                continue;
            };

            if last + 1 == *at {
                score += AFTER_THE_LAST;
            } else {
                let passed = (last + 1..*at).filter(|at| self.begins_a_word(*at));

                score -= FOR_A_WORD_PASSED * passed.count() as i32;
            }
        }

        if found.len() == self.said.len() {
            score += FOR_THE_WHOLE;
        }

        Matched {
            score,
            at: found.iter().map(|at| self.said[*at].0).collect(),
        }
    }
}

fn best_in(said: &str, sought: &str) -> Option<Matched> {
    let mut letters = Letters {
        said: said.char_indices().collect(),
        sought: sought.chars().filter(|letter| *letter != ' ').collect(),
        leads_nowhere: Vec::new(),
    };

    if letters.sought.is_empty() || letters.sought.len() > letters.said.len() {
        return None;
    }

    let run = (0..letters.said.len())
        .filter_map(|at| letters.run_from(at))
        .map(|found| letters.scored(&found))
        .max_by_key(|matched| matched.score);

    if run.is_some() {
        return run;
    }

    let mut found = Vec::new();

    letters
        .leads_nowhere
        .resize(letters.said.len() * letters.sought.len(), false);

    letters
        .over_words(0, &mut found)
        .then(|| letters.scored(&found))
}

pub fn matched(said: &str, aside: &str, sought: &str) -> Option<Matched> {
    if sought.is_empty() {
        return Some(Matched::default());
    }

    best_in(said, sought).or_else(|| {
        aside.to_lowercase().contains(sought).then_some(Matched {
            score: IN_WHAT_STANDS_ASIDE,
            at: Vec::new(),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::matched;

    fn best<'a>(sought: &str, among: &[&'a str]) -> Option<&'a str> {
        among
            .iter()
            .filter_map(|said| Some((matched(said, "", sought)?.score, *said)))
            .max_by_key(|(score, _)| *score)
            .map(|(_, said)| said)
    }

    #[test]
    fn what_is_sought_is_found_by_the_first_letters_of_its_words_and_by_runs_of_letters() {
        let among = ["Project settings…", "Paste", "Play or stop", "Duplicate"];

        assert_eq!(best("ps", &among), Some("Project settings…"));
        assert_eq!(best("pla", &among), Some("Play or stop"));
        assert_eq!(best("dup", &among), Some("Duplicate"));
        assert_eq!(best("paste", &among), Some("Paste"));
        assert_eq!(best("zzz", &among), None);
    }

    #[test]
    fn letters_scattered_inside_words_are_no_match() {
        assert_eq!(best("gate", &["ceiling_plaster_01.png"]), None);
        assert_eq!(best("ponza", &["NewSponza"]), Some("NewSponza"));
        assert_eq!(best("ns", &["NewSponza"]), Some("NewSponza"));
        assert_eq!(best("abab", &["abz zab", "a-b-a-b"]), Some("a-b-a-b"));
        assert!(matched("a a a a a a a a a a a a a a a a", "", "aaaaaaaaaaaaaaab").is_none());
    }

    #[test]
    fn the_letters_found_are_told_and_what_stands_aside_counts_least() {
        let by_name = matched("Set as start scene", "", "sss").expect("a match");
        let aside = matched("cart.rhai", "scripts/walk", "walk").expect("a match");

        assert_eq!(by_name.at, [0, 7, 13]);
        assert!(aside.at.is_empty() && aside.score < by_name.score);
        assert_eq!(matched("anything", "", ""), Some(super::Matched::default()));
        assert!(matched("Ünder", "", "ü").is_some());
    }
}
