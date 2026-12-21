use crate::error::{Error, Result};

const OBU_SEQUENCE_HEADER: u32 = 1;
const OBU_FRAME_HEADER: u32 = 3;
const OBU_FRAME: u32 = 6;
const KEY_FRAME: u32 = 0;
const BYTES_BEFORE_THE_OBUS_OF_AN_AV1C: usize = 4;
const MOST_BYTES_OF_A_LENGTH: usize = 8;
const MOST_LEADING_ZEROS: u32 = 32;
const LEVEL_FROM_WHICH_A_TIER_IS_SAID: u32 = 7;
const MOST_OPERATING_POINTS: u32 = 32;
const PRIMARIES_OF_BT709: u8 = 1;
const CURVE_OF_SRGB: u8 = 13;
const IDENTITY_MATRIX: u8 = 0;
const UNSPECIFIED: u8 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Subsampled {
    #[default]
    Both,
    Across,
    Neither,
    Monochrome,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Described {
    pub primaries: u8,
    pub curve: u8,
    pub matrix: u8,
    pub is_full_range: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sequence {
    pub profile: u32,
    pub most: [u32; 2],
    pub bits: u32,
    pub subsampled: Subsampled,
    pub described: Described,
}

struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Bits<'a> {
    const fn of(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn bit(&mut self) -> Result<u32> {
        let byte = self
            .bytes
            .get(self.at / 8)
            .ok_or(Error::SequenceEndsEarly)?;
        let bit = (byte >> (7 - self.at % 8)) & 1;

        self.at += 1;

        Ok(u32::from(bit))
    }

    fn read(&mut self, count: u32) -> Result<u32> {
        let mut value = 0;

        for _ in 0..count {
            value = (value << 1) | self.bit()?;
        }

        Ok(value)
    }

    fn flag(&mut self) -> Result<bool> {
        Ok(self.bit()? == 1)
    }

    fn uvlc(&mut self) -> Result<u32> {
        let mut leading = 0;

        while !self.flag()? {
            leading += 1;

            if leading >= MOST_LEADING_ZEROS {
                return Err(Error::SequenceEndsEarly);
            }
        }

        Ok(self.read(leading)?.saturating_add((1 << leading) - 1))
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

fn obus(bytes: &[u8]) -> impl Iterator<Item = (u32, &[u8])> {
    let mut rest = bytes;

    std::iter::from_fn(move || {
        let (&header, after) = rest.split_first()?;
        let kind = u32::from((header >> 3) & 0x0f);
        let has_extension = header & 0x04 != 0;
        let has_size = header & 0x02 != 0;

        let after = if has_extension {
            after.get(1..)?
        } else {
            after
        };

        let (payload, left) = if has_size {
            let (size, read) = leb128(after)?;
            let size = usize::try_from(size).ok()?;
            let after = &after[read..];

            (after.get(..size)?, &after[size..])
        } else {
            (after, &after[after.len()..])
        };

        rest = left;

        Some((kind, payload))
    })
}

pub fn is_a_key_picture(bytes: &[u8]) -> bool {
    obus(bytes)
        .find(|(kind, _)| matches!(*kind, OBU_FRAME_HEADER | OBU_FRAME))
        .is_some_and(|(_, payload)| {
            let mut bits = Bits::of(payload);

            matches!(bits.flag(), Ok(false)) && bits.read(2).ok() == Some(KEY_FRAME)
        })
}

impl Sequence {
    pub fn in_obus(bytes: &[u8]) -> Result<Self> {
        let (_, payload) = obus(bytes)
            .find(|(kind, _)| *kind == OBU_SEQUENCE_HEADER)
            .ok_or(Error::NoSequence)?;

        Self::read(payload)
    }

    pub fn in_a_configuration(bytes: &[u8]) -> Result<Self> {
        Self::in_obus(
            bytes
                .get(BYTES_BEFORE_THE_OBUS_OF_AN_AV1C..)
                .ok_or(Error::NoSequence)?,
        )
    }

    fn read(payload: &[u8]) -> Result<Self> {
        let mut bits = Bits::of(payload);

        let profile = bits.read(3)?;
        let _still_picture = bits.flag()?;
        let is_reduced = bits.flag()?;

        if is_reduced {
            bits.read(5)?;
        } else {
            points(&mut bits)?;
        }

        let width_bits = bits.read(4)? + 1;
        let height_bits = bits.read(4)? + 1;

        let most = [
            bits.read(width_bits)?.saturating_add(1),
            bits.read(height_bits)?.saturating_add(1),
        ];

        if !is_reduced && bits.flag()? {
            bits.read(4 + 3)?;
        }

        bits.read(3)?;

        if !is_reduced {
            tools(&mut bits)?;
        }

        bits.read(3)?;

        let (bits_of_a_sample, subsampled, described) = colour(&mut bits, profile)?;

        Ok(Self {
            profile,
            most,
            bits: bits_of_a_sample,
            subsampled,
            described,
        })
    }
}

fn points(bits: &mut Bits<'_>) -> Result<()> {
    let mut delay_bits = 0;

    let has_a_decoder_model = if bits.flag()? {
        bits.read(32)?;
        bits.read(32)?;

        if bits.flag()? {
            bits.uvlc()?;
        }

        let has_one = bits.flag()?;

        if has_one {
            delay_bits = bits.read(5)? + 1;
            bits.read(32)?;
            bits.read(5 + 5)?;
        }

        has_one
    } else {
        false
    };
    let has_display_delays = bits.flag()?;
    let count = bits.read(5)? + 1;

    for _ in 0..count.min(MOST_OPERATING_POINTS) {
        bits.read(12)?;

        if bits.read(5)? > LEVEL_FROM_WHICH_A_TIER_IS_SAID {
            bits.read(1)?;
        }

        if has_a_decoder_model && bits.flag()? {
            bits.read(delay_bits)?;
            bits.read(delay_bits)?;
            bits.read(1)?;
        }

        if has_display_delays && bits.flag()? {
            bits.read(4)?;
        }
    }

    Ok(())
}

fn tools(bits: &mut Bits<'_>) -> Result<()> {
    bits.read(4)?;

    let has_order_hints = bits.flag()?;

    if has_order_hints {
        bits.read(2)?;
    }

    let chooses_screen_content = bits.flag()?;
    let forces_screen_content = chooses_screen_content || bits.flag()?;

    if forces_screen_content && !bits.flag()? {
        bits.read(1)?;
    }

    if has_order_hints {
        bits.read(3)?;
    }

    Ok(())
}

fn colour(bits: &mut Bits<'_>, profile: u32) -> Result<(u32, Subsampled, Described)> {
    let is_high = bits.flag()?;
    let depth = match (profile, is_high) {
        (2, true) if bits.flag()? => 12,
        (_, true) => 10,
        (_, false) => 8,
    };
    let is_monochrome = profile != 1 && bits.flag()?;
    let (primaries, curve, matrix) = if bits.flag()? {
        (
            bits.read(8)? as u8,
            bits.read(8)? as u8,
            bits.read(8)? as u8,
        )
    } else {
        (UNSPECIFIED, UNSPECIFIED, UNSPECIFIED)
    };

    let described = |is_full_range| Described {
        primaries,
        curve,
        matrix,
        is_full_range,
    };

    if is_monochrome {
        return Ok((depth, Subsampled::Monochrome, described(bits.flag()?)));
    }

    if primaries == PRIMARIES_OF_BT709 && curve == CURVE_OF_SRGB && matrix == IDENTITY_MATRIX {
        return Ok((depth, Subsampled::Neither, described(true)));
    }

    let is_full_range = bits.flag()?;
    let subsampled = match profile {
        0 => Subsampled::Both,
        1 => Subsampled::Neither,

        _ if depth == 12 => match bits.flag()? {
            true if bits.flag()? => Subsampled::Both,
            true => Subsampled::Across,
            false => Subsampled::Neither,
        },

        _ => Subsampled::Across,
    };

    Ok((depth, subsampled, described(is_full_range)))
}

#[cfg(test)]
mod tests {
    use super::{Bits, leb128};
    use crate::error::Error;

    #[test]
    fn a_length_is_read_seven_bits_at_a_time_and_never_past_eight_bytes() {
        assert_eq!(leb128(&[0x05]), Some((5, 1)));
        assert_eq!(leb128(&[0x80, 0x01]), Some((128, 2)));
        assert_eq!(leb128(&[0xff; 9]), None);
    }

    #[test]
    fn a_number_of_leading_zeros_is_capped() {
        let zeros = [0u8; 8];

        assert!(matches!(
            Bits::of(&zeros).uvlc(),
            Err(Error::SequenceEndsEarly)
        ));
        assert_eq!(Bits::of(&[0b0101_0000]).uvlc().ok(), Some(1));
    }
}
