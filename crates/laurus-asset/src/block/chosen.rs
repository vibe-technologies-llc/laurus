use std::array::from_fn;

use super::{
    ALPHA, CHANNELS, MOST, PIXELS,
    coded::Coded,
    guess::{Left, left_by_the_steps_of, share_left_by_indices},
    line::{Line, Stepping},
    modes::{
        KEPT_APART, Lowest, Mode, ONE_LINE, PARTITIONS, THREE_PARTS, THREE_PARTS_IN_FINE_STEPS,
        TWO_PARTS, TWO_PARTS_IN_FINE_STEPS, TWO_PARTS_WITH_ALPHA, holds, pixels_of,
    },
    spread::{Lanes, spread_of, summed},
};

const TRIES: usize = 4;
const UNSEEN: f32 = 64.0;

#[derive(Clone, Copy)]
struct Try {
    mode: &'static Mode,
    partition: usize,
    turn: usize,
    set_of_colour: usize,
    guess: f32,
}

struct Tries([Option<Try>; TRIES]);

struct Block {
    pixels: [Lanes; CHANNELS],
    away: [Lanes; CHANNELS],
    opaque: bool,
}

const fn stepping_of(mode: &Mode) -> Stepping {
    Stepping {
        bits: mode.colour_bits,
        lowest: mode.lowest,
        index_bits: mode.index_bits[0],
    }
}

const fn turned_to(turn: usize, channel: usize) -> usize {
    match (turn, channel) {
        (0, _) => channel,
        (_, ALPHA) => turn - 1,
        _ if channel == turn - 1 => ALPHA,
        _ => channel,
    }
}

impl Tries {
    const fn none() -> Self {
        Self([None; TRIES])
    }

    fn worst(&self) -> f32 {
        self.0[TRIES - 1].map_or(f32::MAX, |tried| tried.guess)
    }

    fn add(&mut self, tried: Try) {
        if tried.guess >= self.worst() {
            return;
        }

        let at = self
            .0
            .iter()
            .position(|held| held.is_none_or(|held| held.guess > tried.guess))
            .unwrap_or(TRIES - 1);

        self.0[at..].rotate_right(1);
        self.0[at] = Some(tried);
    }

    fn add_parts(&mut self, mode: &'static Mode, left: &Left<PARTITIONS>) {
        let of_steps = left_by_the_steps_of(mode);
        let guesses = left.in_steps_of(mode.index_bits[0]);

        for (partition, guess) in guesses[..1 << mode.partition_bits].iter().enumerate() {
            self.add(Try {
                mode,
                partition,
                turn: 0,
                set_of_colour: 0,
                guess: guess + of_steps,
            });
        }
    }
}

impl Block {
    fn of(pixels: &[[u8; CHANNELS]; PIXELS]) -> Self {
        let pixels: [Lanes; CHANNELS] =
            from_fn(|channel| from_fn(|pixel| f32::from(pixels[pixel][channel])));
        let away = pixels.map(|lanes| {
            let mean = summed(&lanes) / PIXELS as f32;

            lanes.map(|value| value - mean)
        });

        Self {
            opaque: pixels[ALPHA].iter().all(|alpha| *alpha >= MOST),
            pixels,
            away,
        }
    }

    fn in_one_line(&self) -> Coded {
        let line = Line::through(
            &self.pixels,
            &[1.0; PIXELS],
            Stepping {
                lowest: if self.opaque {
                    Lowest::SetInBoth
                } else {
                    ONE_LINE.lowest
                },
                ..stepping_of(&ONE_LINE)
            },
        );
        let mut coded = Coded::blank(&ONE_LINE);

        coded.steps[0] = line.ends.map(|end| end.steps);
        coded.lowest[0] = line.ends.map(|end| end.lowest);
        coded.indices[0] = line.indices;
        coded.error = line.error;

        coded
    }

    fn in_parts<const C: usize>(&self, tried: &Try, under: f32) -> Option<Coded> {
        let parts = tried.mode.parts;
        let pixels: [Lanes; C] = from_fn(|channel| self.pixels[channel]);
        let mut coded = Coded {
            partition: tried.partition,
            ..Coded::blank(tried.mode)
        };

        for part in 0..parts {
            let own = pixels_of(parts, tried.partition, part);
            let members = from_fn(|pixel| f32::from(u8::from(holds(own, pixel))));
            let line = Line::through(&pixels, &members, stepping_of(tried.mode));

            for (into, end) in coded.steps[part].iter_mut().zip(&line.ends) {
                into[..C].copy_from_slice(&end.steps);
            }

            for pixel in (0..PIXELS).filter(|pixel| holds(own, *pixel)) {
                coded.indices[0][pixel] = line.indices[pixel];
            }

            coded.lowest[part] = line.ends.map(|end| end.lowest);
            coded.error += line.error;

            if coded.error >= under {
                return None;
            }
        }

        Some(coded)
    }

    fn with_one_channel_apart(&self, tried: &Try, under: f32) -> Option<Coded> {
        let [set_of_colour, set_of_alpha] = [tried.set_of_colour, 1 - tried.set_of_colour];
        let pixels = from_fn(|channel| self.pixels[turned_to(tried.turn, channel)]);
        let [red, green, blue, alone] = pixels;
        let members = [1.0; PIXELS];

        let colour = Line::through(
            &[red, green, blue],
            &members,
            Stepping {
                index_bits: tried.mode.index_bits[set_of_colour],
                ..stepping_of(tried.mode)
            },
        );

        if colour.error >= under {
            return None;
        }

        let alone = Line::through(
            &[alone],
            &members,
            Stepping {
                bits: tried.mode.alpha_bits,
                index_bits: tried.mode.index_bits[set_of_alpha],
                ..stepping_of(tried.mode)
            },
        );
        let mut coded = Coded {
            turn: tried.turn,
            set_of_colour,
            error: colour.error + alone.error,
            ..Coded::blank(tried.mode)
        };

        coded.steps[0] = [0, 1].map(|end| {
            let [red, green, blue] = colour.ends[end].steps;
            let [alone] = alone.ends[end].steps;

            [red, green, blue, alone]
        });
        coded.indices[set_of_colour] = colour.indices;
        coded.indices[set_of_alpha] = alone.indices;

        (coded.error < under).then_some(coded)
    }

    fn add_one_channel_apart(&self, tries: &mut Tries) {
        let spread = spread_of(&self.away);
        let colours = from_fn(|down| {
            from_fn(|across| {
                from_fn(|turn| spread[turned_to(turn, down)][turned_to(turn, across)][0])
            })
        });
        let left: Left<CHANNELS> = Left::by_a_line_through::<{ CHANNELS - 1 }>(&colours);

        for set_of_colour in [0, 1] {
            let of_colours = left.in_steps_of(KEPT_APART.index_bits[set_of_colour]);
            let of_alone = share_left_by_indices(KEPT_APART.index_bits[1 - set_of_colour]);

            for (turn, of_colours) in of_colours
                .into_iter()
                .enumerate()
                .skip(usize::from(self.opaque))
            {
                let alone = turned_to(turn, ALPHA);

                tries.add(Try {
                    mode: &KEPT_APART,
                    partition: 0,
                    turn,
                    set_of_colour,
                    guess: of_colours
                        + spread[alone][alone][0] * of_alone
                        + left_by_the_steps_of(&KEPT_APART),
                });
            }
        }
    }

    fn colours_away(&self) -> [Lanes; CHANNELS - 1] {
        let [red, green, blue, _] = self.away;

        [red, green, blue]
    }

    fn better_of(&self, best: Coded, tries: &Tries) -> Coded {
        let mut best = best;

        for tried in tries.0.iter().flatten() {
            let coded = if tried.mode.keeps_one_channel_apart() {
                self.with_one_channel_apart(tried, best.error)
            } else if tried.mode.alpha_bits > 0 {
                self.in_parts::<CHANNELS>(tried, best.error)
            } else {
                self.in_parts::<{ CHANNELS - 1 }>(tried, best.error)
            };

            best = coded.unwrap_or(best);
        }

        best
    }

    fn coded(&self) -> Coded {
        let mut best = self.in_one_line();

        if best.error <= UNSEEN {
            return best;
        }

        let mut tries = Tries::none();

        self.add_one_channel_apart(&mut tries);

        if self.opaque {
            let left = Left::by_lines_through_parts(&self.colours_away(), 2);

            tries.add_parts(&TWO_PARTS, &left);
            tries.add_parts(&TWO_PARTS_IN_FINE_STEPS, &left);
        } else {
            tries.add_parts(
                &TWO_PARTS_WITH_ALPHA,
                &Left::by_lines_through_parts(&self.away, 2),
            );
        }

        best = self.better_of(best, &tries);

        if best.error <= UNSEEN || !self.opaque {
            return best;
        }

        let left = Left::by_lines_through_parts(&self.colours_away(), 3);
        let mut tries = Tries::none();

        tries.add_parts(&THREE_PARTS, &left);
        tries.add_parts(&THREE_PARTS_IN_FINE_STEPS, &left);

        self.better_of(best, &tries)
    }
}

pub fn chosen_for(pixels: &[[u8; CHANNELS]; PIXELS]) -> Coded {
    Block::of(pixels).coded()
}
