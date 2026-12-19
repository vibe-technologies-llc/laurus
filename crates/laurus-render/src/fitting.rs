use laurus_core::Coding;
use laurus_platform::Size;

const A_LEVEL_LESS: u64 = 4;
const KEPT_FOR_PICTURES: u64 = 5;
const AS_GOOD_AS_WITHIN: u64 = 8;
const LEAST_OF_A_TEXTURE: u64 = 1 << 12;
pub const WHOLE: u64 = u64::MAX;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fitting {
    most: u64,
    beside: u64,
    held: Vec<u64>,
}

pub const fn levels_shed(bytes: u64, finest: u64, levels: u32) -> u32 {
    let within = finest.saturating_add(finest / AS_GOOD_AS_WITHIN);
    let mut left = bytes;
    let mut shed = 0;

    while left > within && shed + 1 < levels {
        left /= A_LEVEL_LESS;
        shed += 1;
    }

    shed
}

const fn after_shedding(bytes: u64, finest: u64) -> u64 {
    bytes / A_LEVEL_LESS.pow(levels_shed(bytes, finest, u32::BITS / 2))
}

pub const fn size_after(size: Size, shed: u32) -> Size {
    let (width, height) = Coding::level_of(size.width, size.height, shed);

    Size { width, height }
}

impl Fitting {
    pub fn within(most: u64, used: u64, held: Vec<u64>) -> Self {
        Self {
            most: most - most / KEPT_FOR_PICTURES,
            beside: used.saturating_sub(held.iter().sum()),
            held,
        }
    }

    pub fn finest(&self, coming: &[u64], beside_them: u64) -> u64 {
        let room = self
            .most
            .saturating_sub(self.beside)
            .saturating_sub(beside_them);
        let taken_at = |finest: u64| -> u64 {
            self.held
                .iter()
                .chain(coming)
                .map(|bytes| after_shedding(*bytes, finest))
                .sum()
        };

        if taken_at(WHOLE) <= room {
            return WHOLE;
        }

        let largest = self.held.iter().chain(coming).copied().max().unwrap_or(0);
        let mut finest = largest;

        while finest > LEAST_OF_A_TEXTURE && taken_at(finest) > room {
            finest /= 2;
        }

        finest
    }
}

#[cfg(test)]
mod tests {
    use super::{Fitting, LEAST_OF_A_TEXTURE, WHOLE, levels_shed};

    const MEGABYTE: u64 = 1 << 20;

    #[test]
    fn what_fits_is_left_whole() {
        let fitting = Fitting::within(1000 * MEGABYTE, 300 * MEGABYTE, vec![100 * MEGABYTE; 2]);

        assert_eq!(fitting.finest(&[100 * MEGABYTE; 4], 100 * MEGABYTE), WHOLE);
        assert!(fitting.finest(&[100 * MEGABYTE; 5], 100 * MEGABYTE) < WHOLE);
    }

    #[test]
    fn the_largest_are_made_coarser_first_and_all_alike() {
        let fitting = Fitting::within(1000 * MEGABYTE, 0, Vec::new());
        let coming = [[16 * MEGABYTE; 60].as_slice(), &[MEGABYTE; 100]].concat();

        let finest = fitting.finest(&coming, 0);

        assert_eq!(levels_shed(16 * MEGABYTE, finest, 12), 1);
        assert_eq!(levels_shed(MEGABYTE, finest, 12), 0);
    }

    #[test]
    fn a_device_that_is_full_is_given_next_to_nothing_and_a_texture_keeps_a_level() {
        let fitting = Fitting::within(100 * MEGABYTE, 400 * MEGABYTE, Vec::new());
        let finest = fitting.finest(&[64 * MEGABYTE], 0);

        assert!(finest <= LEAST_OF_A_TEXTURE);
        assert_eq!(levels_shed(64 * MEGABYTE, finest, 3), 2);
        assert_eq!(levels_shed(64 * MEGABYTE, finest, 1), 0);
    }

    #[test]
    fn what_is_held_already_sheds_with_what_comes() {
        let held = vec![64 * MEGABYTE; 8];
        let fitting = Fitting::within(800 * MEGABYTE, 600 * MEGABYTE, held);
        let finest = fitting.finest(&[64 * MEGABYTE; 8], 0);

        assert_eq!(levels_shed(64 * MEGABYTE, finest, 12), 1);
    }
}
