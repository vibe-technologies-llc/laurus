use std::mem::swap;

use super::{
    ALPHA, BYTES, CHANNELS, PIXELS,
    modes::{Lowest, MOST_PARTS, Mode, anchor_of, holds, pixels_of},
};

#[derive(Clone, Copy)]
pub struct Coded {
    pub mode: &'static Mode,
    pub partition: usize,
    pub turn: usize,
    pub set_of_colour: usize,
    pub steps: [[[u8; CHANNELS]; 2]; MOST_PARTS],
    pub lowest: [[u8; 2]; MOST_PARTS],
    pub indices: [[u8; PIXELS]; 2],
    pub error: f32,
}

#[derive(Default)]
struct Bits {
    all: u128,
    at: u32,
}

impl Bits {
    fn put(&mut self, value: u8, count: u32) {
        self.all |= u128::from(value) << self.at;
        self.at += count;
    }
}

impl Coded {
    pub const fn blank(mode: &'static Mode) -> Self {
        Self {
            mode,
            partition: 0,
            turn: 0,
            set_of_colour: 0,
            steps: [[[0; CHANNELS]; 2]; MOST_PARTS],
            lowest: [[0; 2]; MOST_PARTS],
            indices: [[0; PIXELS]; 2],
            error: 0.0,
        }
    }

    fn channel_follows(&self, channel: usize, set: usize) -> bool {
        !self.mode.keeps_one_channel_apart() || (channel == ALPHA) == (set != self.set_of_colour)
    }

    fn turned_over(&mut self, part: usize, set: usize) {
        let pixels = pixels_of(self.mode.parts, self.partition, part);
        let last = (1 << self.mode.index_bits[set]) - 1;

        for pixel in (0..PIXELS).filter(|pixel| holds(pixels, *pixel)) {
            self.indices[set][pixel] = last - self.indices[set][pixel];
        }

        for channel in 0..CHANNELS {
            if self.channel_follows(channel, set) {
                let [first, second] = &mut self.steps[part];

                swap(&mut first[channel], &mut second[channel]);
            }
        }

        self.lowest[part].swap(0, 1);
    }

    fn with_every_anchor_in_the_first_half(mut self) -> Self {
        for part in 0..self.mode.parts {
            let anchor = anchor_of(self.mode.parts, self.partition, part);

            for set in 0..self.mode.sets_of_indices() {
                if self.indices[set][anchor] >> (self.mode.index_bits[set] - 1) == 1 {
                    self.turned_over(part, set);
                }
            }
        }

        self
    }

    pub fn written(self) -> [u8; BYTES] {
        let coded = self.with_every_anchor_in_the_first_half();
        let mode = coded.mode;
        let mut bits = Bits::default();

        bits.put(1 << mode.number, mode.number + 1);
        bits.put(coded.partition as u8, mode.partition_bits);
        bits.put(coded.turn as u8, mode.turn_bits);
        bits.put(coded.set_of_colour as u8, mode.choice_bits);

        for channel in 0..CHANNELS {
            for end in coded.steps[..mode.parts].as_flattened() {
                bits.put(end[channel], mode.bits_of(channel));
            }
        }

        for lowest in &coded.lowest[..mode.parts] {
            match mode.lowest {
                Lowest::Absent => {}
                Lowest::OfBothEnds => bits.put(lowest[0], 1),

                Lowest::OfEachEnd | Lowest::SetInBoth => {
                    bits.put(lowest[0], 1);
                    bits.put(lowest[1], 1);
                }
            }
        }

        let anchors = (0..mode.parts).fold(0_u16, |anchors, part| {
            anchors | 1 << anchor_of(mode.parts, coded.partition, part)
        });

        for set in 0..mode.sets_of_indices() {
            for (pixel, index) in coded.indices[set].into_iter().enumerate() {
                bits.put(
                    index,
                    mode.index_bits[set] - u32::from(holds(anchors, pixel)),
                );
            }
        }

        bits.all.to_le_bytes()
    }
}
