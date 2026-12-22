use std::sync::Arc;

use laurus_color::{Coded, Curve, Mixing, Primaries, Range};
use laurus_core::av1::Subsampled;

use super::{Converter, Planes};
use crate::half::half_of;

const MOST_APART: f64 = 2e-3;

fn coded(primaries: Primaries, curve: Curve, mixing: Mixing, range: Range) -> Coded {
    Coded {
        primaries,
        curve,
        mixing,
        range,
    }
}

fn converter(coded: Coded, bits: u32) -> Converter {
    Converter::of(Arc::new(coded.tabled(bits).expect("a table")))
}

fn kinds() -> [(Coded, u32); 5] {
    let bt709 = Mixing::weighed_as(Primaries::BT709).expect("weights");
    let bt2020 = Mixing::weighed_as(Primaries::BT2020).expect("weights");

    [
        (
            coded(Primaries::BT709, Curve::Bt1886, bt709, Range::Limited),
            8,
        ),
        (coded(Primaries::BT2020, Curve::Pq, bt2020, Range::Full), 10),
        (
            coded(Primaries::BT2020, Curve::Hlg, bt2020, Range::Limited),
            10,
        ),
        (
            coded(Primaries::BT709, Curve::Srgb, Mixing::Rgb, Range::Full),
            8,
        ),
        (
            coded(
                Primaries::SMPTE_170M,
                Curve::Bt1886,
                Mixing::BT601,
                Range::Limited,
            ),
            12,
        ),
    ]
}

fn codes(count: usize, bits: u32) -> Vec<[u32; 3]> {
    let mut state = 0x2545_f491_u64;

    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;

        (state % (1 << bits)) as u32
    };

    (0..count).map(|_| [next(), next(), next()]).collect()
}

fn of_a_half(bits: u16) -> f32 {
    let sign = if bits & 0x8000 == 0 { 1.0 } else { -1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let fraction = f32::from(bits & 0x3ff);

    sign * if exponent == 0 {
        fraction * 2f32.powi(-24)
    } else {
        (1.0 + fraction / 1024.0) * 2f32.powi(exponent - 15)
    }
}

#[test]
fn what_is_converted_quickly_is_what_the_colour_arithmetic_says_within_a_bound() {
    for (coded, bits) in kinds() {
        let converter = converter(coded, bits);

        for codes in codes(4000, bits) {
            let found = converter.working(codes.map(|code| code as f32));
            let wanted = coded.working(codes, bits).expect("a colour");

            for (found, wanted) in found.iter().zip(wanted) {
                let apart = (f64::from(*found) - wanted).abs();

                assert!(
                    apart <= MOST_APART * wanted.abs().max(1.0),
                    "{coded:?} {codes:?}: {found} against {wanted}"
                );
            }
        }
    }
}

#[test]
fn a_picture_with_all_its_colour_is_turned_into_halves_texel_by_texel() {
    let (coded, bits) = kinds()[1];

    let converter = converter(coded, bits);
    let samples = codes(6, bits);
    let planes = Planes {
        size: [3, 2],
        bits,
        subsampled: Subsampled::Neither,
        samples: [0, 1, 2].map(|part| samples.iter().map(|codes| codes[part] as u16).collect()),
    };

    let halves = converter.halves(&planes);

    assert_eq!(halves.len(), 6 * 8);

    for (texel, codes) in halves.as_chunks::<8>().0.iter().zip(&samples) {
        let wanted = converter.working(codes.map(|code| code as f32));
        let read: Vec<u16> = texel
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_ne_bytes(*pair))
            .collect();

        assert_eq!(read[..3], wanted.map(half_of));
        assert_eq!(of_a_half(read[3]), 1.0);
    }
}

#[test]
fn chroma_halved_both_ways_is_spread_over_the_four_it_stands_for() {
    let (coded, bits) = kinds()[0];

    let converter = converter(coded, bits);
    let planes = Planes {
        size: [4, 4],
        bits,
        subsampled: Subsampled::Both,
        samples: [vec![180; 16], vec![90; 4], vec![200; 4]],
    };
    let broken = Planes {
        samples: [vec![180; 16], vec![90; 3], vec![200; 4]],
        ..planes.clone()
    };

    let halves = converter.halves(&planes);
    let wanted = converter.working([180.0, 90.0, 200.0]).map(half_of);

    for texel in halves.as_chunks::<8>().0 {
        let read: Vec<u16> = texel
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_ne_bytes(*pair))
            .collect();

        assert_eq!(read[..3], wanted);
    }

    assert!(converter.halves(&broken).iter().all(|byte| *byte == 0));
}

#[test]
fn a_grey_picture_has_no_colour_and_white_is_one() {
    let (coded, bits) = kinds()[0];

    let converter = converter(coded, bits);
    let planes = Planes {
        size: [2, 1],
        bits,
        subsampled: Subsampled::Monochrome,
        samples: [vec![235, 16], Vec::new(), Vec::new()],
    };

    let halves = converter.halves(&planes);
    let read: Vec<f32> = halves
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| of_a_half(u16::from_ne_bytes(*pair)))
        .collect();

    assert!(
        read[..3].iter().all(|part| (part - 1.0).abs() < 1e-3),
        "{read:?}"
    );
    assert!(read[4..7].iter().all(|part| part.abs() < 1e-3), "{read:?}");
}
