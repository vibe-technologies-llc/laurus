use super::ALPHA;

pub const PARTITIONS: usize = 64;
pub const MOST_PARTS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lowest {
    Absent,
    OfEachEnd,
    OfBothEnds,
    SetInBoth,
}

impl Lowest {
    pub const fn bits_of_an_end(self) -> u32 {
        match self {
            Self::Absent => 0,
            Self::OfEachEnd | Self::OfBothEnds | Self::SetInBoth => 1,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Mode {
    pub number: u32,
    pub parts: usize,
    pub partition_bits: u32,
    pub turn_bits: u32,
    pub choice_bits: u32,
    pub colour_bits: u32,
    pub alpha_bits: u32,
    pub lowest: Lowest,
    pub index_bits: [u32; 2],
}

impl Mode {
    pub const fn keeps_one_channel_apart(&self) -> bool {
        self.index_bits[1] > 0
    }

    pub const fn sets_of_indices(&self) -> usize {
        if self.keeps_one_channel_apart() { 2 } else { 1 }
    }

    pub const fn bits_of(&self, channel: usize) -> u32 {
        if channel == ALPHA {
            self.alpha_bits
        } else {
            self.colour_bits
        }
    }
}

const PLAIN: Mode = Mode {
    number: 0,
    parts: 1,
    partition_bits: 0,
    turn_bits: 0,
    choice_bits: 0,
    colour_bits: 0,
    alpha_bits: 0,
    lowest: Lowest::Absent,
    index_bits: [0; 2],
};

pub static THREE_PARTS: Mode = Mode {
    number: 0,
    parts: 3,
    partition_bits: 4,
    colour_bits: 4,
    lowest: Lowest::OfEachEnd,
    index_bits: [3, 0],
    ..PLAIN
};

pub static TWO_PARTS: Mode = Mode {
    number: 1,
    parts: 2,
    partition_bits: 6,
    colour_bits: 6,
    lowest: Lowest::OfBothEnds,
    index_bits: [3, 0],
    ..PLAIN
};

pub static THREE_PARTS_IN_FINE_STEPS: Mode = Mode {
    number: 2,
    parts: 3,
    partition_bits: 6,
    colour_bits: 5,
    index_bits: [2, 0],
    ..PLAIN
};

pub static TWO_PARTS_IN_FINE_STEPS: Mode = Mode {
    number: 3,
    parts: 2,
    partition_bits: 6,
    colour_bits: 7,
    lowest: Lowest::OfEachEnd,
    index_bits: [2, 0],
    ..PLAIN
};

pub static KEPT_APART: Mode = Mode {
    number: 4,
    turn_bits: 2,
    choice_bits: 1,
    colour_bits: 5,
    alpha_bits: 6,
    index_bits: [2, 3],
    ..PLAIN
};

pub static ONE_LINE: Mode = Mode {
    number: 6,
    colour_bits: 7,
    alpha_bits: 7,
    lowest: Lowest::OfEachEnd,
    index_bits: [4, 0],
    ..PLAIN
};

pub static TWO_PARTS_WITH_ALPHA: Mode = Mode {
    number: 7,
    parts: 2,
    partition_bits: 6,
    colour_bits: 5,
    alpha_bits: 5,
    lowest: Lowest::OfEachEnd,
    index_bits: [2, 0],
    ..PLAIN
};

pub const fn weights(index_bits: u32) -> &'static [i32] {
    match index_bits {
        2 => &[0, 21, 43, 64],
        3 => &[0, 9, 18, 27, 37, 46, 55, 64],
        _ => &[0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64],
    }
}

const SECOND_OF_TWO: [u16; PARTITIONS] = [
    0xcccc, 0x8888, 0xeeee, 0xecc8, 0xc880, 0xfeec, 0xfec8, 0xec80, 0xc800, 0xffec, 0xfe80, 0xe800,
    0xffe8, 0xff00, 0xfff0, 0xf000, 0xf710, 0x008e, 0x7100, 0x08ce, 0x008c, 0x7310, 0x3100, 0x8cce,
    0x088c, 0x3110, 0x6666, 0x366c, 0x17e8, 0x0ff0, 0x718e, 0x399c, 0xaaaa, 0xf0f0, 0x5a5a, 0x33cc,
    0x3c3c, 0x55aa, 0x9696, 0xa55a, 0x73ce, 0x13c8, 0x324c, 0x3bdc, 0x6996, 0xc33c, 0x9966, 0x0660,
    0x0272, 0x04e4, 0x4e40, 0x2720, 0xc936, 0x936c, 0x39c6, 0x639c, 0x9336, 0x9cc6, 0x817e, 0xe718,
    0xccf0, 0x0fcc, 0x7744, 0xee22,
];

const SECOND_OF_THREE: [u16; PARTITIONS] = [
    0x08cc, 0x8cc8, 0xcc80, 0xec00, 0x3300, 0x00cc, 0xff00, 0xcccc, 0x0f00, 0x0ff0, 0x00f0, 0x4444,
    0x6666, 0x2222, 0x136c, 0x008c, 0x36c8, 0x08ce, 0x3330, 0xf000, 0x00ee, 0x8888, 0x22c0, 0x4430,
    0x0c22, 0x0344, 0x6996, 0x9960, 0x0330, 0x0066, 0xc22c, 0x8c00, 0x1300, 0xc400, 0x004c, 0x2222,
    0x00f0, 0x2492, 0x2942, 0xc30c, 0xc03c, 0x00aa, 0xaa00, 0x3030, 0xc0c0, 0x9090, 0xa00a, 0xaaa0,
    0x0aaa, 0xe0e0, 0x7070, 0x6660, 0x0ee0, 0x0770, 0x0666, 0x6600, 0x0066, 0x0cc0, 0x0330, 0x6000,
    0x8080, 0x1010, 0x000a, 0x08ce,
];

const THIRD_OF_THREE: [u16; PARTITIONS] = [
    0xf600, 0x7300, 0x3310, 0x00ce, 0xcc00, 0xcc00, 0x00cc, 0x3300, 0xf000, 0xf000, 0xff00, 0x8888,
    0x8888, 0xcccc, 0xec80, 0x7310, 0xc800, 0x3100, 0xccc0, 0x0ccc, 0xee00, 0x7700, 0xcc00, 0x3300,
    0x00cc, 0xfc88, 0x0660, 0x6600, 0xc88c, 0xf900, 0x0cc0, 0x7310, 0xec80, 0x08ce, 0xec80, 0x4444,
    0x0f00, 0x4924, 0x4294, 0x0c30, 0x03c0, 0xff00, 0x5500, 0xcccc, 0x0c0c, 0x6666, 0x0ff0, 0x5550,
    0xf000, 0x0e0e, 0x8888, 0x9990, 0xe00e, 0x8888, 0xf000, 0x9900, 0xff00, 0xc00c, 0xcccc, 0x9000,
    0x0808, 0xeeee, 0xfff0, 0x7310,
];

const ANCHORS_OF_THE_SECOND_OF_TWO: [u8; PARTITIONS] = [
    15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 2, 8, 2, 2, 8, 8, 15, 2, 8,
    2, 2, 8, 8, 2, 2, 15, 15, 6, 8, 2, 8, 15, 15, 2, 8, 2, 2, 2, 15, 15, 6, 6, 2, 6, 8, 15, 15, 2,
    2, 15, 15, 15, 15, 15, 2, 2, 15,
];

const ANCHORS_OF_THE_SECOND_OF_THREE: [u8; PARTITIONS] = [
    3, 3, 15, 15, 8, 3, 15, 15, 8, 8, 6, 6, 6, 5, 3, 3, 3, 3, 8, 15, 3, 3, 6, 10, 5, 8, 8, 6, 8, 5,
    15, 15, 8, 15, 3, 5, 6, 10, 8, 15, 15, 3, 15, 5, 15, 15, 15, 15, 3, 15, 5, 5, 5, 8, 5, 10, 5,
    10, 8, 13, 15, 12, 3, 3,
];

const ANCHORS_OF_THE_THIRD_OF_THREE: [u8; PARTITIONS] = [
    15, 8, 8, 3, 15, 15, 3, 8, 15, 15, 15, 15, 15, 15, 15, 8, 15, 8, 15, 3, 15, 8, 15, 8, 3, 15, 6,
    10, 15, 15, 10, 8, 15, 3, 15, 10, 10, 8, 9, 10, 6, 15, 8, 15, 3, 6, 6, 8, 15, 3, 15, 15, 15,
    15, 15, 15, 15, 15, 15, 15, 3, 15, 15, 8,
];

pub const fn pixels_of(parts: usize, partition: usize, part: usize) -> u16 {
    let (second, third) = match parts {
        1 => (0, 0),
        2 => (SECOND_OF_TWO[partition], 0),
        _ => (SECOND_OF_THREE[partition], THIRD_OF_THREE[partition]),
    };

    match part {
        0 => !(second | third),
        1 => second,
        _ => third,
    }
}

pub const fn anchor_of(parts: usize, partition: usize, part: usize) -> usize {
    match (parts, part) {
        (_, 0) => 0,
        (2, _) => ANCHORS_OF_THE_SECOND_OF_TWO[partition] as usize,
        (_, 1) => ANCHORS_OF_THE_SECOND_OF_THREE[partition] as usize,
        _ => ANCHORS_OF_THE_THIRD_OF_THREE[partition] as usize,
    }
}

pub const fn holds(pixels: u16, pixel: usize) -> bool {
    pixels >> pixel & 1 == 1
}
