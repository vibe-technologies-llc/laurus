use std::sync::Arc;

use laurus_color::{Coded, Curve, Mixing, Primaries, Range, Tabled};
use laurus_core::av1::{Frame, Held, Picture, Subsampled};
use laurus_render::{Error, Gpu, Projector, Samples, Validation};

use crate::gpu_is_skipped;

const MOST_APART: f32 = 2e-3;
const SIZE: [u32; 2] = [13, 9];

struct Kind {
    coded: Coded,
    bits: u32,
    subsampled: Subsampled,
}

fn kinds() -> [Kind; 5] {
    let bt709 = Mixing::weighed_as(Primaries::BT709).expect("weights");
    let bt2020 = Mixing::weighed_as(Primaries::BT2020).expect("weights");

    let kind = |(primaries, curve, mixing, range), bits, subsampled| Kind {
        coded: Coded {
            primaries,
            curve,
            mixing,
            range,
        },
        bits,
        subsampled,
    };

    [
        kind(
            (Primaries::BT709, Curve::Bt1886, bt709, Range::Limited),
            8,
            Subsampled::Both,
        ),
        kind(
            (Primaries::BT2020, Curve::Pq, bt2020, Range::Full),
            10,
            Subsampled::Across,
        ),
        kind(
            (Primaries::BT2020, Curve::Hlg, bt2020, Range::Limited),
            10,
            Subsampled::Both,
        ),
        kind(
            (Primaries::BT709, Curve::Srgb, Mixing::Rgb, Range::Full),
            8,
            Subsampled::Neither,
        ),
        kind(
            (
                Primaries::SMPTE_170M,
                Curve::Bt1886,
                Mixing::BT601,
                Range::Limited,
            ),
            12,
            Subsampled::Monochrome,
        ),
    ]
}

const fn size_of_chroma(subsampled: Subsampled) -> [u32; 2] {
    let [width, height] = SIZE;

    match subsampled {
        Subsampled::Both => [width.div_ceil(2), height.div_ceil(2)],
        Subsampled::Across => [width.div_ceil(2), height],
        Subsampled::Neither => SIZE,
        Subsampled::Monochrome => [0, 0],
    }
}

fn any_codes(count: u32, bits: u32, seed: u64) -> Vec<u16> {
    let mut state = seed;

    (0..count)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;

            (state % (1 << bits)) as u16
        })
        .collect()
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

fn spread(plane: &[u16], subsampled: Subsampled, [x, y]: [u32; 2]) -> f32 {
    let [width, height] = size_of_chroma(subsampled);

    let at =
        |x: u32, y: u32| f32::from(plane[(y.min(height - 1) * width + x.min(width - 1)) as usize]);

    let across = if width < SIZE[0] {
        x as f32 / 2.0
    } else {
        x as f32
    };
    let down = if height < SIZE[1] {
        ((y as f32 + 0.5) / 2.0 - 0.5).max(0.0)
    } else {
        y as f32
    };

    let [left, top] = [across as u32, down as u32];
    let [right_share, low_share] = [across.fract(), down.fract()];

    let row = |y: u32| at(left, y) * (1.0 - right_share) + at(left + 1, y) * right_share;

    row(top) * (1.0 - low_share) + row(top + 1) * low_share
}

fn wanted(tabled: &Tabled, kind: &Kind, planes: &[Vec<u16>; 3]) -> Vec<[f32; 3]> {
    let [width, height] = SIZE;

    (0..height)
        .flat_map(|y| (0..width).map(move |x| [x, y]))
        .map(|[x, y]| {
            let luma = f32::from(planes[0][(y * width + x) as usize]);
            let [blue, red] = if kind.subsampled == Subsampled::Monochrome {
                tabled.colourless()
            } else {
                [1, 2].map(|part| spread(&planes[part], kind.subsampled, [x, y]))
            };

            tabled.working([luma, blue, red])
        })
        .collect()
}

#[test]
fn the_card_makes_of_any_samples_the_light_the_colour_arithmetic_says() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = Gpu::without_a_window(c"laurus-render tests", Validation::Off)
        .expect("a device that can trace rays")
        .compiling_once_used();

    for kind in kinds() {
        let tabled = Arc::new(kind.coded.tabled(kind.bits).expect("a table"));
        let projector = Projector::new(&gpu, Arc::clone(&tabled)).expect("a projector");
        let [across, down] = size_of_chroma(kind.subsampled);

        let planes = [
            any_codes(SIZE[0] * SIZE[1], kind.bits, 0x2545_f491),
            any_codes(across * down, kind.bits, 0x9e37_79b9),
            any_codes(across * down, kind.bits, 0x1b87_3593),
        ];

        let projected = projector
            .projects_samples(&Samples {
                size: SIZE,
                subsampled: kind.subsampled,
                planes: [&planes[0], &planes[1], &planes[2]],
            })
            .expect("a picture");
        let halves = projected.halves().expect("its texels");

        let found = halves.as_chunks::<8>().0.iter().map(|texel| {
            [0, 1, 2, 3]
                .map(|part| of_a_half(u16::from_ne_bytes([texel[part * 2], texel[part * 2 + 1]])))
        });
        let wanted = wanted(&tabled, &kind, &planes);

        assert_eq!(found.len(), wanted.len());

        for (nth, (found, wanted)) in found.zip(wanted).enumerate() {
            for (part, light) in wanted.iter().enumerate() {
                assert!(
                    (found[part] - light).abs() <= MOST_APART * light.abs().max(1.0),
                    "{:?} {nth}: {found:?} against {wanted:?}",
                    kind.coded
                );
            }

            assert_eq!(found[3], 1.0);
        }
    }

    let complaints = gpu.complaints();

    assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
}

#[test]
fn samples_that_are_too_few_and_pictures_of_no_film_are_refused() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = Gpu::without_a_window(c"laurus-render tests", Validation::Off)
        .expect("a device that can trace rays")
        .compiling_once_used();
    let tabled = kinds()[0].coded.tabled(8).expect("a table");

    let mut projector = Projector::new(&gpu, Arc::new(tabled)).expect("a projector");
    let luma = vec![0; (SIZE[0] * SIZE[1]) as usize];

    let too_few = projector
        .projects_samples(&Samples {
            size: SIZE,
            subsampled: Subsampled::Both,
            planes: [&luma, &luma[..3], &luma[..3]],
        })
        .err();
    let nothing = projector
        .projects_samples(&Samples {
            size: [0, 0],
            subsampled: Subsampled::Monochrome,
            planes: [&[], &[], &[]],
        })
        .err();
    let of_no_film = projector
        .decodes(&Frame {
            picture: &Arc::new(Picture::default()),
            before: &Held::default(),
            bytes: &[],
            header_at: 0,
            tiles: &[],
        })
        .err();

    assert!(matches!(too_few, Some(Error::NotAsManySamples { .. })));
    assert!(matches!(nothing, Some(Error::NotAsManySamples { .. })));
    assert!(matches!(of_no_film, Some(Error::NoFilmBegun)));
}
