use std::{env, path::PathBuf, time::Duration};

use laurus_platform::Size;
use laurus_vk::{
    Brand, Compute, Error, Format, Graph, Rendered, Upscaled, Upscaler, Upscaling, parts_of,
};

use crate::{
    Bench, gpu_is_skipped,
    shaders::{Slats, Step, follow, slats},
};

const RENDERED: Size = Size {
    width: 320,
    height: 180,
};
const SHOWN: Size = Size {
    width: 640,
    height: 360,
};
const SAMPLES_ACROSS_A_PIXEL: u16 = 4;
const PIXELS_LEFT_OUT_AT_THE_RIM: u32 = 32;
const FRAMES: u32 = 32;
const A_FRAME: Duration = Duration::from_micros(16_667);

const fn variable_of(brand: Brand) -> &'static str {
    match brand {
        Brand::Fsr => "LAURUS_FSR",
        Brand::Xess => "LAURUS_XESS",
        Brand::Dlss => "LAURUS_DLSS",
    }
}

const fn folder_of(brand: Brand) -> &'static str {
    match brand {
        Brand::Fsr => "laurus/fsr",
        Brand::Xess => "laurus/xess",
        Brand::Dlss => "laurus/dlss",
    }
}

fn folder(brand: Brand) -> Option<PathBuf> {
    let folder = env::var_os(variable_of(brand))
        .map(PathBuf::from)
        .or_else(|| {
            let data = env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".local/share")))?;

            Some(data.join(folder_of(brand)))
        })?;

    parts_of(brand)
        .all(|part| folder.join(part).is_file())
        .then_some(folder)
}

fn upscaler_of(bench: &Bench, brand: Brand) -> Option<Upscaler> {
    let Some(folder) = folder(brand) else {
        eprintln!(
            "passed over: {brand} is in neither {} nor the person's data folder",
            variable_of(brand)
        );

        return None;
    };

    match Upscaler::open(&bench.device, brand, &folder) {
        Ok(upscaler) => Some(upscaler),

        Err(
            Error::DeviceCannotUpscale { .. }
            | Error::NoUpscalerThatLearned
            | Error::DriverWithoutNgx
            | Error::NotFitForDlss { .. }
            | Error::DriverTooOldForDlss { .. },
        ) => {
            eprintln!("passed over: this device does not run {brand}");

            None
        }

        Err(wrong) => panic!("{wrong:?}"),
    }
}

fn halton(index: u32, base: u32) -> f32 {
    let mut index = index;
    let mut share = 1.0;
    let mut sum = 0.0;

    while index > 0 {
        share /= base as f32;
        sum += share * (index % base) as f32;
        index /= base;
    }

    sum
}

fn slats_of(bench: &Bench) -> Compute {
    Compute::new(&bench.device, &slats::PROGRAM, &slats::COMPUTE_MAIN).expect("a pipeline of slats")
}

fn told_of(jitter: [f32; 2], starts_over: bool) -> Upscaled {
    Upscaled {
        jitter,
        since_the_last: A_FRAME,
        exposed: 1.0,
        near: 0.02,
        field_of_view_down: 1.0,
        starts_over,
    }
}

fn drawn<'a>(
    graph: &mut Graph<'a>,
    slats: &'a Compute,
    blank: Rendered,
    pushed: &Slats,
) -> Rendered {
    let mut pass = graph.compute(slats, RENDERED, &pushed.bytes());

    Rendered {
        light: pass.writes(slats::bound::LIGHT, blank.light),
        depth: pass.writes(slats::bound::DEPTH, blank.depth),
        motion: pass.writes(slats::bound::MOTION, blank.motion),
    }
}

#[derive(Clone, Copy)]
struct Told {
    jitter: f32,
    motion: f32,
}

const RIGHT: Told = Told {
    jitter: 1.0,
    motion: 1.0,
};

fn is_lit(across: f32, down: f32) -> bool {
    (across * 150.0 + down * 40.0).rem_euclid(1.0) < 0.5
}

fn truth(x: u32, y: u32, moved: [f32; 2]) -> f32 {
    let parts = SAMPLES_ACROSS_A_PIXEL;
    let middle = |part: u16| (f32::from(part) + 0.5) / f32::from(parts);

    let lit = (0..parts * parts)
        .filter(|part| {
            let across = (x as f32 + middle(part % parts)) / SHOWN.width as f32 - moved[0];
            let down = (y as f32 + middle(part / parts)) / SHOWN.height as f32 - moved[1];

            is_lit(across, down)
        })
        .count();

    0.1 + 0.9 * lit as f32 / f32::from(parts * parts)
}

fn error_of(bench: &mut Bench, upscaler: &Upscaler, pixels_a_frame: [f32; 2], told: Told) -> f32 {
    let slatted = slats_of(bench);
    let copied =
        Compute::new(&bench.device, &follow::PROGRAM, &follow::COMPUTE_MAIN).expect("a pipeline");
    let upscaling = Upscaling::new(upscaler, SHOWN, RENDERED).expect("an upscaling");
    let size = [RENDERED.width as f32, RENDERED.height as f32];

    let mut read = Vec::new();
    let mut moved = [0.0; 2];

    for frame in 0..FRAMES {
        let jitter = [
            halton(frame % 32 + 1, 2) - 0.5,
            halton(frame % 32 + 1, 3) - 0.5,
        ];

        moved = [0, 1].map(|axis| pixels_a_frame[axis] * frame as f32 / size[axis]);

        let mut graph = Graph::new();

        let blank = Rendered {
            light: graph.picture(RENDERED, Format::FourHalves),
            depth: graph.picture(RENDERED, Format::OneFloat),
            motion: graph.picture(RENDERED, Format::TwoHalves),
        };
        let pushed = Slats {
            moved,
            jitter,
            motion: pixels_a_frame.map(|pixels| -pixels * told.motion),
            away: 0.02 / 5.0,
        };

        let rendered = drawn(&mut graph, &slatted, blank, &pushed);
        let into = graph.picture(SHOWN, Format::FourHalves);

        let upscaled = graph.upscale(
            &upscaling,
            rendered,
            into,
            told_of(jitter.map(|pixels| pixels * told.jitter), frame == 0),
        );

        let wide = graph.picture(SHOWN, Format::FourFloats);
        let mut pass = graph.compute(&copied, SHOWN, &Step { by: [0.0; 4] }.bytes());

        pass.reads(follow::bound::BEFORE, upscaled);

        let wide = pass.writes(follow::bound::AFTER, wide);
        let reading = graph.read(wide);

        read = bench
            .recorder
            .run(graph)
            .expect("a graph that ran")
            .pixels(reading);
    }

    let rim = PIXELS_LEFT_OUT_AT_THE_RIM;
    let inner = || {
        (rim..SHOWN.height - rim).flat_map(move |y| (rim..SHOWN.width - rim).map(move |x| (x, y)))
    };
    let sum: f32 = inner()
        .map(|(x, y)| {
            let [red, ..] = read[(y * SHOWN.width + x) as usize];

            (red - truth(x, y, moved)).abs()
        })
        .sum();

    sum / inner().count() as f32
}

fn refuses_what_it_does_not_take(brand: Brand) {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let Some(upscaler) = upscaler_of(&bench, brand) else {
        return;
    };
    let upscaling = Upscaling::new(&upscaler, RENDERED, RENDERED).expect("an upscaling");

    for (light_in, shown) in [(Format::FourFloats, RENDERED), (Format::FourHalves, SHOWN)] {
        let slatted = slats_of(&bench);
        let mut graph = Graph::new();

        let blank = Rendered {
            light: graph.picture(RENDERED, light_in),
            depth: graph.picture(RENDERED, Format::OneFloat),
            motion: graph.picture(RENDERED, Format::TwoHalves),
        };
        let rendered = drawn(
            &mut graph,
            &slatted,
            blank,
            &Slats {
                moved: [0.0; 2],
                jitter: [0.0; 2],
                motion: [0.0; 2],
                away: 0.004,
            },
        );
        let into = graph.picture(shown, Format::FourHalves);

        let upscaled = graph.upscale(&upscaling, rendered, into, told_of([0.0; 2], true));

        if light_in == Format::FourHalves {
            graph.read(upscaled);
        }

        let refused = bench.recorder.run(graph).map(|_| ());

        match light_in {
            Format::FourFloats => {
                assert!(
                    matches!(refused, Err(Error::NotUpscaledFrom)),
                    "{refused:?}"
                );
            }

            _ => {
                assert!(
                    matches!(refused, Err(Error::UpscaledPastItsSize { .. })),
                    "{refused:?}"
                );
            }
        }
    }

    bench.heard_nothing();
}

#[test]
fn a_graph_that_upscales_what_an_upscaler_does_not_take_is_refused() {
    refuses_what_it_does_not_take(Brand::Fsr);
}

#[test]
fn a_graph_that_upscales_what_xess_does_not_take_is_refused() {
    refuses_what_it_does_not_take(Brand::Xess);
}

#[test]
fn a_graph_that_upscales_what_dlss_does_not_take_is_refused() {
    refuses_what_it_does_not_take(Brand::Dlss);
}

fn makes_slats_whole(brand: Brand, version: &str) {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let Some(upscaler) = upscaler_of(&bench, brand) else {
        return;
    };

    let told = upscaler.version().expect("a version");

    assert!(told.starts_with(version), "{told}");

    for (pixels_a_frame, wrong) in [
        (
            [0.0; 2],
            Told {
                jitter: -1.0,
                ..RIGHT
            },
        ),
        (
            [1.5, 0.75],
            Told {
                motion: -1.0,
                ..RIGHT
            },
        ),
    ] {
        let right = error_of(&mut bench, &upscaler, pixels_a_frame, RIGHT);
        let wrong = error_of(&mut bench, &upscaler, pixels_a_frame, wrong);

        assert!(right < 0.16, "{pixels_a_frame:?}: {right}");
        assert!(
            wrong > right * 2.0,
            "{pixels_a_frame:?}: {wrong} against {right}"
        );
    }

    bench.device.wait_until_idle().expect("an idle device");
    bench.heard_nothing();
}

#[test]
fn slats_at_half_the_size_are_made_whole_still_and_moving() {
    makes_slats_whole(Brand::Fsr, "4.");
}

#[test]
fn slats_at_half_the_size_are_made_whole_by_xess_still_and_moving() {
    makes_slats_whole(Brand::Xess, "2.");
}

#[test]
fn slats_at_half_the_size_are_made_whole_by_dlss_still_and_moving() {
    makes_slats_whole(Brand::Dlss, "310.9.16");
}
