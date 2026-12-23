pub mod modes;

use std::array::from_fn;

use half::f16;

use self::modes::{
    BITS_OF_A_PARTITION, MOST_ENDS, Mode, ONE_PART_FINEST_FIRST, PARTITIONS, TWO_PARTS_FINEST_FIRST,
};
use super::{
    BYTES, PIXELS,
    guess::Left,
    line::{Line, Steps, Subject},
    modes::{anchor_of, holds, pixels_of},
    spread::{Lanes, summed},
};

const CHANNELS: usize = 3;
const MOST: f32 = 65_535.0;
pub(super) const BRIGHTEST: f32 = 65_504.0;
pub(super) const TIMES_AS_FINE_AS_A_HALF: f32 = 64.0 / 31.0;
const TRIES: usize = 2;
const UNSEEN: f32 = 4800.0;

#[derive(Clone, Copy, Debug)]
struct End {
    steps: [i32; CHANNELS],
    shown: [i32; CHANNELS],
}

#[derive(Clone, Copy)]
struct Stepping {
    bits: u32,
    index_bits: u32,
    farthest: [i32; CHANNELS],
    from: Option<[i32; CHANNELS]>,
}

#[derive(Clone, Copy)]
pub struct Coded {
    mode: &'static Mode,
    partition: usize,
    ends: [[i32; CHANNELS]; MOST_ENDS],
    indices: [u8; PIXELS],
    pub error: f32,
}

struct Block {
    pixels: [Lanes; CHANNELS],
}

const fn widened(step: i32, bits: u32) -> i32 {
    let last = (1 << bits) - 1;

    if bits > 15 || step == 0 {
        step
    } else if step == last {
        MOST as i32
    } else {
        ((step << 15) + 0x4000) >> (bits - 1)
    }
}

impl Stepping {
    const fn of(mode: &Mode, farthest: [i32; CHANNELS], from: Option<[i32; CHANNELS]>) -> Self {
        Self {
            bits: mode.bits,
            index_bits: mode.index_bits,
            farthest,
            from,
        }
    }

    fn step_nearest(self, part: f32) -> i32 {
        let last = (1 << self.bits) - 1;
        let step = part * (1 << self.bits) as f32 / (MOST + 1.0);

        (step as i32).clamp(0, last)
    }

    fn nearest(self, end: &[f32; CHANNELS], from: Option<[i32; CHANNELS]>) -> End {
        let steps = from_fn(|channel| {
            let step = self.step_nearest(end[channel]);

            from.map_or(step, |from| {
                let farthest = self.farthest[channel];

                step.clamp(
                    from[channel].saturating_sub(farthest),
                    from[channel].saturating_add(farthest),
                )
            })
        });

        End {
            steps,
            shown: steps.map(|step| widened(step, self.bits)),
        }
    }

    fn reaches(self, from: &[f32; CHANNELS], end: &[f32; CHANNELS]) -> bool {
        (0..CHANNELS).all(|channel| {
            let apart = self
                .step_nearest(end[channel])
                .abs_diff(self.step_nearest(from[channel]));

            apart <= self.farthest[channel].unsigned_abs()
        })
    }
}

impl Steps<CHANNELS> for Stepping {
    type End = End;

    const MOST: f32 = MOST;

    fn index_bits(self) -> u32 {
        self.index_bits
    }

    fn stepped(self, ends: &[[f32; CHANNELS]; 2]) -> [End; 2] {
        let first = self.nearest(&ends[0], self.from);
        let second = self.nearest(&ends[1], self.from.or(Some(first.steps)));

        [first, second]
    }

    fn shown(end: &End) -> [i32; CHANNELS] {
        end.shown
    }
}

fn finest_that_reaches(
    modes: &'static [Mode],
    from: &[f32; CHANNELS],
    ends: &[[f32; CHANNELS]],
) -> &'static Mode {
    let last = &modes[modes.len() - 1];

    modes
        .iter()
        .find(|mode| {
            let stepping = Stepping::of(mode, mode.farthest_from_the_first(), None);

            ends.iter().all(|end| stepping.reaches(from, end))
        })
        .unwrap_or(last)
}

fn with_its_anchor_in_the_first_half(
    mut line: Line<End>,
    pixels: u16,
    anchor: usize,
    index_bits: u32,
) -> Line<End> {
    if line.indices[anchor] >> (index_bits - 1) == 1 {
        let last = (1 << index_bits) - 1;

        line.ends.swap(0, 1);

        for pixel in (0..PIXELS).filter(|pixel| holds(pixels, *pixel)) {
            line.indices[pixel] = last - line.indices[pixel];
        }
    }

    line
}

impl Block {
    fn of(texels: &[[f32; CHANNELS]; PIXELS]) -> Self {
        Self {
            pixels: from_fn(|channel| {
                from_fn(|pixel| {
                    let half = f16::from_f32(texels[pixel][channel].clamp(0.0, BRIGHTEST));

                    (f32::from(half.to_bits()) + 0.5) * TIMES_AS_FINE_AS_A_HALF
                })
            }),
        }
    }

    fn in_one_part(&self) -> Coded {
        let subject = Subject::of(&self.pixels, &[1.0; PIXELS]);
        let ends = subject.farthest_along_its_axis(MOST);

        let mode = finest_that_reaches(&ONE_PART_FINEST_FIRST, &ends[0], &ends[1..]);
        let stepping = Stepping::of(mode, mode.farthest_from_the_first(), None);

        let line = with_its_anchor_in_the_first_half(
            subject.fitted(&ends, stepping),
            u16::MAX,
            anchor_of(1, 0, 0),
            mode.index_bits,
        );
        let [first, second] = line.ends.map(|end| end.steps);

        Coded {
            mode,
            partition: 0,
            ends: [first, second, [0; CHANNELS], [0; CHANNELS]],
            indices: line.indices,
            error: line.error,
        }
    }

    fn is_nearer_the_second(&self, pixel: usize, ends: &[[f32; CHANNELS]; 2]) -> bool {
        let off = |end: &[f32; CHANNELS]| -> f32 {
            (0..CHANNELS)
                .map(|channel| (self.pixels[channel][pixel] - end[channel]).powi(2))
                .sum()
        };

        off(&ends[1]) < off(&ends[0])
    }

    fn in_two_parts(&self, partition: usize, under: f32) -> Option<Coded> {
        let own = [0, 1].map(|part| pixels_of(2, partition, part));
        let anchors = [0, 1].map(|part| anchor_of(2, partition, part));
        let members =
            own.map(|own| from_fn(|pixel| f32::from(u8::from(holds(own, pixel)))) as Lanes);
        let subjects = members
            .each_ref()
            .map(|members| Subject::of(&self.pixels, members));

        let [first, second] = [0, 1].map(|part| {
            let mut ends = subjects[part].farthest_along_its_axis(MOST);

            if self.is_nearer_the_second(anchors[part], &ends) {
                ends.swap(0, 1);
            }

            ends
        });

        let mode = finest_that_reaches(
            &TWO_PARTS_FINEST_FIRST,
            &first[0],
            &[first[1], second[0], second[1]],
        );
        let farthest = mode.farthest_from_the_first();

        let fitted = |part: usize, ends, from| {
            with_its_anchor_in_the_first_half(
                subjects[part].fitted(ends, Stepping::of(mode, farthest, from)),
                own[part],
                anchors[part],
                mode.index_bits,
            )
        };

        let first = fitted(0, &first, None);

        if first.error >= under {
            return None;
        }

        let second = fitted(1, &second, Some(first.ends[0].steps));
        let error = first.error + second.error;

        (error < under).then(|| Coded {
            mode,
            partition,
            ends: [
                first.ends[0].steps,
                first.ends[1].steps,
                second.ends[0].steps,
                second.ends[1].steps,
            ],
            indices: from_fn(|pixel| {
                if holds(own[1], pixel) {
                    second.indices[pixel]
                } else {
                    first.indices[pixel]
                }
            }),
            error,
        })
    }

    fn partitions_worth_a_try(&self) -> [usize; TRIES] {
        let away = self.pixels.map(|lanes| {
            let mean = summed(&lanes) / PIXELS as f32;

            lanes.map(|value| value - mean)
        });
        let left = Left::by_lines_through_parts(&away, 2)
            .in_steps_of(TWO_PARTS_FINEST_FIRST[0].index_bits);
        let mut tries = [0; TRIES];
        let mut guesses = [f32::MAX; TRIES];

        for (partition, guess) in left[..PARTITIONS].iter().enumerate() {
            if let Some(at) = guesses.iter().position(|held| guess < held) {
                guesses[at..].rotate_right(1);
                tries[at..].rotate_right(1);
                guesses[at] = *guess;
                tries[at] = partition;
            }
        }

        tries
    }

    fn coded(&self) -> Coded {
        let mut best = self.in_one_part();

        if best.error <= UNSEEN {
            return best;
        }

        for partition in self.partitions_worth_a_try() {
            best = self.in_two_parts(partition, best.error).unwrap_or(best);
        }

        best
    }
}

impl Coded {
    fn ends_said(&self) -> [[u32; CHANNELS]; MOST_ENDS] {
        let mode = self.mode;
        let from = self.ends[0];

        from_fn(|end| {
            from_fn(|channel| match mode.reach {
                Some(bits) if end > 0 => {
                    let apart = self.ends[end][channel] - from[channel];

                    apart as u32 & ((1 << bits[channel]) - 1)
                }

                _ => self.ends[end][channel] as u32,
            })
        })
    }

    pub fn written(&self) -> [u8; BYTES] {
        let mode = self.mode;
        let (ends, count) = mode.ends_written(&self.ends_said());

        let mut bits = u128::from(mode.number) | ends << mode.number_bits;
        let mut at = mode.number_bits + count;

        if mode.parts > 1 {
            bits |= (self.partition as u128) << at;
            at += BITS_OF_A_PARTITION;
        }

        let anchors = (0..mode.parts).fold(0_u16, |anchors, part| {
            anchors | 1 << anchor_of(mode.parts, self.partition, part)
        });

        for (pixel, index) in self.indices.into_iter().enumerate() {
            bits |= u128::from(index) << at;
            at += mode.index_bits - u32::from(holds(anchors, pixel));
        }

        bits.to_le_bytes()
    }
}

pub fn chosen_for(texels: &[[f32; CHANNELS]; PIXELS]) -> Coded {
    Block::of(texels).coded()
}

pub fn of_light(texels: &[[f32; CHANNELS]; PIXELS]) -> [u8; BYTES] {
    chosen_for(texels).written()
}
