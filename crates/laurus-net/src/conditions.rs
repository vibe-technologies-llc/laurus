use std::{fmt, time::Duration};

const WHOLE: u16 = 1000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Share {
    in_a_thousand: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Conditions {
    pub delay: Duration,
    pub jitter: Duration,
    pub lost: Share,
    pub twice: Share,
}

impl Share {
    pub const NONE: Self = Self { in_a_thousand: 0 };
    pub const ALL: Self = Self {
        in_a_thousand: WHOLE,
    };

    pub const fn in_a_thousand(count: u16) -> Self {
        Self {
            in_a_thousand: if count < WHOLE { count } else { WHOLE },
        }
    }

    pub fn takes(self, one_of_all: u64) -> bool {
        one_of_all % u64::from(WHOLE) < u64::from(self.in_a_thousand)
    }
}

impl fmt::Display for Share {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}%", f32::from(self.in_a_thousand) / 10.0)
    }
}

impl Conditions {
    pub const NONE: Self = Self {
        delay: Duration::ZERO,
        jitter: Duration::ZERO,
        lost: Share::NONE,
        twice: Share::NONE,
    };
    pub const GOOD: Self = Self {
        delay: Duration::from_millis(20),
        jitter: Duration::from_millis(3),
        lost: Share::in_a_thousand(1),
        twice: Share::NONE,
    };
    pub const POOR: Self = Self {
        delay: Duration::from_millis(60),
        jitter: Duration::from_millis(25),
        lost: Share::in_a_thousand(30),
        twice: Share::in_a_thousand(5),
    };
    pub const FAR: Self = Self {
        delay: Duration::from_millis(150),
        jitter: Duration::from_millis(20),
        lost: Share::in_a_thousand(50),
        twice: Share::in_a_thousand(10),
    };
    pub const KINDS: [(&'static str, Self); 4] = [
        ("none", Self::NONE),
        ("good", Self::GOOD),
        ("poor", Self::POOR),
        ("far", Self::FAR),
    ];
    pub const LONGEST_DELAY: Duration = Duration::from_secs(2);

    pub fn named(word: &str) -> Option<Self> {
        Self::KINDS
            .into_iter()
            .find(|(name, _)| *name == word)
            .map(|(_, conditions)| conditions)
    }
}

impl fmt::Display for Conditions {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} ms each way, {} ms more or less, {} lost, {} twice",
            self.delay.as_millis(),
            self.jitter.as_millis(),
            self.lost,
            self.twice
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Conditions, Share};

    #[test]
    fn a_kind_is_found_by_its_name_and_says_what_it_does() {
        assert_eq!(Conditions::named("poor"), Some(Conditions::POOR));
        assert_eq!(Conditions::named("none"), Some(Conditions::default()));
        assert_eq!(Conditions::named("splendid"), None);
        assert_eq!(
            Conditions::POOR.to_string(),
            "60 ms each way, 25 ms more or less, 3% lost, 0.5% twice"
        );
    }

    #[test]
    fn a_kind_never_has_a_datagram_come_before_it_was_sent() {
        for (name, conditions) in Conditions::KINDS {
            assert!(conditions.jitter <= conditions.delay, "{name}");
            assert!(conditions.delay <= Conditions::LONGEST_DELAY, "{name}");
        }
    }

    #[test]
    fn no_share_is_more_than_all() {
        assert_eq!(Share::in_a_thousand(4000), Share::ALL);
        assert!((0..5000).all(|one| Share::ALL.takes(one) && !Share::NONE.takes(one)));
    }
}
