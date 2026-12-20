use rayon::prelude::*;

const ACROSS: usize = 4;
const BYTES_OF_ONE_PART: usize = 8;
const ROWS_AT_ONCE: usize = 16;

type Block = [[u8; 4]; ACROSS * ACROSS];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Older {
    Colour { has_holes: bool },
    ColourAndAlpha,
    OneChannel,
}

fn opened(packed: u16) -> [u16; 3] {
    let five = |part: u16| part << 3 | part >> 2;
    let six = |part: u16| part << 2 | part >> 4;

    [
        five(packed >> 11),
        six(packed >> 5 & 0x3F),
        five(packed & 0x1F),
    ]
}

fn between(first: [u16; 3], second: [u16; 3], shares: [u16; 2]) -> [u8; 4] {
    let all = shares[0] + shares[1];
    let mut mixed = [255; 4];

    for (into, (first, second)) in mixed.iter_mut().zip(first.into_iter().zip(second)) {
        *into = ((first * shares[0] + second * shares[1] + all / 2) / all) as u8;
    }

    mixed
}

fn colours(part: &[u8; BYTES_OF_ONE_PART], may_have_three: bool, third_after_black: u8) -> Block {
    let [a, b, c, d, indices @ ..] = *part;

    let ends = [u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d])];
    let [first, second] = ends.map(opened);

    let mix = |shares| between(first, second, shares);

    let choices = if ends[0] > ends[1] || !may_have_three {
        [mix([1, 0]), mix([0, 1]), mix([2, 1]), mix([1, 2])]
    } else {
        [
            mix([1, 0]),
            mix([0, 1]),
            mix([1, 1]),
            [0, 0, 0, third_after_black],
        ]
    };
    let indices = u32::from_le_bytes(indices);

    std::array::from_fn(|pixel| choices[(indices >> (pixel * 2) & 3) as usize])
}

fn steps(part: &[u8; BYTES_OF_ONE_PART]) -> [u8; ACROSS * ACROSS] {
    let [first, second, indices @ ..] = *part;

    let (one, other) = (u16::from(first), u16::from(second));

    let mix = |share: u16, all: u16| ((one * (all - share) + other * share + all / 2) / all) as u8;

    let choices = if first > second {
        [
            first,
            second,
            mix(1, 7),
            mix(2, 7),
            mix(3, 7),
            mix(4, 7),
            mix(5, 7),
            mix(6, 7),
        ]
    } else {
        [
            first,
            second,
            mix(1, 5),
            mix(2, 5),
            mix(3, 5),
            mix(4, 5),
            0,
            255,
        ]
    };
    let indices = indices
        .iter()
        .rev()
        .fold(0_u64, |bits, byte| bits << 8 | u64::from(*byte));

    std::array::from_fn(|pixel| choices[(indices >> (pixel * 3) & 7) as usize])
}

impl Older {
    const fn parts(self) -> usize {
        match self {
            Self::Colour { .. } | Self::OneChannel => 1,
            Self::ColourAndAlpha => 2,
        }
    }

    pub const fn bytes_of(self, width: u32, height: u32) -> u64 {
        width.div_ceil(ACROSS as u32) as u64
            * height.div_ceil(ACROSS as u32) as u64
            * (self.parts() * BYTES_OF_ONE_PART) as u64
    }

    fn block(self, parts: &[[u8; BYTES_OF_ONE_PART]]) -> Block {
        match self {
            Self::Colour { has_holes } => colours(&parts[0], true, if has_holes { 0 } else { 255 }),

            Self::ColourAndAlpha => {
                let mut block = colours(&parts[1], false, 255);

                for (pixel, alpha) in block.iter_mut().zip(steps(&parts[0])) {
                    pixel[3] = alpha;
                }

                block
            }

            Self::OneChannel => steps(&parts[0]).map(|grey| [grey, grey, grey, 255]),
        }
    }

    pub fn unfolded(self, bytes: &[u8], (width, height): (u32, u32)) -> Vec<[u8; 4]> {
        let wide = width as usize;
        let mut pixels = vec![[0; 4]; wide * height as usize];

        let (parts, _) = bytes.as_chunks::<BYTES_OF_ONE_PART>();
        let parts_of_a_row = wide.div_ceil(ACROSS) * self.parts();

        pixels
            .par_chunks_mut(wide * ACROSS)
            .zip(parts.par_chunks(parts_of_a_row))
            .with_min_len(ROWS_AT_ONCE)
            .for_each(|(rows, blocks)| {
                for (left, parts) in (0..).step_by(ACROSS).zip(blocks.chunks(self.parts())) {
                    let block = self.block(parts);

                    for (row, texels) in rows.chunks_mut(wide).zip(block.chunks(ACROSS)) {
                        for (into, texel) in row[left..].iter_mut().zip(texels) {
                            *into = *texel;
                        }
                    }
                }
            });

        pixels
    }
}
