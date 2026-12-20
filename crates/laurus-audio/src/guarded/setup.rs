const STARTS_A_CODEBOOK: u32 = 0x56_43_42;
const LATTICE: u32 = 1;
const TESSELLATION: u32 = 2;
const OF_COEFFICIENTS: u32 = 0;
const OF_POINTS: u32 = 1;
const WHERE_THE_FIRST_POINT_LIES: u32 = 0;
const MOST_BOOKS_OF_A_FLOOR_OF_COEFFICIENTS: u32 = 15;

struct Bits<'a> {
    bytes: &'a [u8],
    at: u64,
}

impl Bits<'_> {
    fn next(&mut self, count: u32) -> Option<u32> {
        let mut value = 0;

        for bit in 0..count {
            let byte = self.bytes.get(usize::try_from(self.at / 8).ok()?)?;

            value |= u32::from(byte >> (self.at % 8) & 1) << bit;
            self.at += 1;
        }

        Some(value)
    }

    fn skip(&mut self, count: u64) -> Option<()> {
        self.at = self.at.checked_add(count)?;
        (self.at <= self.bytes.len() as u64 * 8).then_some(())
    }
}

pub fn is_sound(setup: &[u8]) -> bool {
    let mut bits = Bits {
        bytes: setup,
        at: 0,
    };

    are_all_sound(&mut bits, 8, is_sound_codebook)
        && are_all_sound(&mut bits, 6, is_sound_transform)
        && are_all_sound(&mut bits, 6, is_sound_floor)
}

fn are_all_sound(
    bits: &mut Bits<'_>,
    counted_in: u32,
    is_sound: fn(&mut Bits<'_>) -> Option<bool>,
) -> bool {
    bits.next(counted_in)
        .is_some_and(|last| (0..=last).all(|_| is_sound(bits) == Some(true)))
}

fn is_sound_transform(bits: &mut Bits<'_>) -> Option<bool> {
    Some(bits.next(16)? == 0)
}

fn is_sound_floor(bits: &mut Bits<'_>) -> Option<bool> {
    match bits.next(16)? {
        OF_COEFFICIENTS => {
            bits.skip(8 + 16 + 16 + 6 + 8)?;

            let books = bits.next(4)? + 1;

            bits.skip(u64::from(books) * 8)?;
            Some(books <= MOST_BOOKS_OF_A_FLOOR_OF_COEFFICIENTS)
        }

        OF_POINTS => is_sound_floor_of_points(bits),
        _ => Some(false),
    }
}

fn is_sound_floor_of_points(bits: &mut Bits<'_>) -> Option<bool> {
    let partitions = bits.next(5)?;
    let classes = (0..partitions)
        .map(|_| bits.next(4))
        .collect::<Option<Vec<u32>>>()?;
    let mut points_of = Vec::new();

    for _ in 0..classes.iter().max().map_or(0, |last| last + 1) {
        points_of.push(bits.next(3)? + 1);

        let halvings = bits.next(2)?;

        if halvings > 0 {
            bits.skip(8)?;
        }

        bits.skip(8 << halvings)?;
    }

    bits.skip(2)?;

    let width = bits.next(4)?;

    for class in classes {
        for _ in 0..points_of[class as usize] {
            if bits.next(width)? == WHERE_THE_FIRST_POINT_LIES {
                return Some(false);
            }
        }
    }

    Some(true)
}

fn is_sound_codebook(bits: &mut Bits<'_>) -> Option<bool> {
    if bits.next(24)? != STARTS_A_CODEBOOK {
        return Some(false);
    }

    let dimensions = bits.next(16)?;
    let entries = bits.next(24)?;
    let is_ordered = bits.next(1)? == 1;
    let mut words = entries;

    if is_ordered {
        bits.next(5)?;

        let mut entry = 0;

        while entry < entries {
            entry += bits.next(u32::BITS - (entries - entry).leading_zeros())?;
        }

        if entry > entries {
            return Some(false);
        }
    } else if bits.next(1)? == 1 {
        for _ in 0..entries {
            if bits.next(1)? == 1 {
                bits.skip(5)?;
            } else {
                words -= 1;
            }
        }
    } else {
        bits.skip(u64::from(entries) * 5)?;
    }

    if words == 0 {
        return Some(false);
    }

    let values = match bits.next(4)? {
        0 => return Some(true),
        LATTICE => across_a_lattice(entries, dimensions),
        TESSELLATION => Some(u64::from(entries) * u64::from(dimensions)),
        _ => None,
    };
    let Some(values) = values else {
        return Some(false);
    };

    bits.skip(32 + 32)?;

    let of_a_value = u64::from(bits.next(4)? + 1);

    bits.skip(1 + values * of_a_value)?;
    Some(true)
}

fn across_a_lattice(entries: u32, dimensions: u32) -> Option<u64> {
    let across = (entries as f32).powf(1.0 / dimensions as f32).floor() as u32;

    let fits = across.checked_pow(dimensions)? <= entries;
    let is_the_most = across
        .checked_add(1)?
        .checked_pow(dimensions)
        .is_some_and(|more| more > entries);

    (dimensions > 0 && fits && is_the_most).then_some(across.into())
}
