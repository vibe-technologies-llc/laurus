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

const TENTHS_IN_ALL: f64 = 1000.0;

fn whole_milliseconds(word: &str) -> Option<Duration> {
    word.parse().ok().map(Duration::from_millis)
}

fn milliseconds_of_an_outage(word: &str) -> Result<Duration, Unsaid> {
    whole_milliseconds(word).ok_or_else(|| Unsaid::NotMilliseconds {
        word: word.to_owned(),
    })
}

fn milliseconds(word: &str) -> Result<Duration, Unsaid> {
    whole_milliseconds(word)
        .filter(|delay| *delay <= Conditions::LONGEST_DELAY)
        .ok_or_else(|| Unsaid::NotADelay {
            word: word.to_owned(),
        })
}

fn share(word: &str) -> Result<Share, Unsaid> {
    word.parse::<f64>()
        .ok()
        .map(|percent| percent * 10.0)
        .filter(|tenths| (0.0..=TENTHS_IN_ALL).contains(tenths))
        .filter(|tenths| (tenths - tenths.round()).abs() < 1e-6)
        .map(|tenths| Share::in_a_thousand(tenths.round() as u16))
        .ok_or_else(|| Unsaid::NotAShareOfANetwork {
            word: word.to_owned(),
        })
}

impl Conditions {
    pub fn said(word: &str) -> Result<Self, Unsaid> {
        let mut network = Self::NONE;

        for (index, part) in word.split(',').enumerate() {
            match part.split_once('=') {
                Some(("delay", said)) => network.delay = milliseconds(said)?,
                Some(("jitter", said)) => network.jitter = milliseconds(said)?,
                Some(("lost", said)) => network.lost = share(said)?,
                Some(("twice", said)) => network.twice = share(said)?,

                Some(("outage", said)) => {
                    network.outages.each_lasts = milliseconds_of_an_outage(said)?;
                }

                Some(("every", said)) => network.outages.every = milliseconds_of_an_outage(said)?,

                None if index == 0
                    && let Some(kind) = Self::named(part) =>
                {
                    network = kind;
                }

                _ => {
                    return Err(Unsaid::NoSuchNetwork {
                        word: part.to_owned(),
                    });
                }
            }
        }

        if network.jitter > network.delay {
            return Err(Unsaid::JitterPastItsDelay {
                jitter: network.jitter,
                delay: network.delay,
            });
        }

        if !network.outages.are_possible() {
            let Outages { each_lasts, every } = network.outages;

            return Err(Unsaid::NoSuchOutages { each_lasts, every });
        }

        Ok(network)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Unsaid {
    #[error(
        "{word} is no network; there are none, good, poor and far, and numbers as delay=80,jitter=15,lost=2.5,twice=1,outage=150,every=4000"
    )]
    NoSuchNetwork { word: String },
    #[error("{word} is not a delay in whole milliseconds, from 0 to 2000")]
    NotADelay { word: String },
    #[error("{word} is not a share in percent from 0 to 100, to a tenth at the finest")]
    NotAShareOfANetwork { word: String },
    #[error(
        "a jitter of {} ms about a delay of {} ms would have some come before they were sent", jitter.as_millis(), delay.as_millis()
    )]
    JitterPastItsDelay { jitter: Duration, delay: Duration },
    #[error("{word} is not a whole number of milliseconds")]
    NotMilliseconds { word: String },
    #[error(
        "an outage of {} ms every {} ms is none there can be: say both, as outage=150,every=4000, the outage the shorter and no longer than a minute, and no more than an hour apart", each_lasts.as_millis(), every.as_millis()
    )]
    NoSuchOutages {
        each_lasts: Duration,
        every: Duration,
    },
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Conditions, Outages, Share, Unsaid};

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

    #[test]
    fn a_network_is_said_by_its_kind_by_its_numbers_or_by_a_kind_with_a_number_of_its_own() {
        let numbers = Conditions {
            delay: Duration::from_millis(80),
            jitter: Duration::from_millis(15),
            lost: Share::in_a_thousand(25),
            twice: Share::in_a_thousand(10),
            ..Conditions::NONE
        };

        for (name, conditions) in Conditions::KINDS {
            assert_eq!(Conditions::said(name).expect("a kind"), conditions);
        }

        assert_eq!(
            Conditions::said("delay=80,jitter=15,lost=2.5,twice=1").expect("numbers"),
            numbers
        );
        assert_eq!(
            Conditions::said("far,lost=0").expect("a kind with a number"),
            Conditions {
                lost: Share::NONE,
                ..Conditions::FAR
            }
        );
        assert_eq!(
            Conditions::said("poor,outage=150,every=4000").expect("a kind with outages"),
            Conditions {
                outages: Outages {
                    each_lasts: Duration::from_millis(150),
                    every: Duration::from_secs(4),
                },
                ..Conditions::POOR
            }
        );
    }

    #[test]
    fn a_network_that_makes_no_sense_is_refused_by_what_is_wrong_with_it() {
        for wrong in ["", "splendid", "lost=1,far", "far,,", "speed=3", "delay"] {
            assert!(
                matches!(Conditions::said(wrong), Err(Unsaid::NoSuchNetwork { .. })),
                "{wrong}"
            );
        }

        for wrong in ["2001", "-1", "soon", "1.5", ""] {
            assert!(matches!(
                Conditions::said(&format!("delay={wrong}")),
                Err(Unsaid::NotADelay { word }) if word == wrong
            ));
        }

        for wrong in ["101", "-1", "0.05", "NaN", "inf", "some"] {
            assert!(matches!(
                Conditions::said(&format!("lost={wrong}")),
                Err(Unsaid::NotAShareOfANetwork { word }) if word == wrong
            ));
        }

        for wrong in ["outage=150", "every=4000", "outage=9,every=9"] {
            assert!(matches!(
                Conditions::said(wrong),
                Err(Unsaid::NoSuchOutages { .. })
            ));
        }

        assert!(matches!(
            Conditions::said("outage=soon,every=9"),
            Err(Unsaid::NotMilliseconds { word }) if word == "soon"
        ));
        assert!(matches!(
            Conditions::said("delay=20,jitter=30"),
            Err(Unsaid::JitterPastItsDelay { .. })
        ));
        assert!(matches!(
            Conditions::said("jitter=5"),
            Err(Unsaid::JitterPastItsDelay { .. })
        ));
    }
}
