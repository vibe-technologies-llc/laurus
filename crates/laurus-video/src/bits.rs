use crate::error::Error;

const MOST_BYTES_OF_A_LENGTH: usize = 8;
const MOST_LEADING_ZEROS: u32 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndsEarly;

type Read<T> = std::result::Result<T, EndsEarly>;

impl From<EndsEarly> for Error {
    fn from(_: EndsEarly) -> Self {
        Self::SequenceEndsEarly
    }
}

#[derive(Clone)]
pub struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Bits<'a> {
    pub const fn of(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn bit(&mut self) -> Read<u32> {
        let byte = self.bytes.get(self.at / 8).ok_or(EndsEarly)?;
        let bit = (byte >> (7 - self.at % 8)) & 1;

        self.at += 1;

        Ok(u32::from(bit))
    }

    pub fn read(&mut self, count: u32) -> Read<u32> {
        let mut value = 0;

        for _ in 0..count {
            value = (value << 1) | self.bit()?;
        }

        Ok(value)
    }

    pub fn small(&mut self, count: u32) -> Read<u8> {
        Ok(self.read(count.min(u8::BITS))? as u8)
    }

    pub fn flag(&mut self) -> Read<bool> {
        Ok(self.bit()? == 1)
    }

    pub fn signed(&mut self, count: u32) -> Read<i32> {
        let value = self.read(count)?.cast_signed();
        let sign = 1 << (count - 1);

        Ok(if value & sign == 0 {
            value
        } else {
            value - 2 * sign
        })
    }

    pub fn below(&mut self, most: u32) -> Read<u32> {
        let bits = most.max(1).ilog2() + 1;
        let short = (1 << bits) - most.max(1);
        let value = self.read(bits - 1)?;

        if value < short {
            return Ok(value);
        }

        Ok((value << 1) - short + self.read(1)?)
    }

    pub fn uvlc(&mut self) -> Read<u32> {
        let mut leading = 0;

        while !self.flag()? {
            leading += 1;

            if leading >= MOST_LEADING_ZEROS {
                return Err(EndsEarly);
            }
        }

        Ok(self.read(leading)?.saturating_add((1 << leading) - 1))
    }

    pub const fn bytes_read(&self) -> usize {
        self.at.div_ceil(8)
    }
}

fn leb128(bytes: &[u8]) -> Option<(u64, usize)> {
    let mut value = 0u64;

    for (index, byte) in bytes.iter().take(MOST_BYTES_OF_A_LENGTH).enumerate() {
        value |= u64::from(byte & 0x7f) << (7 * index);

        if byte & 0x80 == 0 {
            return Some((value, index + 1));
        }
    }

    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Sequence,
    Delimiter,
    Header,
    Tiles,
    Whole,
    HeaderAgain,
    ListOfTiles,
    Other,
}

impl Unit {
    const fn of(header: u8) -> Self {
        match (header >> 3) & 0x0f {
            1 => Self::Sequence,
            2 => Self::Delimiter,
            3 => Self::Header,
            4 => Self::Tiles,
            6 => Self::Whole,
            7 => Self::HeaderAgain,
            8 => Self::ListOfTiles,
            _ => Self::Other,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Obu<'a> {
    pub unit: Unit,
    pub layer: Option<Layer>,
    pub at: usize,
    pub payload_at: usize,
    pub payload: &'a [u8],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layer {
    pub temporal: u32,
    pub spatial: u32,
}

fn obu_at(bytes: &[u8], at: usize) -> Option<Obu<'_>> {
    let header = *bytes.get(at)?;
    let has_layer = header & 0x04 != 0;
    let has_size = header & 0x02 != 0;

    let layer = if has_layer {
        let said = u32::from(*bytes.get(at + 1)?);

        Some(Layer {
            temporal: said >> 5,
            spatial: (said >> 3) & 3,
        })
    } else {
        None
    };
    let after = at + 1 + usize::from(has_layer);
    let rest = bytes.get(after..)?;

    let (payload_at, payload) = if has_size {
        let (size, read) = leb128(rest)?;
        let size = usize::try_from(size).ok()?;

        (after + read, rest[read..].get(..size)?)
    } else {
        (after, rest)
    };

    Some(Obu {
        unit: Unit::of(header),
        layer,
        at,
        payload_at,
        payload,
    })
}

pub fn obus(bytes: &[u8]) -> impl Iterator<Item = Obu<'_>> {
    let mut at = 0;

    std::iter::from_fn(move || {
        let obu = obu_at(bytes, at)?;

        at = obu.payload_at + obu.payload.len();

        Some(obu)
    })
}

pub fn are_whole(bytes: &[u8]) -> bool {
    obus(bytes)
        .last()
        .map_or(0, |last| last.payload_at + last.payload.len())
        == bytes.len()
}

#[cfg(test)]
mod tests {
    use super::{Bits, EndsEarly, Unit, are_whole, leb128, obus};

    #[test]
    fn a_length_is_read_seven_bits_at_a_time_and_never_past_eight_bytes() {
        assert_eq!(leb128(&[0x05]), Some((5, 1)));
        assert_eq!(leb128(&[0x80, 0x01]), Some((128, 2)));
        assert_eq!(leb128(&[0xff; 9]), None);
    }

    #[test]
    fn a_number_of_leading_zeros_is_capped() {
        let zeros = [0u8; 8];

        assert_eq!(Bits::of(&zeros).uvlc(), Err(EndsEarly));
        assert_eq!(Bits::of(&[0b0101_0000]).uvlc(), Ok(1));
    }

    #[test]
    fn a_number_below_another_takes_a_bit_less_where_it_can() {
        let read = |bits: u8| {
            let mut read = Bits::of(std::slice::from_ref(&bits)).clone();

            (read.below(5), read.at)
        };

        assert_eq!(read(0b0000_0000), (Ok(0), 2));
        assert_eq!(read(0b1000_0000), (Ok(2), 2));
        assert_eq!(read(0b1100_0000), (Ok(3), 3));
        assert_eq!(read(0b1110_0000), (Ok(4), 3));
        assert_eq!(Bits::of(&[0]).below(1), Ok(0));
        assert_eq!(Bits::of(&[0b1000_0000]).signed(7), Ok(-64));
        assert_eq!(Bits::of(&[0b0111_1110]).signed(7), Ok(63));
    }

    #[test]
    fn units_lie_one_after_another_and_one_cut_short_is_told() {
        let two = [0x12, 0x00, 0x1a, 0x02, 0xaa, 0xbb];

        let read: Vec<_> = obus(&two)
            .map(|obu| (obu.unit, obu.at, obu.payload_at, obu.payload.len()))
            .collect();

        assert_eq!(read, [(Unit::Delimiter, 0, 2, 0), (Unit::Header, 2, 4, 2)]);
        assert!(are_whole(&two));
        assert!(!are_whole(&two[..5]));
    }
}
