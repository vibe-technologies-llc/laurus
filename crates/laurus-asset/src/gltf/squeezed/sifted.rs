use glam::Vec3;

use crate::gltf::squeezed::Filter;

const BYTES_OF_AN_EXPONENT_AND_ITS_PART: usize = 4;
const SHARE_OF_THE_LARGEST: f32 = std::f32::consts::FRAC_1_SQRT_2;

#[derive(Clone, Copy)]
enum Wide {
    Eight,
    Sixteen,
}

impl Wide {
    const fn of(stride: usize) -> Option<Self> {
        match stride {
            4 => Some(Self::Eight),
            8 => Some(Self::Sixteen),
            _ => None,
        }
    }

    const fn bits(self) -> u32 {
        match self {
            Self::Eight => 8,
            Self::Sixteen => 16,
        }
    }

    const fn bytes(self) -> usize {
        self.bits() as usize / 8
    }

    fn most_signed(self) -> f32 {
        ((1_u32 << (self.bits() - 1)) - 1) as f32
    }

    fn most(self) -> f32 {
        ((1_u32 << self.bits()) - 1) as f32
    }

    fn unsigned(self, element: &[u8]) -> [u32; 4] {
        match self {
            Self::Eight => [0, 1, 2, 3].map(|at| u32::from(element[at])),

            Self::Sixteen => {
                [0, 2, 4, 6].map(|at| u32::from(u16::from_le_bytes([element[at], element[at + 1]])))
            }
        }
    }

    fn signed(self, element: &[u8]) -> [i32; 4] {
        let unused = 32 - self.bits();

        self.unsigned(element)
            .map(|part| ((part << unused) as i32) >> unused)
    }

    fn writes(self, element: &mut [u8], parts: [i32; 4]) {
        for (into, part) in element.chunks_exact_mut(self.bytes()).zip(parts) {
            into.copy_from_slice(&part.to_le_bytes()[..self.bytes()]);
        }
    }
}

fn unfolded(element: &mut [u8], wide: Wide) {
    let parts = wide.signed(element);
    let [x, y, one, _] = parts.map(|part| part as f32);

    let [x, y] = [x / one, y / one];

    let z = 1.0 - x.abs() - y.abs();
    let under = z.min(0.0).abs();

    let unit = Vec3::new(x - under.copysign(x), y - under.copysign(y), z).normalize_or_zero();
    let [x, y, z] = (unit * wide.most_signed())
        .to_array()
        .map(|part| part.round() as i32);

    wide.writes(element, [x, y, z, parts[3]]);
}

fn turned(element: &mut [u8]) {
    let wide = Wide::Sixteen;
    let [x, y, z, last] = wide.signed(element);
    let one = (last | 3) as f32;

    let others = [x, y, z].map(|part| part as f32 / one * SHARE_OF_THE_LARGEST);
    let squared: f32 = others.iter().map(|part| part * part).sum();
    let largest = (1.0 - squared).max(0.0).sqrt();

    let at = (last & 3) as usize;
    let mut whole = [0; 4];

    for (number, part) in [largest, others[0], others[1], others[2]]
        .into_iter()
        .enumerate()
    {
        whole[(at + number) % 4] = (part * wide.most_signed()).round() as i32;
    }

    wide.writes(element, whole);
}

fn raised(number: &mut [u8; BYTES_OF_AN_EXPONENT_AND_ITS_PART]) {
    let word = i32::from_le_bytes(*number);
    let exponent = word >> 24;
    let part = (word << 8) >> 8;

    *number = ((f64::from(part) * f64::from(exponent).exp2()) as f32).to_le_bytes();
}

fn coloured(element: &mut [u8], wide: Wide) {
    let [light, _, _, held] = wide.unsigned(element).map(|part| part as i32);
    let [_, orange, green, _] = wide.signed(element);

    let bits = u32::BITS - (held as u32).leading_zeros();
    let most = (1_i32 << bits) - 1;
    let alpha = held & (most >> 1);
    let alpha = (alpha << 1) | (alpha & 1);
    let grown = wide.most() / most as f32;

    let parts = [
        light + orange - green,
        light + green,
        light - orange - green,
        alpha,
    ]
    .map(|part| (part as f32 * grown).round().clamp(0.0, wide.most()) as i32);

    wide.writes(element, parts);
}

pub fn through(whole: &mut [u8], stride: usize, filter: Filter) -> Option<()> {
    match filter {
        Filter::None => {}

        Filter::Octahedral => {
            let wide = Wide::of(stride)?;

            for element in whole.chunks_exact_mut(stride) {
                unfolded(element, wide);
            }
        }

        Filter::Quaternion => {
            let Some(Wide::Sixteen) = Wide::of(stride) else {
                return None;
            };

            whole.chunks_exact_mut(stride).for_each(turned);
        }

        Filter::Exponential => whole.as_chunks_mut().0.iter_mut().for_each(raised),

        Filter::Color => {
            let wide = Wide::of(stride)?;

            for element in whole.chunks_exact_mut(stride) {
                coloured(element, wide);
            }
        }
    }

    Some(())
}
