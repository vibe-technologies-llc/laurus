pub const MOST_TIMES_A_PIECE_BREAKS: u32 = 2;
pub const FEWEST_PIECES_OF_A_PIECE: u32 = 2;
pub const MOST_PIECES_OF_A_PIECE: u32 = 8;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Further {
    times: u32,
    pieces: u32,
}

impl Further {
    pub fn of(times: u32, pieces: u32) -> Option<Self> {
        (times > 0).then(|| Self {
            times: times.min(MOST_TIMES_A_PIECE_BREAKS),
            pieces: pieces.clamp(FEWEST_PIECES_OF_A_PIECE, MOST_PIECES_OF_A_PIECE),
        })
    }

    pub const fn times(self) -> u32 {
        self.times
    }

    pub const fn pieces(self) -> u32 {
        self.pieces
    }

    pub fn bytes(self) -> [u8; 8] {
        (u64::from(self.times) << 32 | u64::from(self.pieces)).to_le_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::{Further, MOST_PIECES_OF_A_PIECE, MOST_TIMES_A_PIECE_BREAKS};

    #[test]
    fn what_never_breaks_further_is_one_however_many_pieces_are_said() {
        assert_eq!(Further::of(0, 4), None);
        assert_eq!(Further::of(0, 4), Further::of(0, 7));
        assert_ne!(Further::of(1, 4), Further::of(1, 7));
    }

    #[test]
    fn more_than_there_may_be_is_as_much_as_there_may() {
        let most = Further::of(u32::MAX, u32::MAX).expect("it breaks further");

        assert_eq!(most.times(), MOST_TIMES_A_PIECE_BREAKS);
        assert_eq!(most.pieces(), MOST_PIECES_OF_A_PIECE);
        assert_eq!(Further::of(1, 0).map(Further::pieces), Some(2));
    }
}
