use std::{env, path::PathBuf, time::Duration};

use laurus_platform::Size;
use laurus_vk::{
    Brand, Compute, Error, Format, Generable, Generated, Generation, Generator, Graph, Upscaled,
    parts_of, parts_that_generate_frames,
};

use crate::{
    Bench, gpu_is_skipped,
    shaders::{Slats, Step, follow, slats},
};

const FOLDER: &str = "LAURUS_FSR";
const SHOWN: Size = Size {
    width: 640,
    height: 360,
};
const FRAMES: u32 = 12;
const PIXELS_A_FRAME: f32 = 2.0;
const PIXELS_LEFT_OUT_AT_THE_RIM: u32 = 32;
const A_FRAME: Duration = Duration::from_micros(16_667);
const AWAY: f32 = 0.004;

fn folder() -> Option<PathBuf> {
    let folder = env::var_os(FOLDER).map(PathBuf::from).or_else(|| {
        let data = env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".local/share")))?;

        Some(data.join("laurus/fsr"))
    })?;

    parts_of(Brand::Fsr)
        .chain(parts_that_generate_frames())
        .all(|part| folder.join(part).is_file())
        .then_some(folder)
}

fn generator_of(bench: &Bench) -> Option<Generator> {
    let Some(folder) = folder() else {
        eprintln!(
            "passed over: AMD's FSR frame generation is in neither {FOLDER} nor the person's data folder"
        );

        return None;
    };

    match Generator::open(&bench.device, &folder) {
        Ok(generator) => Some(generator),

        Err(
            Error::NoGenerator
            | Error::GenerationRefused { .. }
            | Error::DeviceCannotUpscale { .. },
        ) => {
            eprintln!("passed over: this device runs no version of AMD's FSR frame generation");

            None
        }

        Err(wrong) => panic!("{wrong:?}"),
    }
}

fn told_of(starts_over: bool) -> Generated {
    Generated {
        upscaled: Upscaled {
            jitter: [0.0; 2],
            since_the_last: A_FRAME,
            exposed: 1.0,
            near: 0.02,
            field_of_view_down: 1.0,
            starts_over,
        },
        brightest: 1.0,
        forward: [0.0, 0.0, -1.0],
        up: [0.0, 1.0, 0.0],
        right: [1.0, 0.0, 0.0],
    }
}

fn red_at(x: u32, y: u32, moved: f32) -> f32 {
    let across = (x as f32 + 0.5) / SHOWN.width as f32 - moved / SHOWN.width as f32;
    let down = (y as f32 + 0.5) / SHOWN.height as f32;

    if (across * 150.0 + down * 40.0).rem_euclid(1.0) < 0.5 {
        1.0
    } else {
        0.1
    }
}

fn apart_from(read: &[[f32; 4]], moved: f32) -> f32 {
    let rim = PIXELS_LEFT_OUT_AT_THE_RIM;
    let inner = || {
        (rim..SHOWN.height - rim).flat_map(move |y| (rim..SHOWN.width - rim).map(move |x| (x, y)))
    };
    let sum: f32 = inner()
        .map(|(x, y)| (read[(y * SHOWN.width + x) as usize][0] - red_at(x, y, moved)).abs())
        .sum();

    sum / inner().count() as f32
}

fn slatted<'a>(graph: &mut Graph<'a>, slats: &'a Compute, moved: f32) -> Generable {
    let blank = [
        graph.picture(SHOWN, Format::FourHalves),
        graph.picture(SHOWN, Format::OneFloat),
        graph.picture(SHOWN, Format::TwoHalves),
    ];
    let pushed = Slats {
        moved: [moved / SHOWN.width as f32, 0.0],
        jitter: [0.0; 2],
        motion: [-PIXELS_A_FRAME, 0.0],
        away: AWAY,
    };
    let mut pass = graph.compute(slats, SHOWN, &pushed.bytes());

    Generable {
        shown: pass.writes(slats::bound::LIGHT, blank[0]),
        depth: pass.writes(slats::bound::DEPTH, blank[1]),
        motion: pass.writes(slats::bound::MOTION, blank[2]),
    }
}

#[test]
fn a_frame_generated_between_two_is_far_nearer_the_middle_than_either() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let Some(generator) = generator_of(&bench) else {
        return;
    };

    let generation = Generation::new(&generator, SHOWN, SHOWN).expect("a generation");
    let slats = Compute::new(&bench.device, &slats::PROGRAM, &slats::COMPUTE_MAIN)
        .expect("a pipeline of slats");
    let copied =
        Compute::new(&bench.device, &follow::PROGRAM, &follow::COMPUTE_MAIN).expect("a pipeline");

    let mut read = Vec::new();

    for frame in 0..FRAMES {
        let mut graph = Graph::new();

        let from = slatted(&mut graph, &slats, PIXELS_A_FRAME * frame as f32);
        let into = graph.picture(SHOWN, Format::FourHalves);

        let generated = graph.generate(&generation, from, into, told_of(frame == 0));

        let wide = graph.picture(SHOWN, Format::FourFloats);
        let mut pass = graph.compute(&copied, SHOWN, &Step { by: [0.0; 4] }.bytes());

        pass.reads(follow::bound::BEFORE, generated);

        let wide = pass.writes(follow::bound::AFTER, wide);
        let reading = graph.read(wide);

        read = bench
            .recorder
            .run(graph)
            .expect("a graph that ran")
            .pixels(reading);
    }

    let last = PIXELS_A_FRAME * (FRAMES - 1) as f32;

    let from_the_middle = apart_from(&read, last - PIXELS_A_FRAME / 2.0);
    let from_the_last = apart_from(&read, last);
    let from_the_one_before = apart_from(&read, last - PIXELS_A_FRAME);

    assert_eq!(generation.frames_generated(), u64::from(FRAMES));
    assert!(
        from_the_middle < from_the_last.min(from_the_one_before) / 10.0,
        "{from_the_middle} from the middle, {from_the_last} from the last, \
         {from_the_one_before} from the one before"
    );

    bench.heard_nothing();
}

#[test]
fn a_graph_that_generates_from_what_a_generation_does_not_take_is_refused() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let Some(generator) = generator_of(&bench) else {
        return;
    };

    let generation = Generation::new(&generator, SHOWN, SHOWN).expect("a generation");
    let slats = Compute::new(&bench.device, &slats::PROGRAM, &slats::COMPUTE_MAIN)
        .expect("a pipeline of slats");

    let mut graph = Graph::new();

    let from = slatted(&mut graph, &slats, 0.0);
    let into = graph.picture(SHOWN, Format::FourFloats);

    let generated = graph.generate(&generation, from, into, told_of(true));

    graph.read(generated);

    let refused = bench.recorder.run(graph).map(|_| ());

    assert!(
        matches!(refused, Err(Error::NotGeneratedFrom)),
        "{refused:?}"
    );
    assert_eq!(generation.frames_generated(), 0);

    bench.heard_nothing();
}
