use laurus_color::{Chromaticity, ImageDescription, Luminances, Primaries, Transfer, Volume};
use laurus_platform::Size;
use laurus_render::{
    display_for,
    shaders::{Display, Pattern, pattern, shown},
    shown_into,
};
use laurus_vk::{Canvas, Error, Format, Graph, Pipeline};

use crate::{Bench, gpu_is_skipped};

const PICTURE: Size = Size {
    width: 330,
    height: 90,
};
const GREY_STEPS: f64 = 11.0;
const PERCEPTUAL_POWER: f64 = 2.2;
const HALF_WIDTH_OF_THE_MARK: f64 = 0.002;
const HEIGHT_OF_THE_MARK: f64 = 0.2;
const TOO_NEAR_THE_EDGE_OF_THE_MARK_TO_CALL: f64 = 0.0005;
const AS_CLOSE_AS_SINGLE_PRECISION_COMES: f64 = 1e-3;
const AS_CLOSE_AS_HALF_PRECISION_COMES: f64 = 1e-3;
const NEARLY_ALL: f64 = 0.99;
const WHITE_OF_THE_DIM_RAMP: f32 = 0.0005;
const BITS_OF_A_BYTE: u32 = 8;
const LONGEST_RUN_OF_A_DITHERED_RAMP: usize = 32;
const COLUMNS_OF_A_BLOCK: usize = 22;
const COLUMNS_BEFORE_THE_FIRST_CODE_IS_REACHED: usize = 50;
const A_FRAME_OF_ANY_NUMBER: u32 = 7;
const BYTE_STEP: f64 = 1.0 / 255.0;
const BYTES_OF_A_HALF: usize = 2;
const HALVES_OF_A_PIXEL: usize = 4;
const SIGN_OF_A_HALF: u16 = 0x8000;
const FRACTION_OF_A_HALF: u16 = 0x03ff;
const FRACTION_BITS_OF_A_HALF: u32 = 10;
const EXPONENT_OF_A_HALF: u16 = 0x1f;
const BIAS_OF_A_HALF: i32 = 15;
const SMALLEST_EXPONENT_OF_A_HALF: i32 = -14;

fn kwin_sdr_display() -> ImageDescription {
    ImageDescription {
        primaries: Primaries {
            red: Chromaticity::at(0.681_641, 0.316_406),
            green: Chromaticity::at(0.271_484, 0.637_695),
            blue: Chromaticity::at(0.139_648, 0.053_711),
            white: Chromaticity::at(0.313_477, 0.329_102),
        },
        transfer: Transfer::Gamma22,
        luminances: Luminances {
            minimum: 0.01,
            maximum: 200.0,
            reference: 200.0,
        },
        target: None,
    }
}

fn hdr(transfer: Transfer) -> ImageDescription {
    ImageDescription {
        primaries: Primaries::BT2020,
        transfer,
        luminances: Luminances {
            minimum: 0.01,
            maximum: 1000.0,
            reference: 250.0,
        },
        target: Some(Volume {
            primaries: Primaries::DISPLAY_P3,
            minimum: 0.01,
            maximum: 750.0,
        }),
    }
}

fn extended_linear() -> ImageDescription {
    ImageDescription {
        primaries: Primaries::BT709,
        transfer: Transfer::Linear,
        luminances: Luminances {
            minimum: 0.0,
            maximum: 80.0,
            reference: 80.0,
        },
        target: Some(Volume {
            primaries: Primaries::DISPLAY_P3,
            minimum: 0.01,
            maximum: 800.0,
        }),
    }
}

fn piecewise() -> ImageDescription {
    ImageDescription {
        transfer: Transfer::Srgb,
        ..ImageDescription::UNDESCRIBED
    }
}

fn nits_of_one(pixels: &ImageDescription) -> f64 {
    match pixels.transfer {
        Transfer::Pq => Transfer::PQ_PEAK_NITS,
        Transfer::Linear | Transfer::Srgb | Transfer::Gamma22 => pixels.luminances.maximum,
    }
}

fn peak_of(pixels: &ImageDescription) -> f64 {
    match pixels.transfer {
        Transfer::Linear => pixels.peak(),
        Transfer::Srgb | Transfer::Gamma22 | Transfer::Pq => pixels.peak().min(nits_of_one(pixels)),
    }
}

fn headroom_of(pixels: &ImageDescription) -> f64 {
    let peak = peak_of(pixels);

    peak / pixels.luminances.reference.min(peak)
}

fn painted(across: f64, down: f64, headroom: f64) -> Option<[f64; 3]> {
    let band = (down * 3.0).floor().min(2.0);
    let within = down * 3.0 - band;

    if band < 1.0 {
        let step = (across * GREY_STEPS).floor().min(GREY_STEPS - 1.0);
        let grey = (step / (GREY_STEPS - 1.0)).powf(PERCEPTUAL_POWER);

        return Some([grey; 3]);
    }

    if band < 2.0 {
        let light = across.powf(PERCEPTUAL_POWER) * headroom;
        let from_the_mark = (across - (1.0 / headroom).powf(1.0 / PERCEPTUAL_POWER)).abs();
        let could_be_marked = headroom > 1.0 && within < HEIGHT_OF_THE_MARK;

        if could_be_marked
            && (from_the_mark - HALF_WIDTH_OF_THE_MARK).abs()
                < TOO_NEAR_THE_EDGE_OF_THE_MARK_TO_CALL
        {
            return None;
        }

        return Some(
            if could_be_marked && from_the_mark < HALF_WIDTH_OF_THE_MARK {
                [0.0; 3]
            } else {
                [light; 3]
            },
        );
    }

    let primary = (across * 3.0).floor().min(2.0) as usize;
    let space = (within * 3.0).floor().min(2.0) as usize;
    let mut pure = [0.0; 3];

    pure[primary] = 1.0;

    let from = [Primaries::BT709, Primaries::DISPLAY_P3, Primaries::WORKING][space];

    Some(from.to(Primaries::WORKING).expect("a matrix") * pure)
}

fn encoded(working: [f64; 3], pixels: &ImageDescription) -> [f64; 3] {
    let brightest_encodable = nits_of_one(pixels);
    let peak = peak_of(pixels);
    let reference = pixels.luminances.reference.min(peak);
    let in_the_display = Primaries::WORKING
        .adapted_to(pixels.primaries)
        .expect("a matrix")
        * working;

    in_the_display.map(|part| {
        let nits = (part * reference).clamp(0.0, peak);

        pixels.transfer.encoded(nits / brightest_encodable)
    })
}

fn predicted(pixels: &ImageDescription) -> Vec<Option<[f64; 3]>> {
    let headroom = headroom_of(pixels);

    (0..PICTURE.height)
        .flat_map(|row| (0..PICTURE.width).map(move |column| (column, row)))
        .map(|(column, row)| {
            let across = (f64::from(column) + 0.5) / f64::from(PICTURE.width);
            let down = (f64::from(row) + 0.5) / f64::from(PICTURE.height);

            painted(across, down, headroom).map(|working| encoded(working, pixels))
        })
        .collect()
}

fn widened(half: u16) -> f64 {
    let sign = if half & SIGN_OF_A_HALF == 0 {
        1.0
    } else {
        -1.0
    };
    let exponent = i32::from((half >> FRACTION_BITS_OF_A_HALF) & EXPONENT_OF_A_HALF);
    let fraction = f64::from(half & FRACTION_OF_A_HALF) / f64::from(FRACTION_OF_A_HALF + 1);

    let magnitude = match exponent {
        0 => fraction * 2_f64.powi(SMALLEST_EXPONENT_OF_A_HALF),
        all_set if all_set == i32::from(EXPONENT_OF_A_HALF) => f64::NAN,
        _ => (1.0 + fraction) * 2_f64.powi(exponent - BIAS_OF_A_HALF),
    };

    sign * magnitude
}

fn drawn_in(bench: &mut Bench, display: &Display, format: Format) -> Vec<u8> {
    let shown_in = shown_into(&Canvas::of_pictures(&bench.device, format)).expect("a pipeline");
    let mut graph = Graph::new();

    let working = graph.picture(PICTURE, Format::FourFloats);
    let screen = graph.picture(PICTURE, format);
    let working = graph
        .fill(
            working,
            &bench.pattern,
            &Pattern {
                headroom: display.headroom,
            }
            .bytes(),
        )
        .picture();

    let shown = graph
        .fill(screen, &shown_in, &display.bytes())
        .reads(shown::bound::WORKING, working)
        .picture();
    let reading = graph.read(shown);
    let ran = bench.recorder.run(graph).expect("a graph that ran");

    ran.bytes(reading).to_vec()
}

fn widened_halves(bytes: &[u8]) -> Vec<[f64; 4]> {
    let (halves, _) = bytes.as_chunks::<BYTES_OF_A_HALF>();
    let (pixels, _) = halves.as_chunks::<HALVES_OF_A_PIXEL>();

    pixels
        .iter()
        .map(|pixel| pixel.map(|half| widened(u16::from_ne_bytes(half))))
        .collect()
}

fn drawn_in_halves(bench: &mut Bench, pixels: &ImageDescription) -> Vec<[f64; 4]> {
    let display = display_for(pixels).expect("a display");

    widened_halves(&drawn_in(bench, &display, Format::FourHalves))
}

fn drawn_in_bytes(bench: &mut Bench, display: &Display) -> Vec<[u8; 4]> {
    let bytes = drawn_in(bench, display, Format::FourBytes);

    bytes.as_chunks::<4>().0.to_vec()
}

fn a_dim_ramp() -> Display {
    Display {
        signal_of_reference_white: WHITE_OF_THE_DIM_RAMP,
        ..display_for(&ImageDescription::UNDESCRIBED).expect("a display")
    }
}

fn the_ramp_rows(drawn: &[[u8; 4]]) -> impl Iterator<Item = &[[u8; 4]]> {
    let width = PICTURE.width as usize;
    let first = PICTURE.height as usize / 3;

    drawn
        .chunks(width)
        .skip(first + 1)
        .take(PICTURE.height as usize / 3 - 2)
}

fn longest_flat_run(row: &[[u8; 4]]) -> usize {
    row[COLUMNS_BEFORE_THE_FIRST_CODE_IS_REACHED..]
        .chunk_by(|before, after| before[0] == after[0])
        .map(<[_]>::len)
        .max()
        .unwrap_or(0)
}

fn furthest_apart(drawn: &[[f32; 4]], predicted: &[Option<[f64; 3]>]) -> f64 {
    drawn
        .iter()
        .zip(predicted)
        .filter_map(|(drawn, predicted)| predicted.map(|predicted| (drawn, predicted)))
        .flat_map(|(drawn, predicted)| {
            (0..3).map(move |part| (f64::from(drawn[part]) - predicted[part]).abs())
        })
        .fold(0.0, f64::max)
}

#[test]
fn the_pattern_is_encoded_as_the_colour_arithmetic_predicts_for_every_kind_of_display() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    for pixels in [
        ImageDescription::UNDESCRIBED,
        piecewise(),
        kwin_sdr_display(),
        hdr(Transfer::Gamma22),
        hdr(Transfer::Pq),
        extended_linear(),
    ] {
        let drawn = bench.drawn(PICTURE, &pixels);
        let predicted = predicted(&pixels);

        let apart = furthest_apart(&drawn, &predicted);

        assert_eq!(drawn.len(), predicted.len());
        assert!(
            predicted.iter().flatten().count() * 100 >= predicted.len() * 99,
            "too little of the picture is compared"
        );
        assert!(
            apart < AS_CLOSE_AS_SINGLE_PRECISION_COMES,
            "{apart} apart for {pixels:?}"
        );
        assert!(
            drawn
                .iter()
                .all(|pixel| (pixel[3] - 1.0).abs() < f32::EPSILON)
        );
    }

    bench.heard_nothing();
}

#[test]
fn a_picture_encoded_for_another_display_is_told_apart() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let drawn = bench.drawn(PICTURE, &ImageDescription::UNDESCRIBED);

    for other in [
        piecewise(),
        kwin_sdr_display(),
        hdr(Transfer::Gamma22),
        hdr(Transfer::Pq),
        extended_linear(),
    ] {
        let apart = furthest_apart(&drawn, &predicted(&other));

        assert!(apart > 0.01, "only {apart} apart from {other:?}");
    }

    bench.heard_nothing();
}

#[test]
fn headroom_shows_as_a_ramp_that_goes_on_past_reference_white() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let pixels = hdr(Transfer::Gamma22);

    let drawn = bench.drawn(PICTURE, &pixels);
    let middle_row = (PICTURE.height / 2 * PICTURE.width) as usize;

    let ramp = &drawn[middle_row..middle_row + PICTURE.width as usize];
    let reference_white = pixels.transfer.encoded(250.0 / 1000.0) as f32;
    let peak = pixels.transfer.encoded(750.0 / 1000.0) as f32;

    assert!(ramp.windows(2).all(|pair| pair[1][0] >= pair[0][0]));
    assert!(ramp[0][0] < 0.01);
    assert!((ramp[ramp.len() - 1][0] - peak).abs() < 0.01);
    assert!(ramp.iter().any(|pixel| pixel[0] > reference_white + 0.1));

    bench.heard_nothing();
}

#[test]
fn extended_linear_is_written_into_half_floats_past_one_as_the_colour_arithmetic_predicts() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let pixels = extended_linear();

    let drawn = drawn_in_halves(&mut bench, &pixels);
    let predicted = predicted(&pixels);
    let middle_row = (PICTURE.height / 2 * PICTURE.width) as usize;

    let ramp = &drawn[middle_row..middle_row + PICTURE.width as usize];
    let brightest = ramp.iter().map(|pixel| pixel[0]).fold(0.0, f64::max);
    let signal_of_peak = peak_of(&pixels) / nits_of_one(&pixels);
    let worst = drawn
        .iter()
        .zip(&predicted)
        .filter_map(|(drawn, predicted)| predicted.map(|predicted| (drawn, predicted)))
        .flat_map(|(drawn, predicted)| {
            (0..3).map(move |part| (drawn[part] - predicted[part]).abs() / predicted[part].max(1.0))
        })
        .fold(0.0, f64::max);

    assert_eq!(drawn.len(), predicted.len());
    assert!(
        worst < AS_CLOSE_AS_HALF_PRECISION_COMES,
        "{worst} apart in proportion"
    );
    assert!(ramp.windows(2).all(|pair| pair[1][0] >= pair[0][0]));
    assert!(signal_of_peak > 1.0);
    assert!(brightest <= signal_of_peak, "{brightest}");
    assert!(brightest > signal_of_peak * NEARLY_ALL, "{brightest}");
    assert!(
        drawn
            .iter()
            .all(|pixel| pixel.iter().all(|part| part.is_finite()))
    );

    bench.heard_nothing();
}

#[test]
fn a_pipeline_is_refused_what_it_was_not_made_for() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let mut graph = Graph::new();

    let picture = graph.picture(PICTURE, Format::FourFloats);
    let filled = graph.fill(picture, &bench.pattern, &[0; 3]).picture();

    graph.read(filled);

    let too_few = bench.recorder.run(graph);
    let swapped = Pipeline::filling(
        &Canvas::of_pictures(&bench.device, Format::FourFloats),
        &pattern::PROGRAM,
        &pattern::FRAGMENT_MAIN,
        &pattern::VERTEX_MAIN,
    );

    assert!(
        matches!(
            too_few,
            Err(Error::PushedBytesDiffer {
                given: 3,
                wanted: 4
            })
        ),
        "{too_few:?}"
    );
    assert!(
        matches!(swapped, Err(Error::EntryNotInTheProgram { .. })),
        "{:?}",
        swapped.err()
    );

    bench.heard_nothing();
}

#[test]
fn a_dim_ramp_in_eight_bits_has_no_long_flat_run_once_dithered_and_has_one_when_not() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let plain = a_dim_ramp();

    let undithered = drawn_in_bytes(&mut bench, &plain);
    let dithered = drawn_in_bytes(&mut bench, &plain.dithered_in(Some(BITS_OF_A_BYTE), 0));

    let flattest_undithered = the_ramp_rows(&undithered)
        .map(longest_flat_run)
        .max()
        .expect("rows");
    let flattest_dithered = the_ramp_rows(&dithered)
        .map(longest_flat_run)
        .max()
        .expect("rows");

    assert!(
        flattest_undithered > LONGEST_RUN_OF_A_DITHERED_RAMP,
        "{flattest_undithered}"
    );
    assert!(
        flattest_dithered <= LONGEST_RUN_OF_A_DITHERED_RAMP,
        "{flattest_dithered}"
    );

    bench.heard_nothing();
}

#[test]
fn a_dithered_ramp_keeps_the_mean_of_every_block_within_half_a_step_of_what_it_should_be() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let display = a_dim_ramp().dithered_in(Some(BITS_OF_A_BYTE), A_FRAME_OF_ANY_NUMBER);

    let drawn = drawn_in_bytes(&mut bench, &display);
    let slope = f64::from(display.signal_of_reference_white).powf(1.0 / PERCEPTUAL_POWER);
    let rows: Vec<&[[u8; 4]]> = the_ramp_rows(&drawn).collect();

    for first in (0..PICTURE.width as usize).step_by(COLUMNS_OF_A_BLOCK) {
        let columns = first..first + COLUMNS_OF_A_BLOCK;
        let codes: Vec<f64> = rows
            .iter()
            .flat_map(|row| row[columns.clone()].iter())
            .map(|pixel| f64::from(pixel[0]))
            .collect();

        let middle = (first as f64 + COLUMNS_OF_A_BLOCK as f64 / 2.0) / f64::from(PICTURE.width);
        let wanted = middle * slope / BYTE_STEP;
        let mean = codes.iter().sum::<f64>() / codes.len() as f64;

        assert!(
            (mean - wanted).abs() < 0.5,
            "block at {first}: mean {mean} against {wanted}"
        );
    }

    bench.heard_nothing();
}

#[test]
fn black_stays_black_and_white_stays_white_under_dither() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let display = display_for(&ImageDescription::UNDESCRIBED)
        .expect("a display")
        .dithered_in(Some(BITS_OF_A_BYTE), A_FRAME_OF_ANY_NUMBER);

    let drawn = drawn_in_bytes(&mut bench, &display);
    let width = PICTURE.width as usize;
    let steps = GREY_STEPS as usize;

    let greys = &drawn[..width * PICTURE.height as usize / 3];

    let darkest = &greys[..width / steps - 1];
    let brightest = &greys[width - width / steps + 1..width];

    assert!(
        darkest
            .iter()
            .all(|pixel| pixel[..3].iter().all(|code| *code == 0))
    );
    assert!(
        brightest
            .iter()
            .all(|pixel| pixel[..3].iter().all(|code| *code == u8::MAX))
    );
    assert!(drawn.iter().all(|pixel| pixel[3] == u8::MAX));

    bench.heard_nothing();
}

#[test]
fn a_target_that_is_not_quantised_is_drawn_as_it_would_be_with_no_dither_in_any_frame() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let plain = a_dim_ramp();

    let undithered = drawn_in(&mut bench, &plain, Format::FourHalves);
    let meant_for_floats = drawn_in(
        &mut bench,
        &plain.dithered_in(None, A_FRAME_OF_ANY_NUMBER),
        Format::FourHalves,
    );

    assert_eq!(undithered, meant_for_floats);
    assert!(
        widened_halves(&undithered)
            .windows(2)
            .any(|pair| pair[0] != pair[1])
    );

    bench.heard_nothing();
}

#[test]
fn dither_changes_from_one_frame_to_the_next() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let display = a_dim_ramp();

    let first = drawn_in_bytes(&mut bench, &display.dithered_in(Some(BITS_OF_A_BYTE), 1));
    let second = drawn_in_bytes(&mut bench, &display.dithered_in(Some(BITS_OF_A_BYTE), 2));
    let again = drawn_in_bytes(&mut bench, &display.dithered_in(Some(BITS_OF_A_BYTE), 1));

    assert_ne!(first, second);
    assert_eq!(first, again);

    bench.heard_nothing();
}
