use std::ops::Range;

pub const MOST_SETS_BESIDE: u8 = 5;
pub const BYTES_OF_A_TINT: usize = 8;
pub const BYTES_OF_A_SPOT: usize = 8;

const WHOLE: f32 = u16::MAX as f32;
const BITS_OF_A_SET: u32 = 3;
const IS_TINTED: u32 = 1;

pub const WHITE: [f32; 4] = [1.0; 4];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Beside {
    pub is_tinted: bool,
    pub sets: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Besides<B> {
    pub what: Beside,
    pub bytes: B,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sets {
    pub surface: u8,
    pub glow: u8,
    pub relief: u8,
    pub strength: u8,
    pub reflected: u8,
}

pub fn packed_tint(tint: [f32; 4]) -> [u8; BYTES_OF_A_TINT] {
    let mut bytes = [0; BYTES_OF_A_TINT];

    for (into, part) in bytes.as_chunks_mut::<2>().0.iter_mut().zip(tint) {
        *into = ((part.clamp(0.0, 1.0) * WHOLE).round() as u16).to_le_bytes();
    }

    bytes
}

pub fn unpacked_tint(bytes: &[u8; BYTES_OF_A_TINT]) -> [f32; 4] {
    [0, 2, 4, 6].map(|at| f32::from(u16::from_le_bytes([bytes[at], bytes[at + 1]])) / WHOLE)
}

pub fn packed_spot([right, down]: [f32; 2]) -> [u8; BYTES_OF_A_SPOT] {
    let mut bytes = [0; BYTES_OF_A_SPOT];

    bytes[..4].copy_from_slice(&right.to_le_bytes());
    bytes[4..].copy_from_slice(&down.to_le_bytes());

    bytes
}

pub fn unpacked_spot(bytes: &[u8; BYTES_OF_A_SPOT]) -> [f32; 2] {
    [0, 4].map(|at| f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]))
}

impl Beside {
    pub const NOTHING: Self = Self {
        is_tinted: false,
        sets: 0,
    };

    pub const fn is_anything(self) -> bool {
        self.is_tinted || self.sets > 0
    }

    const fn bytes_of_the_tint(self) -> usize {
        if self.is_tinted { BYTES_OF_A_TINT } else { 0 }
    }

    pub const fn bytes_a_corner(self) -> usize {
        self.bytes_of_the_tint() + self.sets as usize * BYTES_OF_A_SPOT
    }

    pub const fn in_a_word(self) -> u32 {
        (self.is_tinted as u32 * IS_TINTED) | ((self.sets as u32) << 1)
    }

    pub fn from_a_word(word: u32) -> Option<Self> {
        let sets = u8::try_from(word >> 1).ok()?;

        (sets <= MOST_SETS_BESIDE).then_some(Self {
            is_tinted: word & IS_TINTED != 0,
            sets,
        })
    }

    pub const fn tint_within(self) -> Option<Range<usize>> {
        if self.is_tinted {
            Some(0..BYTES_OF_A_TINT)
        } else {
            None
        }
    }

    pub const fn spot_within(self, set: u8) -> Option<Range<usize>> {
        if set == 0 || set > self.sets {
            return None;
        }

        let from = self.bytes_of_the_tint() + (set as usize - 1) * BYTES_OF_A_SPOT;

        Some(from..from + BYTES_OF_A_SPOT)
    }
}

impl Besides<&[u8]> {
    pub const NOTHING: Self = Self {
        what: Beside::NOTHING,
        bytes: &[],
    };
}

impl<B: AsRef<[u8]>> Besides<B> {
    pub fn as_slice(&self) -> Besides<&[u8]> {
        Besides {
            what: self.what,
            bytes: self.bytes.as_ref(),
        }
    }

    pub fn of_corners(&self, corners: Range<usize>) -> Besides<&[u8]> {
        let each = self.what.bytes_a_corner();

        Besides {
            what: self.what,
            bytes: self
                .bytes
                .as_ref()
                .get(corners.start * each..corners.end * each)
                .unwrap_or_default(),
        }
    }

    pub fn of_corner(&self, corner: usize) -> &[u8] {
        self.of_corners(corner..corner + 1).bytes
    }

    pub fn is_for(&self, corners: usize) -> bool {
        corners.checked_mul(self.what.bytes_a_corner()) == Some(self.bytes.as_ref().len())
    }

    pub fn is_finite(&self) -> bool {
        let each = self.what.bytes_a_corner().max(1);

        self.bytes
            .as_ref()
            .chunks_exact(each)
            .flat_map(|corner| {
                corner[self.what.bytes_of_the_tint()..]
                    .as_chunks::<BYTES_OF_A_SPOT>()
                    .0
            })
            .flat_map(unpacked_spot)
            .all(f32::is_finite)
    }

    pub fn tint(&self, corner: usize) -> [f32; 4] {
        self.what
            .tint_within()
            .and_then(|within| self.of_corner(corner).get(within)?.first_chunk())
            .map_or(WHITE, unpacked_tint)
    }

    pub fn spot(&self, corner: usize, set: u8) -> Option<[f32; 2]> {
        self.of_corner(corner)
            .get(self.what.spot_within(set)?)?
            .first_chunk()
            .map(unpacked_spot)
    }
}

impl Sets {
    pub const THE_CORNERS_OWN: Self = Self {
        surface: 0,
        glow: 0,
        relief: 0,
        strength: 0,
        reflected: 0,
    };

    pub const fn each(&self) -> [u8; 5] {
        [
            self.surface,
            self.glow,
            self.relief,
            self.strength,
            self.reflected,
        ]
    }

    pub const fn of_each([surface, glow, relief, strength, reflected]: [u8; 5]) -> Self {
        Self {
            surface,
            glow,
            relief,
            strength,
            reflected,
        }
    }

    pub fn in_bits(&self) -> u32 {
        self.each()
            .into_iter()
            .rev()
            .fold(0, |bits, set| (bits << BITS_OF_A_SET) | u32::from(set))
    }

    pub fn most(&self) -> u8 {
        self.each().into_iter().fold(0, u8::max)
    }
}

#[cfg(test)]
mod tests {
    use super::{Beside, Besides, MOST_SETS_BESIDE, Sets, packed_spot, packed_tint, unpacked_tint};

    #[test]
    fn what_stands_beside_a_corner_is_found_where_it_was_put() {
        let tints = [[0.0, 0.25, 0.5, 1.0], [1.0, 0.75, 0.5, 0.0]];
        let spots = [[[1.5, -2.0], [3.0, 4.0]], [[0.1, 0.2], [0.3, 0.4]]];

        for is_tinted in [false, true] {
            let mut bytes = Vec::new();

            for (tint, spots) in tints.iter().zip(&spots) {
                if is_tinted {
                    bytes.extend(packed_tint(*tint));
                }

                bytes.extend(spots.iter().flat_map(|spot| packed_spot(*spot)));
            }

            let besides = Besides {
                what: Beside { is_tinted, sets: 2 },
                bytes,
            };

            assert!(besides.is_for(2) && !besides.is_for(3));

            for corner in 0..2 {
                let tint = if is_tinted { tints[corner] } else { [1.0; 4] };

                assert!(
                    besides
                        .tint(corner)
                        .iter()
                        .zip(tint)
                        .all(|(found, wanted)| (found - wanted).abs() < 1e-5)
                );
                assert_eq!(besides.spot(corner, 0), None);
                assert_eq!(besides.spot(corner, 1), Some(spots[corner][0]));
                assert_eq!(besides.spot(corner, 2), Some(spots[corner][1]));
                assert_eq!(besides.spot(corner, 3), None);
            }
        }
    }

    #[test]
    fn a_tint_of_eight_or_sixteen_bits_comes_back_to_the_last_of_them() {
        for step in 0..=u16::MAX {
            let share = f32::from(step) / f32::from(u16::MAX);

            assert_eq!(packed_tint([share; 4])[..2], step.to_le_bytes());
            assert_eq!(unpacked_tint(&packed_tint([share; 4])), [share; 4]);
        }

        for step in 0..=u8::MAX {
            let share = f32::from(step) / f32::from(u8::MAX);

            assert_eq!(packed_tint([share; 4]), [step; 8]);
        }
    }

    #[test]
    fn what_stands_beside_is_said_in_a_word_and_no_more_sets_than_there_may_be() {
        for sets in 0..=MOST_SETS_BESIDE {
            for is_tinted in [false, true] {
                let beside = Beside { is_tinted, sets };

                assert_eq!(Beside::from_a_word(beside.in_a_word()), Some(beside));
            }
        }

        assert_eq!(Beside::NOTHING.in_a_word(), 0);
        assert_eq!(
            Beside::from_a_word(u32::from(MOST_SETS_BESIDE + 1) << 1),
            None
        );
        assert_eq!(Beside::from_a_word(u32::MAX), None);
    }

    #[test]
    fn every_use_of_a_texture_has_bits_of_its_own_for_its_set() {
        assert_eq!(Sets::THE_CORNERS_OWN.in_bits(), 0);
        assert_eq!(Sets::of_each([1, 2, 3, 4, 5]).in_bits(), 0o54321);
        assert_eq!(Sets::of_each([1, 2, 3, 4, 5]).most(), 5);
    }
}
