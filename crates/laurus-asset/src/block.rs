pub const BYTES: usize = 16;
pub const PIXELS: usize = 16;

const CHANNELS: usize = 4;
const WEIGHTS: [u16; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];
const STEPS: f32 = 15.0;
const TURNS_TOWARD_THE_AXIS: usize = 6;
const REFINEMENTS: usize = 2;
const MODE_SIX: u128 = 1 << 6;
const OPAQUE: f32 = 255.0;

type Pixel = [f32; CHANNELS];

#[derive(Clone, Copy)]
struct Ends {
    sevens: [[u8; CHANNELS]; 2],
    lowest: [u8; 2],
}

#[derive(Clone, Copy)]
struct Fitted {
    ends: Ends,
    indices: [u8; PIXELS],
    error: f32,
}

fn dot(a: &Pixel, b: &Pixel) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
}

fn less(a: &Pixel, b: &Pixel) -> Pixel {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]]
}

fn mean_of(pixels: &[Pixel; PIXELS]) -> Pixel {
    let mut mean = [0.0; CHANNELS];

    for pixel in pixels {
        for (sum, part) in mean.iter_mut().zip(pixel) {
            *sum += part / PIXELS as f32;
        }
    }

    mean
}

fn axis_of(pixels: &[Pixel; PIXELS], mean: &Pixel) -> Pixel {
    let mut axis = [1.0, 1.0, 1.0, 0.5];
    let mut farthest = 0.0;

    for pixel in pixels {
        let away = less(pixel, mean);
        let length = dot(&away, &away);

        if length > farthest {
            farthest = length;
            axis = away;
        }
    }

    for _ in 0..TURNS_TOWARD_THE_AXIS {
        let mut turned = [0.0; CHANNELS];

        for pixel in pixels {
            let away = less(pixel, mean);
            let along = dot(&away, &axis);

            for (sum, part) in turned.iter_mut().zip(&away) {
                *sum += part * along;
            }
        }

        let length = dot(&turned, &turned).sqrt();

        if length <= f32::EPSILON {
            break;
        }

        axis = turned.map(|part| part / length);
    }

    let length = dot(&axis, &axis).sqrt();

    if length > f32::EPSILON {
        axis.map(|part| part / length)
    } else {
        axis
    }
}

impl Ends {
    fn stepped(ends: [Pixel; 2], opaque: bool) -> Self {
        let mut sevens = [[0; CHANNELS]; 2];
        let mut lowest = [0; 2];

        for (end, (sevens, lowest)) in ends.iter().zip(sevens.iter_mut().zip(&mut lowest)) {
            let tried = [0_u8, 1].map(|low| {
                let stepped =
                    end.map(|part| ((part - f32::from(low)) * 0.5).round().clamp(0.0, 127.0) as u8);
                let error: f32 = end
                    .iter()
                    .zip(&stepped)
                    .map(|(part, seven)| {
                        let off = part - f32::from(seven << 1 | low);

                        off * off
                    })
                    .sum();

                (stepped, low, error)
            });
            let best = if opaque || tried[1].2 <= tried[0].2 {
                tried[1]
            } else {
                tried[0]
            };

            (*sevens, *lowest) = (best.0, best.1);
        }

        Self { sevens, lowest }
    }

    fn eights(&self) -> [[u8; CHANNELS]; 2] {
        [0, 1].map(|end| self.sevens[end].map(|seven| seven << 1 | self.lowest[end]))
    }

    fn palette(&self) -> [Pixel; 16] {
        let [first, second] = self.eights();

        WEIGHTS.map(|weight| {
            [0, 1, 2, 3].map(|channel| {
                f32::from(
                    ((64 - weight) * u16::from(first[channel])
                        + weight * u16::from(second[channel])
                        + 32)
                        >> 6,
                )
            })
        })
    }
}

fn fitted(pixels: &[Pixel; PIXELS], ends: Ends) -> Fitted {
    let palette = ends.palette();
    let along = less(&palette[15], &palette[0]);
    let length = dot(&along, &along);
    let mut indices = [0; PIXELS];
    let mut error = 0.0;

    for (pixel, index) in pixels.iter().zip(&mut indices) {
        let guess = if length > 0.0 {
            (dot(&less(pixel, &palette[0]), &along) / length * STEPS)
                .round()
                .clamp(0.0, STEPS) as usize
        } else {
            0
        };
        let (best, off) = (guess.saturating_sub(1)..=(guess + 1).min(15))
            .map(|index| {
                let away = less(pixel, &palette[index]);

                (index, dot(&away, &away))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((0, 0.0));

        *index = best as u8;
        error += off;
    }

    Fitted {
        ends,
        indices,
        error,
    }
}

fn ends_for(pixels: &[Pixel; PIXELS], indices: &[u8; PIXELS]) -> Option<[Pixel; 2]> {
    let mut squares = [0.0_f32; 3];
    let mut sums = [[0.0_f32; CHANNELS]; 2];

    for (pixel, index) in pixels.iter().zip(indices) {
        let second = f32::from(WEIGHTS[usize::from(*index)]) / 64.0;
        let first = 1.0 - second;

        squares[0] += first * first;
        squares[1] += first * second;
        squares[2] += second * second;

        for channel in 0..CHANNELS {
            sums[0][channel] += first * pixel[channel];
            sums[1][channel] += second * pixel[channel];
        }
    }

    let determinant = squares[0] * squares[2] - squares[1] * squares[1];

    (determinant.abs() > 1e-4).then(|| {
        [
            [0, 1, 2, 3].map(|channel| {
                ((sums[0][channel] * squares[2] - sums[1][channel] * squares[1]) / determinant)
                    .clamp(0.0, 255.0)
            }),
            [0, 1, 2, 3].map(|channel| {
                ((sums[1][channel] * squares[0] - sums[0][channel] * squares[1]) / determinant)
                    .clamp(0.0, 255.0)
            }),
        ]
    })
}

fn written(fitted: &Fitted) -> [u8; BYTES] {
    let Fitted {
        mut ends,
        mut indices,
        ..
    } = *fitted;

    if indices[0] >= 8 {
        ends.sevens.swap(0, 1);
        ends.lowest.swap(0, 1);
        indices = indices.map(|index| 15 - index);
    }

    let mut bits = MODE_SIX;
    let mut at = 7;

    for channel in 0..CHANNELS {
        for end in ends.sevens {
            bits |= u128::from(end[channel]) << at;
            at += 7;
        }
    }

    for lowest in ends.lowest {
        bits |= u128::from(lowest) << at;
        at += 1;
    }

    for (pixel, index) in indices.into_iter().enumerate() {
        bits |= u128::from(index) << at;
        at += if pixel == 0 { 3 } else { 4 };
    }

    bits.to_le_bytes()
}

pub fn four_channels(pixels: &[[u8; 4]; PIXELS]) -> [u8; BYTES] {
    let pixels = pixels.map(|pixel| pixel.map(f32::from));
    let opaque = pixels.iter().all(|pixel| pixel[3] >= OPAQUE);
    let mean = mean_of(&pixels);

    let axis = axis_of(&pixels, &mean);

    let (least, most) = pixels
        .iter()
        .map(|pixel| dot(&less(pixel, &mean), &axis))
        .fold((0.0_f32, 0.0_f32), |(least, most), along| {
            (least.min(along), most.max(along))
        });

    let ends = [least, most].map(|along| {
        [0, 1, 2, 3].map(|channel| (mean[channel] + axis[channel] * along).clamp(0.0, 255.0))
    });

    let mut best = fitted(&pixels, Ends::stepped(ends, opaque));

    for _ in 0..REFINEMENTS {
        if best.error <= 0.0 {
            break;
        }

        let Some(ends) = ends_for(&pixels, &best.indices) else {
            break;
        };
        let refined = fitted(&pixels, Ends::stepped(ends, opaque));

        if refined.error >= best.error {
            break;
        }

        best = refined;
    }

    written(&best)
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

#[cfg(test)]
mod tests {
    use super::{BYTES, PIXELS, WEIGHTS, four_channels, least_alpha, two_channels};

    fn unpacked(block: [u8; BYTES]) -> [[u8; 4]; PIXELS] {
        let bits = u128::from_le_bytes(block);
        let mut at = 7;

        let mut taken = |count: u32| {
            let value = (bits >> at) & ((1 << count) - 1);

            at += count;

            value as u16
        };

        assert_eq!(bits & 0x7f, 0x40);

        let mut ends = [[0_u16; 4]; 2];

        for channel in 0..4 {
            for end in &mut ends {
                end[channel] = taken(7) << 1;
            }
        }

        for end in &mut ends {
            let lowest = taken(1);

            for part in end {
                *part |= lowest;
            }
        }

        let mut pixels = [[0; 4]; PIXELS];

        for (pixel, into) in pixels.iter_mut().enumerate() {
            let weight = WEIGHTS[usize::from(taken(if pixel == 0 { 3 } else { 4 }))];

            *into = [0, 1, 2, 3].map(|channel| {
                (((64 - weight) * ends[0][channel] + weight * ends[1][channel] + 32) >> 6) as u8
            });
        }

        assert_eq!(at, 128);

        pixels
    }

    fn written(fields: &[(u32, u128)]) -> [u8; BYTES] {
        let mut at = 0;
        let mut bits = 0;

        for (count, value) in fields {
            bits |= value << at;
            at += count;
        }

        bits.to_le_bytes()
    }

    #[test]
    fn no_pixel_of_a_block_is_clearer_than_its_least_alpha_says() {
        for (first, last) in [(255, 255), (0, 255), (90, 200), (17, 17)] {
            let mut pixels = [[10, 20, 30, first]; PIXELS];

            pixels[9][3] = last;

            let block = four_channels(&pixels);
            let clearest = unpacked(block).map(|pixel| pixel[3]).into_iter().min();

            assert!(Some(least_alpha(&block)) <= clearest);
            assert_eq!(least_alpha(&block) == 255, first == 255);
        }
    }

    #[test]
    fn the_least_alpha_is_read_out_of_every_mode_and_wherever_a_channel_was_turned_to() {
        let without_alpha = written(&[(4, 1 << 3), (60, 0)]);
        let of_six_bits = written(&[(5, 1 << 4), (3, 0), (30, 0), (6, 63), (6, 32)]);
        let turned_to_green = written(&[
            (5, 1 << 4),
            (2, 2),
            (1, 0),
            (10, 0),
            (5, 31),
            (5, 16),
            (10, 0),
            (12, 0),
        ]);
        let of_eight_bits = written(&[(6, 1 << 5), (2, 0), (42, 0), (8, 200), (8, 77)]);
        let of_two_parts = written(&[
            (8, 1 << 7),
            (6, 0),
            (60, 0),
            (5, 31),
            (5, 31),
            (5, 16),
            (5, 31),
            (4, 0b1011),
        ]);

        assert_eq!(least_alpha(&without_alpha), 255);
        assert_eq!(least_alpha(&of_six_bits), 130);
        assert_eq!(least_alpha(&turned_to_green), 132);
        assert_eq!(least_alpha(&of_eight_bits), 77);
        assert_eq!(least_alpha(&of_two_parts), 130);
        assert_eq!(least_alpha(&[0; BYTES]), 0);
    }

    fn channel_of(block: &[u8]) -> [u8; PIXELS] {
        let (most, least) = (u32::from(block[0]), u32::from(block[1]));
        let mut bytes = [0; 8];

        bytes[..6].copy_from_slice(&block[2..8]);

        let bits = u64::from_le_bytes(bytes);
        let mut values = [0; PIXELS];

        assert!(most >= least);

        for (pixel, value) in values.iter_mut().enumerate() {
            *value = match (bits >> (pixel * 3) & 7) as u32 {
                0 => most as u8,
                1 => least as u8,
                index => (((8 - index) * most + (index - 1) * least) as f32 / 7.0).round() as u8,
            };
        }

        values
    }

    fn worst(a: &[[u8; 4]; PIXELS], b: &[[u8; 4]; PIXELS]) -> u8 {
        a.iter()
            .flatten()
            .zip(b.iter().flatten())
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn one_colour_comes_back_as_it_was() {
        for colour in [
            [0, 0, 0, 255],
            [255, 255, 255, 255],
            [13, 200, 97, 255],
            [1, 2, 3, 4],
        ] {
            let block = [colour; PIXELS];

            assert!(
                worst(&unpacked(four_channels(&block)), &block) <= 1,
                "{colour:?}"
            );
        }
    }

    #[test]
    fn a_ramp_between_two_colours_is_kept_closely_and_stays_opaque() {
        let mut block = [[0; 4]; PIXELS];

        for (pixel, into) in block.iter_mut().enumerate() {
            let across = pixel as u8;

            *into = [200 - across * 9, 30 + across * 6, 90 + across, 255];
        }

        let back = unpacked(four_channels(&block));

        assert!(worst(&back, &block) <= 3, "{back:?}");
        assert!(back.iter().all(|pixel| pixel[3] == 255));
    }

    #[test]
    fn a_hard_edge_keeps_both_its_sides() {
        let mut block = [[250, 10, 10, 255]; PIXELS];

        for pixel in block.iter_mut().skip(5) {
            *pixel = [10, 10, 250, 0];
        }

        assert!(worst(&unpacked(four_channels(&block)), &block) <= 1);
    }

    #[test]
    fn two_channels_are_kept_apart() {
        let mut block = [[0; 4]; PIXELS];

        for (pixel, into) in block.iter_mut().enumerate() {
            *into = [pixel as u8 * 14 + 20, 240 - (pixel as u8 % 3) * 70, 0, 0];
        }

        let bytes = two_channels(&block);
        let (first, second) = (channel_of(&bytes[..8]), channel_of(&bytes[8..]));

        for pixel in 0..PIXELS {
            assert!(first[pixel].abs_diff(block[pixel][0]) <= 15);
            assert!(second[pixel].abs_diff(block[pixel][1]) <= 10);
        }
    }
}
