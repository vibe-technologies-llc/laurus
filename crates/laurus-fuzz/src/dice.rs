const STEP: u64 = 0x9E37_79B9_7F4A_7C15;
const PRIME_OF_FNV: u64 = 0x0100_0000_01B3;
const START_OF_FNV: u64 = 0xCBF2_9CE4_8422_2325;

#[derive(Clone, Debug)]
pub struct Dice {
    state: u64,
}

impl Dice {
    pub fn new(seed: u64, target: &str) -> Self {
        Self {
            state: seed ^ told_apart(target.as_bytes()),
        }
    }

    pub fn roll(&mut self) -> u64 {
        self.state = self.state.wrapping_add(STEP);

        let mixed = (self.state ^ (self.state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);

        mixed ^ (mixed >> 31)
    }

    pub fn below(&mut self, count: usize) -> usize {
        usize::try_from(self.roll() % count.max(1) as u64).unwrap_or(0)
    }

    pub fn between(&mut self, least: usize, most: usize) -> usize {
        least + self.below(most.saturating_sub(least) + 1)
    }

    pub fn one_in(&mut self, count: usize) -> bool {
        self.below(count) == 0
    }

    pub fn one_of<'a, T>(&mut self, all: &'a [T]) -> Option<&'a T> {
        all.get(self.below(all.len()))
    }

    pub fn few(&mut self, most: usize) -> usize {
        let halvings = self.below(most.max(1).ilog2() as usize + 1);

        self.between(1, (most >> halvings).max(1))
    }
}

pub fn told_apart(bytes: &[u8]) -> u64 {
    bytes.iter().fold(START_OF_FNV, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(PRIME_OF_FNV)
    })
}

#[cfg(test)]
mod tests {
    use super::Dice;

    #[test]
    fn one_seed_rolls_the_same_for_a_target_and_otherwise_for_another() {
        let rolled = |target: &str| {
            let mut dice = Dice::new(7, target);

            [dice.roll(), dice.roll(), dice.roll()]
        };

        assert_eq!(rolled("packs"), rolled("packs"));
        assert_ne!(rolled("packs"), rolled("models"));
    }

    #[test]
    fn a_roll_stays_within_what_was_asked() {
        let mut dice = Dice::new(1, "bounds");

        for _ in 0..1000 {
            assert!(dice.below(3) < 3);
            assert!((4..=6).contains(&dice.between(4, 6)));
            assert!((1..=64).contains(&dice.few(64)));
        }

        assert_eq!(dice.below(0), 0);
        assert_eq!(dice.few(0), 1);
        assert_eq!(dice.one_of::<u8>(&[]), None);
    }
}
