use super::CHANNELS;

pub const MOST_ENDS: usize = 4;
pub const BITS_OF_A_PARTITION: u32 = 5;
pub const PARTITIONS: usize = 1 << BITS_OF_A_PARTITION;

const MOST_BITS_OF_ENDS: usize = 75;

#[derive(Clone, Copy, Debug)]
struct Place {
    end: u8,
    channel: u8,
    bit: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct Laid {
    places: [Place; MOST_BITS_OF_ENDS],
    count: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Mode {
    pub number: u32,
    pub number_bits: u32,
    pub parts: usize,
    pub bits: u32,
    pub reach: Option<[u32; CHANNELS]>,
    pub index_bits: u32,
    laid: Laid,
}

const fn laid_as(written: &str) -> Laid {
    let bytes = written.as_bytes();
    let mut laid = Laid {
        places: [Place {
            end: 0,
            channel: 0,
            bit: 0,
        }; MOST_BITS_OF_ENDS],
        count: 0,
    };
    let mut at = 0;

    while at < bytes.len() {
        let channel = match bytes[at] {
            b'r' => 0,
            b'g' => 1,
            _ => 2,
        };
        let end = bytes[at + 1] - b'0';
        let mut said = [0_u8; 2];
        let mut ends = 0;

        at += 3;

        while bytes[at] != b']' {
            if bytes[at] == b':' {
                ends += 1;
            } else {
                said[ends] = said[ends] * 10 + bytes[at] - b'0';
            }

            at += 1;
        }

        at += 2;

        let last = said[0];
        let mut bit = said[ends];

        loop {
            laid.places[laid.count] = Place { end, channel, bit };
            laid.count += 1;

            if bit == last {
                break;
            }

            if bit < last {
                bit += 1;
            } else {
                bit -= 1;
            }
        }
    }

    laid
}

const fn in_two_parts(
    number: u32,
    number_bits: u32,
    bits: u32,
    reach: Option<[u32; CHANNELS]>,
    laid: &str,
) -> Mode {
    Mode {
        number,
        number_bits,
        parts: 2,
        bits,
        reach,
        index_bits: 3,
        laid: laid_as(laid),
    }
}

const fn in_one_part(number: u32, bits: u32, reach: Option<[u32; CHANNELS]>, laid: &str) -> Mode {
    Mode {
        number,
        number_bits: 5,
        parts: 1,
        bits,
        reach,
        index_bits: 4,
        laid: laid_as(laid),
    }
}

pub static ONE_PART_FINEST_FIRST: [Mode; 4] = [
    in_one_part(
        15,
        16,
        Some([4, 4, 4]),
        "r0[9:0],g0[9:0],b0[9:0],r1[3:0],r0[10:15],g1[3:0],g0[10:15],b1[3:0],b0[10:15]",
    ),
    in_one_part(
        11,
        12,
        Some([8, 8, 8]),
        "r0[9:0],g0[9:0],b0[9:0],r1[7:0],r0[10:11],g1[7:0],g0[10:11],b1[7:0],b0[10:11]",
    ),
    in_one_part(
        7,
        11,
        Some([9, 9, 9]),
        "r0[9:0],g0[9:0],b0[9:0],r1[8:0],r0[10],g1[8:0],g0[10],b1[8:0],b0[10]",
    ),
    in_one_part(
        3,
        10,
        None,
        "r0[9:0],g0[9:0],b0[9:0],r1[9:0],g1[9:0],b1[9:0]",
    ),
];

pub static TWO_PARTS_FINEST_FIRST: [Mode; 10] = [
    in_two_parts(
        2,
        5,
        11,
        Some([5, 4, 4]),
        "r0[9:0],g0[9:0],b0[9:0],r1[4:0],r0[10],g2[3:0],g1[3:0],g0[10],b3[0],g3[3:0],b1[3:0],\
         b0[10],b3[1],b2[3:0],r2[4:0],b3[2],r3[4:0],b3[3]",
    ),
    in_two_parts(
        6,
        5,
        11,
        Some([4, 5, 4]),
        "r0[9:0],g0[9:0],b0[9:0],r1[3:0],r0[10],g3[4],g2[3:0],g1[4:0],g0[10],g3[3:0],b1[3:0],\
         b0[10],b3[1],b2[3:0],r2[3:0],b3[0],b3[2],r3[3:0],g2[4],b3[3]",
    ),
    in_two_parts(
        10,
        5,
        11,
        Some([4, 4, 5]),
        "r0[9:0],g0[9:0],b0[9:0],r1[3:0],r0[10],b2[4],g2[3:0],g1[3:0],g0[10],b3[0],g3[3:0],\
         b1[4:0],b0[10],b2[3:0],r2[3:0],b3[1],b3[2],r3[3:0],b3[4],b3[3]",
    ),
    in_two_parts(
        0,
        2,
        10,
        Some([5, 5, 5]),
        "g2[4],b2[4],b3[4],r0[9:0],g0[9:0],b0[9:0],r1[4:0],g3[4],g2[3:0],g1[4:0],b3[0],g3[3:0],\
         b1[4:0],b3[1],b2[3:0],r2[4:0],b3[2],r3[4:0],b3[3]",
    ),
    in_two_parts(
        14,
        5,
        9,
        Some([5, 5, 5]),
        "r0[8:0],b2[4],g0[8:0],g2[4],b0[8:0],b3[4],r1[4:0],g3[4],g2[3:0],g1[4:0],b3[0],g3[3:0],\
         b1[4:0],b3[1],b2[3:0],r2[4:0],b3[2],r3[4:0],b3[3]",
    ),
    in_two_parts(
        18,
        5,
        8,
        Some([6, 5, 5]),
        "r0[7:0],g3[4],b2[4],g0[7:0],b3[2],g2[4],b0[7:0],b3[3],b3[4],r1[5:0],g2[3:0],g1[4:0],\
         b3[0],g3[3:0],b1[4:0],b3[1],b2[3:0],r2[5:0],r3[5:0]",
    ),
    in_two_parts(
        22,
        5,
        8,
        Some([5, 6, 5]),
        "r0[7:0],b3[0],b2[4],g0[7:0],g2[5],g2[4],b0[7:0],g3[5],b3[4],r1[4:0],g3[4],g2[3:0],\
         g1[5:0],g3[3:0],b1[4:0],b3[1],b2[3:0],r2[4:0],b3[2],r3[4:0],b3[3]",
    ),
    in_two_parts(
        26,
        5,
        8,
        Some([5, 5, 6]),
        "r0[7:0],b3[1],b2[4],g0[7:0],b2[5],g2[4],b0[7:0],b3[5],b3[4],r1[4:0],g3[4],g2[3:0],\
         g1[4:0],b3[0],g3[3:0],b1[5:0],b2[3:0],r2[4:0],b3[2],r3[4:0],b3[3]",
    ),
    in_two_parts(
        1,
        2,
        7,
        Some([6, 6, 6]),
        "g2[5],g3[4],g3[5],r0[6:0],b3[0],b3[1],b2[4],g0[6:0],b2[5],b3[2],g2[4],b0[6:0],b3[3],\
         b3[5],b3[4],r1[5:0],g2[3:0],g1[5:0],g3[3:0],b1[5:0],b2[3:0],r2[5:0],r3[5:0]",
    ),
    in_two_parts(
        30,
        5,
        6,
        None,
        "r0[5:0],g3[4],b3[0],b3[1],b2[4],g0[5:0],g2[5],b2[5],b3[2],g2[4],b0[5:0],g3[5],b3[3],\
         b3[5],b3[4],r1[5:0],g2[3:0],g1[5:0],g3[3:0],b1[5:0],b2[3:0],r2[5:0],r3[5:0]",
    ),
];

impl Mode {
    pub fn farthest_from_the_first(&self) -> [i32; CHANNELS] {
        self.reach.map_or([i32::MAX; CHANNELS], |bits| {
            bits.map(|bits| (1 << (bits - 1)) - 1)
        })
    }

    pub fn ends_written(&self, said: &[[u32; CHANNELS]; MOST_ENDS]) -> (u128, u32) {
        let places = &self.laid.places[..self.laid.count];

        let bits = (0..).zip(places).fold(0, |bits, (at, place)| {
            let said = said[usize::from(place.end)][usize::from(place.channel)];

            bits | u128::from(said >> place.bit & 1) << at
        });

        (bits, self.laid.count as u32)
    }
}
