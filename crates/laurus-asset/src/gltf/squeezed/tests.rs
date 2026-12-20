use super::{Filter, Mode, Squeezed};

const FIRST_VERSION: u8 = 0xa0;
pub const SECOND_VERSION: u8 = 0xa1;
const EACH_IN_EIGHT_BITS: u8 = 0xff;
pub const TRIANGLES: u8 = 0xe1;
pub const SEQUENCE: u8 = 0xd1;

pub const PAIRS: [u8; 16] = [
    0x00, 0x76, 0x87, 0x56, 0x67, 0x78, 0xa9, 0x86, 0x65, 0x89, 0x68, 0x98, 0x01, 0x69, 0x00, 0x00,
];

const DELTAS: [i8; 16] = [-1, -4, -3, 26, -91, 0, -6, 6, -4, -4, 5, -5, 1, -1, 0, 0];
const DELTAS_IN_FOUR_BITS: [u8; 10] = [0x17, 0x5f, 0xf0, 0xbc, 0x77, 0xa9, 0x21, 0x00, 0x34, 0xb5];

const fn zigzagged(delta: i8) -> u8 {
    ((delta << 1) ^ (delta >> 7)) as u8
}

const fn attributes(bytes: &[u8], count: usize, stride: usize, filter: Filter) -> Squeezed<'_> {
    Squeezed {
        bytes,
        stride,
        count,
        mode: Mode::Attributes,
        filter,
    }
}

pub fn squeezed_plainly(whole: &[u8], stride: usize) -> Vec<u8> {
    let mut bytes = vec![FIRST_VERSION];
    let mut before = whole[..stride].to_vec();

    for block in whole.chunks(((8192 / stride) & !15).min(256) * stride) {
        for (at, before) in before.iter_mut().enumerate() {
            let mut deltas: Vec<u8> = block
                .chunks_exact(stride)
                .map(|element| {
                    zigzagged(
                        element[at].wrapping_sub(std::mem::replace(before, element[at])) as i8,
                    )
                })
                .collect();

            deltas.resize(deltas.len().next_multiple_of(16), 0);
            bytes.extend(vec![EACH_IN_EIGHT_BITS; deltas.len().div_ceil(64)]);
            bytes.extend(deltas);
        }
    }

    bytes.resize(bytes.len() + 32_usize.saturating_sub(stride), 0);
    bytes.extend(&whole[..stride]);

    bytes
}

#[test]
fn attributes_come_back_over_more_than_one_block_and_at_every_stride() {
    for stride in [4, 12, 16, 20, 64, 256] {
        let count = 700;
        let whole: Vec<u8> = (0..count * stride)
            .map(|byte| (byte * byte / 7 + byte / 3) as u8)
            .collect();
        let bytes = squeezed_plainly(&whole, stride);

        assert_eq!(
            attributes(&bytes, count, stride, Filter::None).unpacked(),
            Some(whole)
        );
    }
}

#[test]
fn deltas_of_four_bits_are_read_as_the_extension_writes_them_out() {
    let mut bytes = vec![FIRST_VERSION];

    bytes.push(2);
    bytes.extend(DELTAS_IN_FOUR_BITS);
    bytes.extend([0; 3]);
    bytes.extend([0; 32]);

    let whole = attributes(&bytes, 16, 4, Filter::None)
        .unpacked()
        .expect("sixteen elements");
    let mut sum = 0_i8;

    for (element, delta) in whole.as_chunks::<4>().0.iter().zip(DELTAS) {
        sum = sum.wrapping_add(delta);

        assert_eq!(*element, [sum as u8, 0, 0, 0]);
    }
}

#[test]
fn the_second_version_says_how_each_channel_is_told_apart_from_the_one_before() {
    let of_pairs = 0x01;
    let turned_by_eight = 0x82;
    let first_column_as_it_is_and_the_rest_unchanged = 0b10_10_10_11;

    let mut bytes = vec![SECOND_VERSION];

    bytes.extend([first_column_as_it_is_and_the_rest_unchanged; 2]);
    bytes.extend([2, 2]);
    bytes.extend([1, 3]);
    bytes.extend([0; 14]);
    bytes.extend([0x00, 0x01, 0, 0, 7, 0, 0, 0]);
    bytes.extend([of_pairs, turned_by_eight]);

    let whole = attributes(&bytes, 2, 8, Filter::None)
        .unpacked()
        .expect("two elements");

    assert_eq!(
        whole,
        [
            [0x01, 0x01, 0, 0, 7, 0, 0, 1],
            [0x02, 0x01, 0, 0, 7, 0, 0, 2]
        ]
        .concat()
    );
}

#[test]
fn triangles_come_back_by_the_edges_and_corners_met_before() {
    let next_three = 0xf0;
    let over_the_latest_edge_to_the_next = 0x10;
    let over_the_latest_edge_to_the_third_latest_corner = 0x03;
    let all_in_full = 0xff;

    let mut bytes = vec![TRIANGLES];

    bytes.extend([
        next_three,
        over_the_latest_edge_to_the_next,
        over_the_latest_edge_to_the_third_latest_corner,
        all_in_full,
    ]);
    bytes.extend([0xff, 20, 3, 200, 1]);
    bytes.extend(PAIRS);

    let squeezed = Squeezed {
        bytes: &bytes,
        stride: 2,
        count: 12,
        mode: Mode::Triangles,
        filter: Filter::None,
    };
    let whole = squeezed.unpacked().expect("four triangles");
    let indices: Vec<u16> = whole
        .as_chunks()
        .0
        .iter()
        .map(|index| u16::from_le_bytes(*index))
        .collect();

    assert_eq!(indices[..6], [0, 1, 2, 2, 1, 3]);
    assert_eq!(indices[6..9], [2, 3, 0]);
    assert_eq!(indices[9..], [10, 8, 108]);

    let cut_short = Squeezed {
        bytes: &bytes[..bytes.len() - 1],
        ..squeezed
    };

    assert_eq!(cut_short.unpacked(), None);
}

#[test]
fn a_sequence_follows_two_lines_at_once() {
    let first_by = |by: u8| by << 2;
    let second_by = |by: u8| by << 2 | 1;

    let mut bytes = vec![SEQUENCE];

    bytes.extend([first_by(5), second_by(30), first_by(1), second_by(1)]);
    bytes.extend([0b110]);
    bytes.extend([0; 4]);

    let squeezed = Squeezed {
        bytes: &bytes,
        stride: 4,
        count: 5,
        mode: Mode::Indices,
        filter: Filter::None,
    };
    let whole: Vec<u8> = [5_u32, 30, 6, 31, 4]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();

    assert_eq!(squeezed.unpacked(), Some(whole));
    assert_eq!(
        Squeezed {
            count: 6,
            ..squeezed
        }
        .unpacked(),
        None
    );
}

fn sifted(element: &[u8], filter: Filter) -> Option<Vec<u8>> {
    let bytes = squeezed_plainly(element, element.len());

    attributes(&bytes, 1, element.len(), filter).unpacked()
}

fn pairs_of(parts: [i16; 4]) -> Vec<u8> {
    parts.into_iter().flat_map(i16::to_le_bytes).collect()
}

#[test]
fn what_was_filtered_comes_back_as_what_it_stood_for() {
    let up = sifted(&[0, 0, 127, 5], Filter::Octahedral);
    let down = sifted(&[127, 127, 127, 0], Filter::Octahedral);

    assert_eq!(up, Some(vec![0, 0, 127, 5]));
    assert_eq!(down, Some(vec![0, 0, 0x81, 0]));

    let still = sifted(&pairs_of([0, 0, 0, 0x7ff | 3]), Filter::Quaternion);
    let half_round = sifted(&pairs_of([0x7ff, 0, 0, 0x7ff]), Filter::Quaternion);

    assert_eq!(still, Some(pairs_of([0, 0, 0, 32767])));
    assert_eq!(half_round, Some(pairs_of([23170, 0, 0, 23170])));

    let three_eighths = [3, 0, 0, -3_i8 as u8];

    assert_eq!(
        sifted(&three_eighths, Filter::Exponential),
        Some(0.375_f32.to_le_bytes().to_vec())
    );

    let white = sifted(&[127, 0, 0, 127], Filter::Color);

    assert_eq!(white, Some(vec![255, 255, 255, 255]));
}

#[test]
fn a_filter_is_refused_at_a_stride_it_is_not_made_for() {
    for (stride, filter) in [
        (12, Filter::Octahedral),
        (4, Filter::Quaternion),
        (12, Filter::Color),
    ] {
        assert_eq!(sifted(&vec![1; stride], filter), None);
    }

    let squeezed = Squeezed {
        bytes: &[TRIANGLES; 17],
        stride: 4,
        count: 0,
        mode: Mode::Triangles,
        filter: Filter::Octahedral,
    };

    assert_eq!(squeezed.unpacked(), None);
}

#[test]
fn attributes_cut_short_drawn_out_or_claiming_too_much_are_refused() {
    let whole: Vec<u8> = (0..40 * 8).map(|byte| byte as u8).collect();
    let bytes = squeezed_plainly(&whole, 8);

    for length in 0..bytes.len() {
        assert_eq!(
            attributes(&bytes[..length], 40, 8, Filter::None).unpacked(),
            None
        );
    }

    let drawn_out = [&bytes[..], &[0]].concat();

    assert_eq!(attributes(&drawn_out, 40, 8, Filter::None).unpacked(), None);

    for (count, stride) in [
        (usize::MAX, 4),
        (usize::MAX / 8, 8),
        (1 << 30, 8),
        (41, 0),
        (40, 6),
    ] {
        assert_eq!(
            attributes(&bytes, count, stride, Filter::None).unpacked(),
            None
        );
    }
}

#[test]
fn no_bytes_at_all_bring_the_unpacking_down() {
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;

    let mut rolled = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };

    let modes = [
        (Mode::Attributes, [FIRST_VERSION, SECOND_VERSION]),
        (Mode::Triangles, [TRIANGLES; 2]),
        (Mode::Indices, [SEQUENCE; 2]),
    ];
    let filters = [
        Filter::None,
        Filter::Octahedral,
        Filter::Quaternion,
        Filter::Exponential,
        Filter::Color,
    ];

    for _ in 0..40_000 {
        let length = rolled() as usize % 96;
        let mut bytes: Vec<u8> = (0..length).map(|_| rolled() as u8).collect();
        let (mode, opens_with) = modes[rolled() as usize % 3];

        if let Some(first) = bytes.first_mut() {
            *first = opens_with[rolled() as usize % 2];
        }

        if mode == Mode::Triangles && length > 16 {
            bytes.truncate(length - 16);
            bytes.extend(PAIRS);
        }

        let squeezed = Squeezed {
            bytes: &bytes,
            stride: [2, 4, 8, 12][rolled() as usize % 4],
            count: rolled() as usize % 64,
            mode,
            filter: filters[rolled() as usize % 5],
        };
        let wanted = squeezed.count * squeezed.stride;

        assert!(
            squeezed
                .unpacked()
                .is_none_or(|whole| whole.len() == wanted)
        );
    }
}
