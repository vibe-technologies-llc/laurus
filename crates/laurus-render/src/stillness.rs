#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stillness {
    Moves,
    Still,
}

impl Stillness {
    pub const ALL: [Self; 2] = [Self::Moves, Self::Still];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Moves => "moves",
            Self::Still => "still",
        }
    }

    pub const fn mask(self) -> u32 {
        match self {
            Self::Moves => 0x01,
            Self::Still => 0x02,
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

        assert_eq!(masks[0] & masks[1], 0);
        assert!(
            masks
                .iter()
                .all(|mask| *mask != 0 && mask & SEEN_BY_EVERY_TRACE == *mask)
        );
        assert_ne!(Stillness::Moves.name(), Stillness::Still.name());
    }
}
