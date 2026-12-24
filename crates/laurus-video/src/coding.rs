use laurus_color::Coded;
use laurus_core::{av1::Subsampled, span};
use rayon::prelude::*;

use crate::{
    colour::coded,
    converting::Planes,
    error::{Error, Result},
    writing::{BITS_WRITTEN, Colours},
};

pub struct Coder {
    parts: [Part; 3],
}

#[derive(Clone, Copy, Debug)]
struct Part {
    of: [f32; 3],
    from: f32,
    most: f32,
}

impl Part {
    fn of(self, signal: [f32; 3]) -> f32 {
        signal
            .iter()
            .zip(self.of)
            .fold(self.from, |code, (signal, by)| signal.mul_add(by, code))
    }

    fn sample(self, code: f32) -> u16 {
        code.round().clamp(0.0, self.most) as u16
    }
}

impl Coder {
    pub fn of(colours: Colours) -> Result<Self> {
        let described = colours.described();
        let coded = coded(described)?;
        let codes = |coded: Coded, signal| {
            coded
                .codes(signal, BITS_WRITTEN)
                .ok_or(Error::UnknownMatrix {
                    code: described.matrix,
                })
        };

        let black = codes(coded, [0.0; 3])?;
        let red = codes(coded, [1.0, 0.0, 0.0])?;
        let green = codes(coded, [0.0, 1.0, 0.0])?;
        let blue = codes(coded, [0.0, 0.0, 1.0])?;

        Ok(Self {
            parts: [0, 1, 2].map(|part| Part {
                of: [red, green, blue].map(|codes| (codes[part] - black[part]) as f32),
                from: black[part] as f32,
                most: ((1_u32 << BITS_WRITTEN) - 1) as f32,
            }),
        })
    }

    pub fn planes(&self, size: [u32; 2], signal: &[[f32; 3]]) -> Planes {
        let [width, height] = size.map(|side| side as usize);
        let [luma, blue, red] = self.parts;
        let _span = span("code a picture");

        let samples = signal
            .par_iter()
            .with_min_len(width)
            .map(|signal| luma.sample(luma.of(*signal)))
            .collect();

        let at = |x: usize, y: usize| signal[y.min(height - 1) * width + x.min(width - 1)];
        let halved: Vec<[u16; 2]> = (0..height.div_ceil(2))
            .into_par_iter()
            .flat_map_iter(|row| {
                (0..width.div_ceil(2)).map(move |column| {
                    let gathered = around(&at, column * 2, row * 2);

                    [blue, red].map(|part| part.sample(part.of(gathered)))
                })
            })
            .collect();

        Planes {
            size,
            bits: BITS_WRITTEN,
            subsampled: Subsampled::Both,
            samples: [
                samples,
                halved.iter().map(|[blue, _]| *blue).collect(),
                halved.iter().map(|[_, red]| *red).collect(),
            ],
        }
    }
}

fn around(at: &impl Fn(usize, usize) -> [f32; 3], x: usize, y: usize) -> [f32; 3] {
    let mut gathered = [0.0; 3];

    for (column, across) in [(x.saturating_sub(1), 1.0), (x, 2.0), (x + 1, 1.0)] {
        for row in [y, y + 1] {
            for (gathered, part) in gathered.iter_mut().zip(at(column, row)) {
                *gathered += part * across / 8.0;
            }
        }
    }

    gathered
}

#[cfg(test)]
mod tests {
    use laurus_color::{Primaries, Volume};

    use super::Coder;
    use crate::{colour::coded, writing::Colours};

    const HDR: Colours = Colours::Hdr10 {
        mastered: Volume {
            primaries: Primaries::BT2020,
            minimum: 0.005,
            maximum: 1000.0,
        },
    };

    #[test]
    fn a_picture_of_one_colour_is_coded_to_the_codes_of_that_colour() {
        for colours in [Colours::Bt709, HDR] {
            let coder = Coder::of(colours).expect("a coder");
            let coded = coded(colours.described()).expect("a colour");

            for signal in [[0.0; 3], [1.0; 3], [0.25, 0.5, 0.75], [1.0, 0.0, 0.0]] {
                let planes = coder.planes([6, 4], &[signal; 24]);
                let codes = coded.codes(signal.map(f64::from), 10).expect("codes");

                assert!(planes.is_whole());

                for (samples, code) in planes.samples.iter().zip(codes) {
                    assert!(
                        samples
                            .iter()
                            .all(|sample| (f64::from(*sample) - code).abs() < 0.51),
                        "{signal:?} is {samples:?} where {code} was meant"
                    );
                }
            }
        }
    }

    #[test]
    fn chroma_is_gathered_where_a_picture_is_read_as_having_it() {
        let coder = Coder::of(Colours::Bt709).expect("a coder");
        let [width, height] = [32_u32, 16_u32];

        let ramp: Vec<[f32; 3]> = (0..height)
            .flat_map(|_| (0..width).map(|x| [x as f32 / width as f32, 0.0, 0.0]))
            .collect();

        let planes = coder.planes([width, height], &ramp);
        let red = coder.parts[2];

        for column in 1..width as usize / 2 {
            let wanted = red.of(ramp[column * 2]);
            let found = f32::from(planes.samples[2][column]);

            assert!((found - wanted).abs() <= 0.51, "{found} for {wanted}");
        }
    }
}
