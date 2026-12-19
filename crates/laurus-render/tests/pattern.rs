use laurus_color::{Chromaticity, ImageDescription, Luminances, Primaries, Transfer, Volume};
use laurus_platform::Size;
use laurus_render::{display_for, shaders::pattern};
use laurus_vk::{Device, Error, Instance, Pipeline, Target, Validation};

use crate::gpu_is_skipped;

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

fn piecewise() -> ImageDescription {
    ImageDescription {
        transfer: Transfer::Srgb,
        ..ImageDescription::UNDESCRIBED
    }
}

fn headroom_of(pixels: &ImageDescription) -> f64 {
    let brightest_encodable = match pixels.transfer {
        Transfer::Pq => Transfer::PQ_PEAK_NITS,
        Transfer::Linear | Transfer::Srgb | Transfer::Gamma22 => pixels.luminances.maximum,
    };
    let peak = pixels.peak().min(brightest_encodable);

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
    let brightest_encodable = match pixels.transfer {
        Transfer::Pq => Transfer::PQ_PEAK_NITS,
        Transfer::Linear | Transfer::Srgb | Transfer::Gamma22 => pixels.luminances.maximum,
    };
    let peak = pixels.peak().min(brightest_encodable);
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

struct Bench {
    pipeline: Pipeline,
    target: Target,
    instance: Instance,
}

impl Bench {
    fn set_up() -> Self {
        let instance =
            Instance::new(c"laurus-render tests", Validation::Required).expect("an instance");
        let device = Device::open(&instance).expect("a device that can trace rays");

        let target = Target::new(&device, PICTURE).expect("a target");
        let pipeline = Pipeline::filling(
            &target.canvas(),
            &pattern::PROGRAM,
            &pattern::VERTEX_MAIN,
            &pattern::FRAGMENT_MAIN,
        )
        .expect("a pipeline");

        Self {
            pipeline,
            target,
            instance,
        }
    }

    fn drawn_for(&mut self, pixels: &ImageDescription) -> Vec<[f32; 4]> {
        let display = display_for(pixels).expect("a display");

        self.target
            .fill(&self.pipeline, &display.bytes())
            .expect("a picture read back")
    }

    fn heard_nothing(&self) {
        let complaints = self.instance.complaints();

        assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
    }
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
    ] {
        let drawn = bench.drawn_for(&pixels);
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

    let drawn = bench.drawn_for(&ImageDescription::UNDESCRIBED);

    for other in [
        piecewise(),
        kwin_sdr_display(),
        hdr(Transfer::Gamma22),
        hdr(Transfer::Pq),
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

    let drawn = bench.drawn_for(&pixels);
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
fn a_pipeline_is_refused_what_it_was_not_made_for() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let too_few = bench.target.fill(&bench.pipeline, &[0; 3]);
    let swapped = Pipeline::filling(
        &bench.target.canvas(),
        &pattern::PROGRAM,
        &pattern::FRAGMENT_MAIN,
        &pattern::VERTEX_MAIN,
    );

    assert!(
        matches!(
            too_few,
            Err(Error::PushedBytesDiffer {
                given: 3,
                wanted: 52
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
