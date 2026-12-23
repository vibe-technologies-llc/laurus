use std::time::Duration;

use laurus_runtime::{NetworkConditions, ShareOfTheNetwork};

use crate::error::{Error, Result};

const TENTHS_IN_ALL: f64 = 1000.0;

fn milliseconds(word: &str) -> Result<Duration> {
    word.parse()
        .ok()
        .map(Duration::from_millis)
        .filter(|delay| *delay <= NetworkConditions::LONGEST_DELAY)
        .ok_or_else(|| Error::NotADelay {
            word: word.to_owned(),
        })
}

fn share(word: &str) -> Result<ShareOfTheNetwork> {
    word.parse::<f64>()
        .ok()
        .map(|percent| percent * 10.0)
        .filter(|tenths| (0.0..=TENTHS_IN_ALL).contains(tenths))
        .filter(|tenths| (tenths - tenths.round()).abs() < 1e-6)
        .map(|tenths| ShareOfTheNetwork::in_a_thousand(tenths.round() as u16))
        .ok_or_else(|| Error::NotAShareOfANetwork {
            word: word.to_owned(),
        })
}

pub fn network(word: &str) -> Result<NetworkConditions> {
    let mut network = NetworkConditions::NONE;

    for (index, part) in word.split(',').enumerate() {
        match part.split_once('=') {
            Some(("delay", said)) => network.delay = milliseconds(said)?,
            Some(("jitter", said)) => network.jitter = milliseconds(said)?,
            Some(("lost", said)) => network.lost = share(said)?,
            Some(("twice", said)) => network.twice = share(said)?,

            None if index == 0
                && let Some(kind) = NetworkConditions::named(part) =>
            {
                network = kind;
            }

            _ => {
                return Err(Error::NoSuchNetwork {
                    word: part.to_owned(),
                });
            }
        }
    }

    if network.jitter > network.delay {
        return Err(Error::JitterPastItsDelay {
            jitter: network.jitter,
            delay: network.delay,
        });
    }

    Ok(network)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use laurus_runtime::{NetworkConditions, ShareOfTheNetwork};

    use super::network;
    use crate::error::Error;

    #[test]
    fn a_network_is_said_by_its_kind_by_its_numbers_or_by_a_kind_with_a_number_of_its_own() {
        let numbers = NetworkConditions {
            delay: Duration::from_millis(80),
            jitter: Duration::from_millis(15),
            lost: ShareOfTheNetwork::in_a_thousand(25),
            twice: ShareOfTheNetwork::in_a_thousand(10),
        };

        for (name, conditions) in NetworkConditions::KINDS {
            assert_eq!(network(name).expect("a kind"), conditions);
        }

        assert_eq!(
            network("delay=80,jitter=15,lost=2.5,twice=1").expect("numbers"),
            numbers
        );
        assert_eq!(
            network("far,lost=0").expect("a kind with a number"),
            NetworkConditions {
                lost: ShareOfTheNetwork::NONE,
                ..NetworkConditions::FAR
            }
        );
    }

    #[test]
    fn a_network_that_makes_no_sense_is_refused_by_what_is_wrong_with_it() {
        for wrong in ["", "splendid", "lost=1,far", "far,,", "speed=3", "delay"] {
            assert!(
                matches!(network(wrong), Err(Error::NoSuchNetwork { .. })),
                "{wrong}"
            );
        }

        for wrong in ["2001", "-1", "soon", "1.5", ""] {
            assert!(matches!(
                network(&format!("delay={wrong}")),
                Err(Error::NotADelay { word }) if word == wrong
            ));
        }

        for wrong in ["101", "-1", "0.05", "NaN", "inf", "some"] {
            assert!(matches!(
                network(&format!("lost={wrong}")),
                Err(Error::NotAShareOfANetwork { word }) if word == wrong
            ));
        }

        assert!(matches!(
            network("delay=20,jitter=30"),
            Err(Error::JitterPastItsDelay { .. })
        ));
        assert!(matches!(
            network("jitter=5"),
            Err(Error::JitterPastItsDelay { .. })
        ));
    }
}
