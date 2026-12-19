use laurus_color::{ImageDescription, Luminances, Primaries, Transfer};
use laurus_platform::Size;
use laurus_render::{
    developed_into, display_for,
    shaders::{Pattern, developed},
};
use laurus_vk::{Canvas, Format, Graph, Sampler};

use crate::{Bench, gpu_is_skipped};

const PICTURE: Size = Size {
    width: 330,
    height: 90,
};
const ONE_NUMBER: Size = Size {
    width: 1,
    height: 1,
};
const HEADROOM_WITH_ONE_IN_THE_MIDDLE: f32 = 4.594_793;
const BRIGHT: f32 = 40.0;
const RAMP: usize = 45;
const PURE: [usize; 3] = [64, 74, 84];

fn developed(bench: &mut Bench, pixels: &ImageDescription) -> Vec<[f64; 3]> {
    let pipeline = developed_into(&Canvas::of_pictures(&bench.device, Format::FourFloats))
        .expect("a pipeline");
    let display = display_for(pixels).expect("a display");
    let mut graph = Graph::new();

    let [light, metered] = [
        (PICTURE, BRIGHT),
        (ONE_NUMBER, HEADROOM_WITH_ONE_IN_THE_MIDDLE),
    ]
    .map(|(size, headroom)| {
        let blank = graph.picture(size, Format::FourFloats);

        graph
            .fill(blank, &bench.pattern, &Pattern { headroom }.bytes())
            .picture()
    });
    let blank = graph.picture(PICTURE, Format::FourFloats);

    let shown = graph
        .fill(blank, &pipeline, &display.bytes())
        .reads(developed::bound::WORKING, light)
        .reads(developed::bound::METERED, metered)
        .reads(developed::bound::GLARE, light)
        .samples_with(developed::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge)
        .picture();
    let reading = graph.read(shown);

    bench
        .recorder
        .run(graph)
        .expect("a graph that ran")
        .pixels(reading)
        .into_iter()
        .map(|[red, green, blue, _]| {
            [red, green, blue].map(|part| pixels.transfer.decoded(f64::from(part)))
        })
        .collect()
}

fn displays() -> [ImageDescription; 2] {
    [
        ImageDescription::UNDESCRIBED,
        ImageDescription {
            primaries: Primaries::BT2020,
            transfer: Transfer::Pq,
            luminances: Luminances {
                minimum: 0.005,
                maximum: 1000.0,
                reference: 200.0,
            },
            target: None,
        },
    ]
}

fn at(pixels: &[[f64; 3]], line: usize, column: usize) -> [f64; 3] {
    pixels[line * PICTURE.width as usize + column]
}

#[test]
fn brighter_light_is_never_shown_darker_and_never_past_the_peak() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    for (display, peak) in displays().into_iter().zip([1.0, 0.1]) {
        let pixels = developed(&mut bench, &display);
        let ramp = (0..PICTURE.width as usize)
            .map(|column| at(&pixels, RAMP, column))
            .collect::<Vec<_>>();

        assert!(
            ramp.iter().all(|pixel| {
                (pixel[0] - pixel[1]).abs() < 1e-4 && (pixel[2] - pixel[1]).abs() < 1e-4
            }),
            "a grey took on a hue"
        );
        assert!(
            ramp.windows(2)
                .all(|pair| pair[1][1] >= pair[0][1] - peak * 1e-4)
        );

        let brightest = ramp.last().expect("a ramp")[1];

        assert!(
            (peak * 0.97..=peak * 1.001).contains(&brightest),
            "{brightest} of {peak}"
        );
    }

    bench.heard_nothing();
}

#[test]
fn colour_past_the_gamut_of_the_display_is_drawn_in_and_not_cut_off() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let pixels = developed(&mut bench, &ImageDescription::UNDESCRIBED);

    for (primary, column) in [(0, 55), (1, 165), (2, 275)] {
        let [narrow, wider, widest] = PURE.map(|line| at(&pixels, line, column));
        let strongest =
            |pixel: [f64; 3]| (0..3).all(|part| part == primary || pixel[part] < pixel[primary]);

        for pixel in [narrow, wider, widest] {
            assert!(strongest(pixel), "{pixel:?}");
            assert!(pixel.iter().all(|part| (0.0..=1.0).contains(part)));
        }

        assert_ne!(narrow, widest);
    }

    bench.heard_nothing();
}
