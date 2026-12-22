use basisu::SourceFormat;
use laurus_color::ColoursIn;

use super::damaged;
use crate::error::Result;

const PRIMARIES_AT: usize = 13;
const OF_BT2020: u8 = 4;
const OF_DISPLAY_P3: u8 = 10;
const FIRST_SAMPLE_AT: usize = 28;
const BYTES_OF_A_SAMPLE: usize = 16;
const CHANNEL_WITHIN_A_SAMPLE: usize = 3;
const BITS_OF_A_CHANNEL: u8 = 0x0F;

const SECOND_CHANNEL_OF_ETC1S: u8 = 4;
const TWO_CHANNELS_OF_UASTC: [u8; 2] = [5, 6];

const BYTES_OF_A_LENGTH: usize = 4;
const LAID_AS_THEY_COME: [(&[u8], &[&[u8]]); 2] = [
    (b"KTXorientation", &[b"rd"]),
    (b"KTXswizzle", &[b"rgba", b"rgb1"]),
];

pub fn colours_in(description: &[u8]) -> ColoursIn {
    match description.get(PRIMARIES_AT) {
        Some(&OF_DISPLAY_P3) => ColoursIn::DisplayP3,
        Some(&OF_BT2020) => ColoursIn::Working,
        _ => ColoursIn::Bt709,
    }
}

pub fn says_colours(description: &[u8], format: SourceFormat) -> Result<bool> {
    let samples = description.get(FIRST_SAMPLE_AT..).ok_or_else(damaged)?;
    let (samples, _) = samples.as_chunks::<BYTES_OF_A_SAMPLE>();

    let mut channels = samples
        .iter()
        .map(|sample| sample[CHANNEL_WITHIN_A_SAMPLE] & BITS_OF_A_CHANNEL);

    Ok(!channels.any(|channel| match format {
        SourceFormat::Etc1s => channel == SECOND_CHANNEL_OF_ETC1S,
        _ => TWO_CHANNELS_OF_UASTC.contains(&channel),
    }))
}

pub fn is_laid_as_it_comes(mut keys: &[u8]) -> Result<bool> {
    while let Some((length, rest)) = keys.split_first_chunk::<BYTES_OF_A_LENGTH>() {
        let length = u32::from_le_bytes(*length) as usize;
        let said = rest.get(..length).ok_or_else(damaged)?;
        let after = length.next_multiple_of(BYTES_OF_A_LENGTH);

        let mut parts = said.splitn(2, |byte| *byte == 0);

        let key = parts.next().unwrap_or_default();
        let value = parts.next().ok_or_else(damaged)?;
        let value = value.strip_suffix(b"\0").unwrap_or(value);

        if LAID_AS_THEY_COME
            .iter()
            .any(|(named, laid)| *named == key && !laid.contains(&value))
        {
            return Ok(false);
        }

        keys = rest.get(after..).unwrap_or_default();
    }

    Ok(true)
}
