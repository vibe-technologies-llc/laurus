use std::ops::Range;

use super::{Chip, MOST_CHIPS, MOST_CHIPS_IN_ALL};
use crate::{
    error::Result,
    packed::{Reader, Writer},
};

pub trait BreaksInto {
    fn breaks_into(&self) -> u32;
}

pub trait InLevels {
    type One;

    fn of_the_whole(&self) -> &[Self::One];
    fn pieces_of(&self, number: usize) -> Range<usize>;
}

impl BreaksInto for Chip {
    fn breaks_into(&self) -> u32 {
        self.breaks_into
    }
}

fn pieces_in<T: BreaksInto>(of: &[T]) -> usize {
    of.iter()
        .map(|one| one.breaks_into() as usize)
        .fold(0, usize::saturating_add)
}

impl<T: BreaksInto> InLevels for [T] {
    type One = T;

    fn of_the_whole(&self) -> &[T] {
        &self[..self.len().saturating_sub(pieces_in(self))]
    }

    fn pieces_of(&self, number: usize) -> Range<usize> {
        let Some(one) = self.get(number) else {
            return 0..0;
        };
        let first = self.of_the_whole().len() + pieces_in(&self[..number]);

        first..first + one.breaks_into() as usize
    }
}

pub fn levels_are_sound(chips: &[Chip]) -> bool {
    let first = chips.of_the_whole().len();
    let mut next = first;

    let come_after_what_they_are_of = chips.iter().enumerate().all(|(number, chip)| {
        let pieces = next..next.saturating_add(chip.breaks_into as usize);

        next = pieces.end;

        pieces.is_empty() || pieces.start > number && pieces.end <= chips.len()
    });

    chips.is_empty()
        || first > 0
            && first <= MOST_CHIPS
            && chips.len() <= MOST_CHIPS_IN_ALL
            && come_after_what_they_are_of
}

pub fn write_levels(writer: &mut Writer, chips: &[Chip]) {
    super::write_each_or_none(
        writer,
        chips,
        |chip| chip.breaks_into > 0,
        |writer, chip| writer.number(chip.breaks_into),
    );
}

pub fn read_levels(reader: &mut Reader<'_>, chips: &mut [Chip]) -> Result<()> {
    super::read_each_or_none(
        reader,
        chips,
        |reader| reader.number(),
        |chip, pieces| chip.breaks_into = pieces,
    )
}

#[cfg(test)]
mod tests {
    use super::{InLevels as _, levels_are_sound};
    use crate::model::Chip;

    fn breaking_into(pieces: &[u32]) -> Vec<Chip> {
        pieces
            .iter()
            .map(|pieces| Chip {
                breaks_into: *pieces,
                ..Chip::default()
            })
            .collect()
    }

    #[test]
    fn the_pieces_of_each_piece_lie_after_all_of_the_level_it_is_of() {
        let chips = breaking_into(&[2, 0, 3, 0, 2, 0, 0, 0, 0, 0]);

        assert!(levels_are_sound(&chips));
        assert_eq!(chips.of_the_whole().len(), 3);
        assert_eq!(chips.pieces_of(0), 3..5);
        assert!(chips.pieces_of(1).is_empty());
        assert_eq!(chips.pieces_of(2), 5..8);
        assert_eq!(chips.pieces_of(4), 8..10);
        assert!(chips.pieces_of(99).is_empty());
    }

    #[test]
    fn levels_that_lead_back_or_nowhere_are_not_sound() {
        for broken in [
            &[1_u32][..],
            &[0, 1],
            &[0, 0, 0, 2, 0],
            &[u32::MAX, u32::MAX],
        ] {
            let chips = breaking_into(broken);

            assert!(!levels_are_sound(&chips), "{broken:?}");

            for number in 0..chips.len() {
                chips.pieces_of(number);
            }
        }

        assert!(levels_are_sound(&[]));
    }
}
