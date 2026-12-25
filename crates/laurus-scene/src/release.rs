use std::{
    cmp::Ordering,
    fmt::{self, Display, Formatter},
};

const MOST_NUMBERS: usize = 6;

#[derive(Clone, Debug, Eq)]
pub struct Release(Vec<u32>);

impl Release {
    pub fn read(text: &str) -> Option<Self> {
        let is_a_number =
            |part: &str| !part.is_empty() && part.bytes().all(|letter| letter.is_ascii_digit());

        let numbers: Vec<u32> = text
            .split('.')
            .take(MOST_NUMBERS + 1)
            .map(|part| is_a_number(part).then(|| part.parse().ok()).flatten())
            .collect::<Option<_>>()?;

        (numbers.len() <= MOST_NUMBERS).then_some(Self(numbers))
    }

    fn told_apart_by(&self) -> &[u32] {
        let zeros = self
            .0
            .iter()
            .rev()
            .take_while(|number| **number == 0)
            .count();

        &self.0[..self.0.len() - zeros]
    }

    fn cut_as(&self, other: &Self) -> Self {
        Self(self.0.iter().copied().take(other.0.len()).collect())
    }

    pub fn lies_between(&self, lowest: Option<&Self>, highest: Option<&Self>) -> bool {
        lowest.is_none_or(|lowest| self >= lowest)
            && highest.is_none_or(|highest| self.cut_as(highest) <= *highest)
    }
}

impl PartialEq for Release {
    fn eq(&self, other: &Self) -> bool {
        self.told_apart_by() == other.told_apart_by()
    }
}

impl PartialOrd for Release {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Release {
    fn cmp(&self, other: &Self) -> Ordering {
        self.told_apart_by().cmp(other.told_apart_by())
    }
}

impl Display for Release {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let numbers: Vec<String> = self.0.iter().map(u32::to_string).collect();

        formatter.write_str(&numbers.join("."))
    }
}

#[cfg(test)]
mod tests {
    use super::Release;

    fn release(text: &str) -> Release {
        Release::read(text).expect("a release")
    }

    #[test]
    fn releases_stand_by_their_numbers_and_not_by_their_letters() {
        assert!(release("1.10") > release("1.9"));
        assert!(release("2") > release("1.99.99"));
        assert_eq!(release("1.0.0"), release("1"));
        assert_eq!(release("1.0.0").to_string(), "1.0.0");
    }

    #[test]
    fn a_highest_release_takes_in_every_smaller_step_of_it() {
        let (lowest, highest) = (release("1.2"), release("2.0"));

        let suits = |text: &str| release(text).lies_between(Some(&lowest), Some(&highest));

        for (text, is) in [
            ("1.1.9", false),
            ("1.2", true),
            ("1.10", true),
            ("2.0.7", true),
            ("2.1", false),
        ] {
            assert_eq!(suits(text), is, "{text}");
        }

        assert!(release("9").lies_between(None, None));
    }

    #[test]
    fn what_is_no_row_of_numbers_is_no_release() {
        for wrong in [
            "",
            "1.",
            ".1",
            "v1",
            "1.2-beta",
            "+1",
            "1.2.3.4.5.6.7",
            "99999999999",
        ] {
            assert_eq!(Release::read(wrong), None, "{wrong}");
        }
    }
}
