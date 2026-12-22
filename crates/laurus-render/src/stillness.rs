#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stillness {
    Moves,
    Stands,
    Still,
}

impl Stillness {
    pub const ALL: [Self; 3] = [Self::Moves, Self::Stands, Self::Still];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Moves => "moves",
            Self::Stands => "stands",
            Self::Still => "still",
        }
    }

    pub const fn mask(self) -> u32 {
        match self {
            Self::Moves => 0x01,
            Self::Still => 0x02,
            Self::Stands => 0x04,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Stillness;

    const SEEN_BY_EVERY_TRACE: u32 = 0xff;

    #[test]
    fn what_moves_and_what_stands_still_are_told_apart_by_every_trace_and_seen_by_each() {
        let masks = Stillness::ALL.map(Stillness::mask);
        let mut names = Stillness::ALL.map(Stillness::name).to_vec();
        let together = masks.iter().fold(0, |all, mask| all | mask);

        names.dedup();

        assert_eq!(together.count_ones() as usize, Stillness::ALL.len());
        assert_eq!(names.len(), Stillness::ALL.len());
        assert!(
            masks
                .iter()
                .all(|mask| mask.is_power_of_two() && mask & SEEN_BY_EVERY_TRACE == *mask)
        );
    }
}
