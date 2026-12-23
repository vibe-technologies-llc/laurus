use std::array::from_fn;

use super::{
    MOST, PIXELS,
    modes::{Lowest, weights},
    spread::{Lanes, all_of, drawn_to_its_axis, multiplied, spread_of, summed},
};

const SQUARINGS: usize = 4;
const REFINEMENTS: usize = 2;
const LEAST_DETERMINANT: f32 = 1e-3;

#[derive(Clone, Copy, Debug)]
pub struct Stepping {
    pub bits: u32,
    pub lowest: Lowest,
    pub index_bits: u32,
}

pub trait Steps<const C: usize>: Copy {
    type End: Copy;

    const MOST: f32;

    fn index_bits(self) -> u32;

    fn stepped(self, ends: &[[f32; C]; 2]) -> [Self::End; 2];

    fn shown(end: &Self::End) -> [i32; C];
}

#[derive(Clone, Copy, Debug)]
pub struct Line<E> {
    pub ends: [E; 2],
    pub indices: [u8; PIXELS],
    pub error: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct End<const C: usize> {
    pub steps: [u8; C],
    pub lowest: u8,
    shown: [i32; C],
    off: f32,
}

pub struct Subject<'a, const C: usize> {
    pixels: &'a [Lanes; C],
    members: &'a Lanes,
    mean: [f32; C],
    away: [Lanes; C],
}

struct Laid<E> {
    line: Line<E>,
    shares: Lanes,
}

const fn widened(value: u32, bits: u32) -> u32 {
    (value << (8 - bits)) | (value >> (2 * bits - 8))
}

impl Stepping {
    fn nearest<const C: usize>(self, end: &[f32; C], lowest: u8) -> End<C> {
        let carried = self.lowest.bits_of_an_end();
        let bits = self.bits + carried;
        let scale = ((1 << bits) - 1) as f32 / MOST;
        let of_a_step = 1.0 / (1 << carried) as f32;
        let highest = ((1 << self.bits) - 1) as f32;
        let mut nearest = End {
            steps: [0; C],
            lowest,
            shown: [0; C],
            off: 0.0,
        };

        for channel in 0..C {
            let step = ((end[channel] * scale - f32::from(lowest)) * of_a_step + 0.5)
                .clamp(0.0, highest) as u32;
            let shown = widened((step << carried) | u32::from(lowest), bits);
            let off = end[channel] - shown as f32;

            nearest.steps[channel] = step as u8;
            nearest.shown[channel] = shown as i32;
            nearest.off += off * off;
        }

        nearest
    }
}

impl<const C: usize> Steps<C> for Stepping {
    type End = End<C>;

    const MOST: f32 = MOST;

    fn index_bits(self) -> u32 {
        self.index_bits
    }

    fn shown(end: &End<C>) -> [i32; C] {
        end.shown
    }

    fn stepped(self, ends: &[[f32; C]; 2]) -> [End<C>; 2] {
        let with = |lowest| [0, 1].map(|end| self.nearest(&ends[end], lowest));

        match self.lowest {
            Lowest::Absent => with(0),
            Lowest::SetInBoth => with(1),

            Lowest::OfEachEnd => {
                let (clear, set) = (with(0), with(1));

                [0, 1].map(|end| {
                    if set[end].off <= clear[end].off {
                        set[end]
                    } else {
                        clear[end]
                    }
                })
            }

            Lowest::OfBothEnds => {
                let (clear, set) = (with(0), with(1));

                if set[0].off + set[1].off <= clear[0].off + clear[1].off {
                    set
                } else {
                    clear
                }
            }
        }
    }
}

impl<'a, const C: usize> Subject<'a, C> {
    pub fn of(pixels: &'a [Lanes; C], members: &'a Lanes) -> Self {
        let count = summed(members);
        let mean = from_fn(|channel| summed(&multiplied(&pixels[channel], members)) / count);
        let away = from_fn(|channel| {
            from_fn(|pixel| (pixels[channel][pixel] - mean[channel]) * members[pixel])
        });

        Self {
            pixels,
            members,
            mean,
            away,
        }
    }

    fn laid_between<S: Steps<C>>(&self, ends: &[[f32; C]; 2], stepping: S) -> Laid<S::End> {
        let ends = stepping.stepped(ends);
        let [first, second] = ends.each_ref().map(S::shown);
        let mut nearest = [f32::MAX; PIXELS];
        let mut indices = [0_u32; PIXELS];
        let mut shares = [0.0_f32; PIXELS];

        for (index, weight) in (0..).zip(weights(stepping.index_bits())) {
            let share = *weight as f32 / 64.0;
            let mut off = [0.0_f32; PIXELS];

            for channel in 0..C {
                let shown =
                    (((64 - weight) * first[channel] + weight * second[channel] + 32) >> 6) as f32;

                for pixel in 0..PIXELS {
                    let away = self.pixels[channel][pixel] - shown;

                    off[pixel] += away * away;
                }
            }

            for pixel in 0..PIXELS {
                let is_nearer = off[pixel] < nearest[pixel];

                nearest[pixel] = if is_nearer {
                    off[pixel]
                } else {
                    nearest[pixel]
                };
                indices[pixel] = if is_nearer { index } else { indices[pixel] };
                shares[pixel] = if is_nearer { share } else { shares[pixel] };
            }
        }

        Laid {
            line: Line {
                ends,
                indices: indices.map(|index| index as u8),
                error: summed(&multiplied(&nearest, self.members)),
            },
            shares,
        }
    }

    pub fn farthest_along_its_axis(&self, highest: f32) -> [[f32; C]; 2] {
        let spread = spread_of(&self.away);

        if all_of(&spread)[0] <= f32::EPSILON {
            return [self.mean; 2];
        }

        let drawn = drawn_to_its_axis(&spread, SQUARINGS);
        let strongest = (1..C).fold(0, |strongest, channel| {
            if drawn[channel][channel] > drawn[strongest][strongest] {
                channel
            } else {
                strongest
            }
        });

        let axis = drawn[strongest].map(|[part]| part);
        let length = axis.iter().map(|part| part * part).sum::<f32>();
        let mut along = [0.0_f32; PIXELS];

        for channel in 0..C {
            for pixel in 0..PIXELS {
                along[pixel] += self.away[channel][pixel] * axis[channel];
            }
        }

        let least = along.iter().copied().fold(0.0, f32::min) / length;
        let most = along.iter().copied().fold(0.0, f32::max) / length;

        [least, most].map(|along| {
            from_fn(|channel| (self.mean[channel] + axis[channel] * along).clamp(0.0, highest))
        })
    }

    fn ends_for(&self, shares: &Lanes, highest: f32) -> Option<[[f32; C]; 2]> {
        let second = multiplied(shares, self.members);
        let first = from_fn(|pixel| self.members[pixel] - second[pixel]);

        let squares = [(&first, &first), (&first, &second), (&second, &second)]
            .map(|(a, b)| summed(&multiplied(a, b)));
        let determinant = squares[0] * squares[2] - squares[1] * squares[1];

        (determinant > LEAST_DETERMINANT).then(|| {
            let sums: [[f32; 2]; C] = from_fn(|channel| {
                [&first, &second].map(|share| summed(&multiplied(share, &self.away[channel])))
            });
            let at = |channel: usize, off: f32| {
                (self.mean[channel] + off / determinant).clamp(0.0, highest)
            };

            [
                from_fn(|channel| {
                    let [first, second] = sums[channel];

                    at(channel, first * squares[2] - second * squares[1])
                }),
                from_fn(|channel| {
                    let [first, second] = sums[channel];

                    at(channel, second * squares[0] - first * squares[1])
                }),
            ]
        })
    }

    pub fn fitted<S: Steps<C>>(&self, ends: &[[f32; C]; 2], stepping: S) -> Line<S::End> {
        let mut best = self.laid_between(ends, stepping);

        for _ in 0..REFINEMENTS {
            if best.line.error <= 0.0 {
                break;
            }

            let Some(ends) = self.ends_for(&best.shares, S::MOST) else {
                break;
            };
            let refined = self.laid_between(&ends, stepping);

            if refined.line.error >= best.line.error {
                break;
            }

            best = refined;
        }

        best.line
    }
}

impl<const C: usize> Line<End<C>> {
    pub fn through(pixels: &[Lanes; C], members: &Lanes, stepping: Stepping) -> Self {
        let subject = Subject::of(pixels, members);

        subject.fitted(&subject.farthest_along_its_axis(MOST), stepping)
    }
}
