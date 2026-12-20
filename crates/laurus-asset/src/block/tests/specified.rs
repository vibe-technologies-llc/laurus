const BYTES: usize = 16;
const PIXELS: usize = 16;

pub const TWO_PARTS: [&str; 64] = [
    "0011001100110011",
    "0001000100010001",
    "0111011101110111",
    "0001001100110111",
    "0000000100010011",
    "0011011101111111",
    "0001001101111111",
    "0000000100110111",
    "0000000000010011",
    "0011011111111111",
    "0000000101111111",
    "0000000000010111",
    "0001011111111111",
    "0000000011111111",
    "0000111111111111",
    "0000000000001111",
    "0000100011101111",
    "0111000100000000",
    "0000000010001110",
    "0111001100010000",
    "0011000100000000",
    "0000100011001110",
    "0000000010001100",
    "0111001100110001",
    "0011000100010000",
    "0000100010001100",
    "0110011001100110",
    "0011011001101100",
    "0001011111101000",
    "0000111111110000",
    "0111000110001110",
    "0011100110011100",
    "0101010101010101",
    "0000111100001111",
    "0101101001011010",
    "0011001111001100",
    "0011110000111100",
    "0101010110101010",
    "0110100101101001",
    "0101101010100101",
    "0111001111001110",
    "0001001111001000",
    "0011001001001100",
    "0011101111011100",
    "0110100110010110",
    "0011110011000011",
    "0110011010011001",
    "0000011001100000",
    "0100111001000000",
    "0010011100100000",
    "0000001001110010",
    "0000010011100100",
    "0110110010010011",
    "0011011011001001",
    "0110001110011100",
    "0011100111000110",
    "0110110011001001",
    "0110001100111001",
    "0111111010000001",
    "0001100011100111",
    "0000111100110011",
    "0011001111110000",
    "0010001011101110",
    "0100010001110111",
];

pub const THREE_PARTS: [&str; 64] = [
    "0011001102212222",
    "0001001122112221",
    "0000200122112211",
    "0222002200110111",
    "0000000011221122",
    "0011001100220022",
    "0022002211111111",
    "0011001122112211",
    "0000000011112222",
    "0000111111112222",
    "0000111122222222",
    "0012001200120012",
    "0112011201120112",
    "0122012201220122",
    "0011011211221222",
    "0011200122002220",
    "0001001101121122",
    "0111001120012200",
    "0000112211221122",
    "0022002200221111",
    "0111011102220222",
    "0001000122212221",
    "0000001101220122",
    "0000110022102210",
    "0122012200110000",
    "0012001211222222",
    "0110122112210110",
    "0000011012211221",
    "0022110211020022",
    "0110011020022222",
    "0011012201220011",
    "0000200022112221",
    "0000000211221222",
    "0222002200120011",
    "0011001200220222",
    "0120012001200120",
    "0000111122220000",
    "0120120120120120",
    "0120201212010120",
    "0011220011220011",
    "0011112222000011",
    "0101010122222222",
    "0000000021212121",
    "0022112200221122",
    "0022001100220011",
    "0220122102201221",
    "0101222222220101",
    "0000212121212121",
    "0101010101012222",
    "0222011102220111",
    "0002111200021112",
    "0000211221122112",
    "0222011101110222",
    "0002111211120002",
    "0110011001102222",
    "0000000021122112",
    "0110011022222222",
    "0022001100110022",
    "0022112211220022",
    "0000000000002112",
    "0002000100020001",
    "0222122202221222",
    "0101222222222222",
    "0111201122012220",
];

pub const ANCHORS_OF_TWO: [usize; 64] = [
    15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 2, 8, 2, 2, 8, 8, 15, 2, 8,
    2, 2, 8, 8, 2, 2, 15, 15, 6, 8, 2, 8, 15, 15, 2, 8, 2, 2, 2, 15, 15, 6, 6, 2, 6, 8, 15, 15, 2,
    2, 15, 15, 15, 15, 15, 2, 2, 15,
];

pub const SECOND_ANCHORS_OF_THREE: [usize; 64] = [
    3, 3, 15, 15, 8, 3, 15, 15, 8, 8, 6, 6, 6, 5, 3, 3, 3, 3, 8, 15, 3, 3, 6, 10, 5, 8, 8, 6, 8, 5,
    15, 15, 8, 15, 3, 5, 6, 10, 8, 15, 15, 3, 15, 5, 15, 15, 15, 15, 3, 15, 5, 5, 5, 8, 5, 10, 5,
    10, 8, 13, 15, 12, 3, 3,
];

pub const THIRD_ANCHORS_OF_THREE: [usize; 64] = [
    15, 8, 8, 3, 15, 15, 3, 8, 15, 15, 15, 15, 15, 15, 15, 8, 15, 8, 15, 3, 15, 8, 15, 8, 3, 15, 6,
    10, 15, 15, 10, 8, 15, 3, 15, 10, 10, 8, 9, 10, 6, 15, 8, 15, 3, 6, 6, 8, 15, 3, 15, 15, 15,
    15, 15, 15, 15, 15, 15, 15, 3, 15, 15, 8,
];

pub const READ_BY_ANOTHER_DECODER: [(&str, &str); 8] = [
    (
        "39b4e652e44da7f2370d9e260e271365",
        "4f216eff3fa1d1ff3678beff8e6a80ff102152ff3163b5ff52f7f7ff8e6a80ff4f216eff49cde4ff3678beff8e6a80ff102152ff3a8dc8ff3fa1d1ff809d95ff",
    ),
    (
        "52a4a3a6d07f5c0c332f8b1224083fd2",
        "7a7732ff934232ffaa27b8ffaa27b8ff865d32ff934232ff865d32ffaa27b8ff934232ff865d32ff60af32ff3aff32ff6d9232ff60af32ff60af32ff47e432ff",
    ),
    (
        "2c902f8911e81818f8c99d5d5d983195",
        "7d7e83ff7d7e83ff3443d9ff2963deff42847bfff77394ff2963deff4a00ceff42847bffbc798cff4d5186ff378d9affbc798cffbc798cff631873ff4d5186ff",
    ),
    (
        "7804d90e945de2e8f54ee781cc75f636",
        "9fab6cff9fab6cffbc665dffd9254fffbc665dffbc665dffd9254fff1c1cceffd9254fffbc665dff507a06ff2d3b8cffd9254fff3f5b48ff2d3b8cff1c1cceff",
    ),
    (
        "d05099095aa300165a67036f9b540d6b",
        "7d340f408434003167343e6f52346b9c59285c8d592c5c8d59345c8d67343e6f67303e6f76281e4f602c4d7e592c5c8d8428003159345c8d76281e4f6f2c2d5e",
    ),
    (
        "a00be21124179c3dd9f73817ce6e118d",
        "165fe58f894f044063674e5a894f044089570440634f4e5a895704403c5f9b75165fe58f896704403c5f9b7563674e5a895f0440634f4e5a1667e58f1657e58f",
    ),
    (
        "404aad6cb6dd210faf94acd3cf92c190",
        "47cba92055ccc41f3acb8f2050ccba1f5dccd41f55ccc41f36cb872062cddd1f6bcdef1f5dccd41f31ca7e2050ccba1f2cca74205dccd41f28ca6c2050ccba1f",
    ),
    (
        "807cb11f5d108cf25930263938b370a1",
        "28ba5161b200f361557d8661853dbe61be158ead7e234dc8be158eadbe158ead28ba5161853dbe61413010e37e234dc828ba516128ba5161be158eadbe158ead",
    ),
];

struct Fields {
    parts: usize,
    partition: u32,
    turn: u32,
    choice: u32,
    colour: u32,
    alpha: u32,
    lowest_of_an_end: u32,
    lowest_of_a_part: u32,
    index: u32,
    second_index: u32,
}

struct Bits {
    all: u128,
    at: u32,
}

impl Bits {
    fn take(&mut self, count: u32) -> u32 {
        let taken = (self.all >> self.at) & ((1 << count) - 1);

        self.at += count;

        taken as u32
    }
}

const fn fields(
    [parts, partition, turn, choice]: [u32; 4],
    [colour, alpha, lowest_of_an_end, lowest_of_a_part]: [u32; 4],
    [index, second_index]: [u32; 2],
) -> Fields {
    Fields {
        parts: parts as usize,
        partition,
        turn,
        choice,
        colour,
        alpha,
        lowest_of_an_end,
        lowest_of_a_part,
        index,
        second_index,
    }
}

const FIELDS: [Fields; 8] = [
    fields([3, 4, 0, 0], [4, 0, 1, 0], [3, 0]),
    fields([2, 6, 0, 0], [6, 0, 0, 1], [3, 0]),
    fields([3, 6, 0, 0], [5, 0, 0, 0], [2, 0]),
    fields([2, 6, 0, 0], [7, 0, 1, 0], [2, 0]),
    fields([1, 0, 2, 1], [5, 6, 0, 0], [2, 3]),
    fields([1, 0, 2, 0], [7, 8, 0, 0], [2, 2]),
    fields([1, 0, 0, 0], [7, 7, 1, 0], [4, 0]),
    fields([2, 6, 0, 0], [5, 5, 1, 0], [2, 0]),
];

pub fn part_of(parts: usize, partition: usize, pixel: usize) -> usize {
    let drawn = match parts {
        1 => return 0,
        2 => TWO_PARTS[partition],
        _ => THREE_PARTS[partition],
    };

    usize::from(drawn.as_bytes()[pixel] - b'0')
}

pub fn anchors_of(parts: usize, partition: usize) -> Vec<usize> {
    match parts {
        1 => vec![0],
        2 => vec![0, ANCHORS_OF_TWO[partition]],
        _ => vec![
            0,
            SECOND_ANCHORS_OF_THREE[partition],
            THIRD_ANCHORS_OF_THREE[partition],
        ],
    }
}

fn weight(index: u32, bits: u32) -> u32 {
    let weights: &[u32] = match bits {
        2 => &[0, 21, 43, 64],
        3 => &[0, 9, 18, 27, 37, 46, 55, 64],
        _ => &[0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64],
    };

    weights[index as usize]
}

pub fn mode_of(block: &[u8; BYTES]) -> usize {
    block[0].trailing_zeros() as usize
}

pub fn unpacked(block: [u8; BYTES]) -> [[u8; 4]; PIXELS] {
    let mode = mode_of(&block);
    let fields = &FIELDS[mode];
    let mut bits = Bits {
        all: u128::from_le_bytes(block),
        at: mode as u32 + 1,
    };

    let partition = bits.take(fields.partition) as usize;
    let turn = bits.take(fields.turn) as usize;
    let choice = bits.take(fields.choice);

    let mut ends = vec![[[0_u32; 4]; 2]; fields.parts];
    let counts = [fields.colour, fields.colour, fields.colour, fields.alpha];

    for (channel, count) in counts.into_iter().enumerate() {
        for end in ends.as_flattened_mut() {
            end[channel] = bits.take(count);
        }
    }

    for part in &mut ends {
        let shared = bits.take(fields.lowest_of_a_part);

        for end in part {
            let lowest = shared | bits.take(fields.lowest_of_an_end);
            let carried = fields.lowest_of_a_part | fields.lowest_of_an_end;

            for (channel, count) in counts.into_iter().enumerate() {
                let whole = count + carried;
                let raised = (end[channel] << carried | lowest) << (8 - whole);

                end[channel] = if count == 0 {
                    255
                } else {
                    raised | raised >> whole
                };
            }
        }
    }

    let anchors = anchors_of(fields.parts, partition);
    let mut weights_by = |count: u32| {
        let mut weights = [0; PIXELS];

        for (pixel, into) in weights.iter_mut().enumerate() {
            if count > 0 {
                let index = bits.take(count - u32::from(anchors.contains(&pixel)));

                *into = weight(index, count);
            }
        }

        weights
    };

    let first = weights_by(fields.index);
    let second = weights_by(fields.second_index);

    assert_eq!(bits.at, 128);

    let [of_colour, of_alpha] = match (fields.second_index, choice) {
        (0, _) => [first, first],
        (_, 0) => [first, second],
        _ => [second, first],
    };

    std::array::from_fn(|pixel| {
        let [from, to] = ends[part_of(fields.parts, partition, pixel)];

        let mut shown = std::array::from_fn(|channel| {
            let weight = if channel == 3 { of_alpha } else { of_colour }[pixel];

            ((from[channel] * (64 - weight) + to[channel] * weight + 32) >> 6) as u8
        });

        if turn > 0 {
            shown.swap(turn - 1, 3);
        }

        shown
    })
}
