use std::{fmt, time::Duration};

const WHOLE: u16 = 1000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Share {
    in_a_thousand: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outages {
    pub each_lasts: Duration,
    pub every: Duration,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Conditions {
    pub delay: Duration,
    pub jitter: Duration,
    pub lost: Share,
    pub twice: Share,
    pub outages: Outages,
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

impl Outages {
    pub const NONE: Self = Self {
        each_lasts: Duration::ZERO,
        every: Duration::ZERO,
    };
    pub const LONGEST: Duration = Duration::from_secs(60);
    pub const FARTHEST_APART: Duration = Duration::from_secs(3600);

    pub fn are_possible(self) -> bool {
        self == Self::NONE
            || !self.each_lasts.is_zero()
                && self.each_lasts < self.every
                && self.each_lasts <= Self::LONGEST
                && self.every <= Self::FARTHEST_APART
    }

    pub const fn take_all(self, since_it_began: Duration) -> bool {
        let every = self.every.as_micros();

        every > 0
            && since_it_began.as_micros() >= every
            && since_it_began.as_micros() % every < self.each_lasts.as_micros()
    }
}

impl Conditions {
    pub const NONE: Self = Self {
        delay: Duration::ZERO,
        jitter: Duration::ZERO,
        lost: Share::NONE,
        twice: Share::NONE,
        outages: Outages::NONE,
    };
    pub const GOOD: Self = Self {
        delay: Duration::from_millis(20),
        jitter: Duration::from_millis(3),
        lost: Share::in_a_thousand(1),
        twice: Share::NONE,
        outages: Outages::NONE,
    };
    pub const POOR: Self = Self {
        delay: Duration::from_millis(60),
        jitter: Duration::from_millis(25),
        lost: Share::in_a_thousand(30),
        twice: Share::in_a_thousand(5),
        outages: Outages::NONE,
    };
    pub const FAR: Self = Self {
        delay: Duration::from_millis(150),
        jitter: Duration::from_millis(20),
        lost: Share::in_a_thousand(50),
        twice: Share::in_a_thousand(10),
        outages: Outages::NONE,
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
        )?;

        if self.outages != Outages::NONE {
            write!(
                formatter,
                ", nothing for {} ms every {} ms",
                self.outages.each_lasts.as_millis(),
                self.outages.every.as_millis()
            )?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Conditions, Outages, Share};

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
    fn an_outage_takes_all_for_as_long_as_it_says_each_time_it_comes_round_and_not_at_first() {
        let outages = Outages {
            each_lasts: Duration::from_millis(150),
            every: Duration::from_secs(4),
        };
        let is_out = |milliseconds| outages.take_all(Duration::from_millis(milliseconds));
        let foul = Conditions {
            outages,
            ..Conditions::POOR
        };

        assert!([4000, 4149, 8000, 12_149].into_iter().all(is_out));
        assert!(![0, 149, 3999, 4150, 7999, 8150].into_iter().any(is_out));
        assert!((0..10_000).all(|now| !Outages::NONE.take_all(Duration::from_millis(now))));
        assert_eq!(
            foul.to_string(),
            "60 ms each way, 25 ms more or less, 3% lost, 0.5% twice, nothing for 150 ms every 4000 ms"
        );
    }

    #[test]
    fn outages_that_never_end_or_never_come_are_not_possible() {
        let are_possible = |each_lasts, every| {
            Outages {
                each_lasts: Duration::from_millis(each_lasts),
                every: Duration::from_millis(every),
            }
            .are_possible()
        };

        assert!(Outages::NONE.are_possible());
        assert!(are_possible(150, 4000) && are_possible(60_000, 3_600_000));
        assert!(!are_possible(150, 0) && !are_possible(0, 4000));
        assert!(!are_possible(4000, 4000) && !are_possible(61_000, 90_000));
        assert!(!are_possible(150, 3_600_001));
    }

    #[test]
    fn no_share_is_more_than_all() {
        assert_eq!(Share::in_a_thousand(4000), Share::ALL);
        assert!((0..5000).all(|one| Share::ALL.takes(one) && !Share::NONE.takes(one)));
    }
}
