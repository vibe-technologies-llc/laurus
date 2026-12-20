use std::{
    env,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub const BUDGET: &str = "LAURUS_FUZZ";
pub const SEED: &str = "LAURUS_FUZZ_SEED";

const OF_THE_GATE: Budget = Budget {
    inputs: 1000,
    time: Duration::from_millis(1000),
};
const SEED_OF_THE_GATE: u64 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    pub inputs: u64,
    pub time: Duration,
}

impl Budget {
    pub fn asked() -> Self {
        env::var(BUDGET).map_or(OF_THE_GATE, |word| {
            Self::read(&word).unwrap_or_else(|| {
                panic!("{BUDGET} is a number of inputs or a time as 30s, 10m or 1h, not `{word}`")
            })
        })
    }

    fn read(word: &str) -> Option<Self> {
        let digits = word.trim_end_matches(|letter: char| letter.is_ascii_alphabetic());
        let count: u64 = digits.parse().ok()?;

        let seconds = match &word[digits.len()..] {
            "" => {
                return Some(Self {
                    inputs: count,
                    time: Duration::MAX,
                });
            }

            "s" => 1,
            "m" => 60,
            "h" => 60 * 60,
            _ => return None,
        };

        Some(Self {
            inputs: u64::MAX,
            time: Duration::from_secs(count.checked_mul(seconds)?),
        })
    }

    pub fn is_spent(self, inputs: u64, time: Duration) -> bool {
        inputs >= self.inputs || time >= self.time
    }
}

pub fn seed_asked() -> u64 {
    match env::var(SEED) {
        Ok(word) => word
            .parse()
            .unwrap_or_else(|_| panic!("{SEED} is a whole number, not `{word}`")),
        Err(_) if env::var_os(BUDGET).is_some() => one_of_now(),
        Err(_) => SEED_OF_THE_GATE,
    }
}

fn one_of_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(SEED_OF_THE_GATE, |since| since.as_secs())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::Budget;

    #[test]
    fn a_budget_is_a_number_of_inputs_or_a_time() {
        let counted = Budget::read("5000").expect("a number");
        let timed = Budget::read("10m").expect("a time");

        assert!(!counted.is_spent(4999, Duration::from_secs(1 << 20)));
        assert!(counted.is_spent(5000, Duration::ZERO));
        assert!(!timed.is_spent(1 << 40, Duration::from_secs(599)));
        assert!(timed.is_spent(0, Duration::from_secs(600)));
    }

    #[test]
    fn a_word_that_is_no_budget_is_refused() {
        for word in [
            "",
            "s",
            "ten",
            "10d",
            "-1",
            "1.5s",
            "99999999999999999999",
            "9999999999999999999h",
        ] {
            assert_eq!(Budget::read(word), None, "{word}");
        }
    }
}
