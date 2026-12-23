mod chosen;
mod coded;
mod guess;
mod light;
mod line;
mod modes;
mod spread;

#[cfg(test)]
mod tests;

use chosen::chosen_for;

pub use self::light::of_light;

pub const BYTES: usize = 16;
pub const PIXELS: usize = 16;

const CHANNELS: usize = 4;
const ALPHA: usize = 3;
const MOST: f32 = 255.0;

pub fn four_channels(pixels: &[[u8; CHANNELS]; PIXELS]) -> [u8; BYTES] {
    chosen_for(pixels).written()
}

fn bits_of(block: u128, at: u32, count: u32) -> u8 {
    (block >> at & ((1 << count) - 1)) as u8
}

const fn widened(value: u8, bits: u32) -> u8 {
    let value = value as u16;

    (value << (8 - bits) | value >> (2 * bits - 8)) as u8
}

pub fn least_alpha(block: &[u8; BYTES]) -> u8 {
    const OF_A_PIXEL_WITHOUT_ALPHA: u8 = 255;
    const CHANNELS: u32 = 4;

    let mode = block[0].trailing_zeros();
    let block = u128::from_le_bytes(*block);
    let least = |ends: &[u8]| ends.iter().copied().min().unwrap_or(0);

    let kept_apart = |colours_at: u32, colour_bits: u32, alpha_bits: u32| {
        let channel_shown_as_alpha = (u32::from(bits_of(block, mode + 1, 2)) + 3) % CHANNELS;
        let (bits, at) = if channel_shown_as_alpha == 3 {
            (alpha_bits, colours_at + colour_bits * 6)
        } else {
            (
                colour_bits,
                colours_at + colour_bits * 2 * channel_shown_as_alpha,
            )
        };

        least(&[0, 1].map(|end| widened(bits_of(block, at + end * bits, bits), bits)))
    };

    match mode {
        0..=3 => OF_A_PIXEL_WITHOUT_ALPHA,
        4 => kept_apart(8, 5, 6),
        5 => kept_apart(8, 7, 8),

        6 => least(
            &[0, 1].map(|end| bits_of(block, 49 + end * 7, 7) << 1 | bits_of(block, 63 + end, 1)),
        ),

        7 => least(&[0, 1, 2, 3].map(|end| {
            let stepped = bits_of(block, 74 + end * 5, 5) << 1 | bits_of(block, 94 + end, 1);

            widened(stepped, 6)
        })),

        _ => 0,
    }
}

fn one_channel(values: [u8; PIXELS]) -> [u8; 8] {
    let most = values.iter().copied().max().unwrap_or(0);
    let least = values.iter().copied().min().unwrap_or(0);
    let mut bytes = [0; 8];

    bytes[0] = most;
    bytes[1] = least;

    if most == least {
        return bytes;
    }

    let range = u32::from(most - least);
    let mut bits = 0_u64;

    for (pixel, value) in values.into_iter().enumerate() {
        let step = (u32::from(most - value) * 14 + range) / (range * 2);
        let index = match step {
            0 => 0,
            7 => 1,
            between => u64::from(between) + 1,
        };

        bits |= index << (pixel * 3);
    }

    bytes[2..].copy_from_slice(&bits.to_le_bytes()[..6]);

    bytes
}

pub fn two_channels(pixels: &[[u8; 4]; PIXELS]) -> [u8; BYTES] {
    let mut bytes = [0; BYTES];

    let (first, second) = bytes.split_at_mut(8);

    first.copy_from_slice(&one_channel(pixels.map(|pixel| pixel[0])));
    second.copy_from_slice(&one_channel(pixels.map(|pixel| pixel[1])));

    bytes
}
