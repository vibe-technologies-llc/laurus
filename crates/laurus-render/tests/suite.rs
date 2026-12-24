mod accounted;
mod atmosphere;
mod beyond;
mod clear;
mod closed;
mod clouds;
mod cobbled;
mod coded;
mod crowded;
mod crowds;
mod culled;
mod decals;
mod developing;
mod dressing;
mod edges;
mod effects;
mod eyes;
mod fabric;
mod footage;
mod glanced;
mod glass;
mod graded;
mod grain_look;
mod grained;
mod graph;
mod ground;
mod holed;
mod leaking;
mod leaves;
mod lensed;
mod lighting;
mod many;
mod memory;
mod metal;
mod metering;
mod morphing;
mod murk;
mod overlay;
mod particles;
mod pattern;
mod patterned;
mod pictured;
mod plumbed;
mod polished;
mod posing;
mod probed;
mod projecting;
mod rasterized;
mod rays;
mod reconstructing;
mod seeping;
mod shafted;
mod shaping;
mod slivers;
mod smeared;
mod stained;
mod starting;
mod staying;
mod streaming;
mod strikes;
mod upscaling;
mod waiting;
mod water;
mod weather;
mod wires;
mod withholding;
mod worn;

use std::{
    env, fs,
    path::PathBuf,
    process,
    sync::atomic::{AtomicUsize, Ordering},
};

use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_render::{
    display_for, pattern_into,
    shaders::{Pattern, shown},
    shown_into,
};
use laurus_vk::{Canvas, Device, Format, Graph, Instance, Pipeline, Recorder, Validation};

pub const GPU: &str = "LAURUS_GPU";

const SKIPPED: &str = "skip";

pub fn gpu_is_skipped() -> bool {
    env::var(GPU).as_deref() == Ok(SKIPPED)
}

pub struct Bench {
    pub recorder: Recorder,
    pub pattern: Pipeline,
    pub shown: Pipeline,
    pub device: Device,
    pub instance: Instance,
}

impl Bench {
    pub fn set_up() -> Self {
        let instance =
            Instance::new(c"laurus-render tests", Validation::Required).expect("an instance");
        let device = Device::open(&instance).expect("a device that can trace rays");
        let canvas = Canvas::of_pictures(&device, Format::FourFloats);

        Self {
            recorder: Recorder::new(&device).expect("a recorder"),
            pattern: pattern_into(&canvas).expect("a pipeline"),
            shown: shown_into(&canvas).expect("a pipeline"),
            device,
            instance,
        }
    }

    pub fn another_recorder(&self) -> Recorder {
        Recorder::new(&self.device).expect("a recorder")
    }

    pub fn painted(&mut self, size: Size, headroom: f32) -> Vec<[f32; 4]> {
        let mut graph = Graph::new();

        let picture = graph.picture(size, Format::FourFloats);
        let filled = graph
            .fill(picture, &self.pattern, &Pattern { headroom }.bytes())
            .picture();
        let reading = graph.read(filled);

        self.recorder
            .run(graph)
            .expect("a graph that ran")
            .pixels(reading)
    }

    pub fn drawn(&mut self, size: Size, pixels: &ImageDescription) -> Vec<[f32; 4]> {
        let display = display_for(pixels).expect("a display");
        let pattern = Pattern {
            headroom: display.headroom,
        };
        let mut graph = Graph::new();

        let working = graph.picture(size, Format::FourFloats);
        let screen = graph.picture(size, Format::FourFloats);
        let working = graph
            .fill(working, &self.pattern, &pattern.bytes())
            .picture();

        let shown = graph
            .fill(screen, &self.shown, &display.bytes())
            .reads(shown::bound::WORKING, working)
            .picture();
        let reading = graph.read(shown);

        self.recorder
            .run(graph)
            .expect("a graph that ran")
            .pixels(reading)
    }

    pub fn heard_nothing(&self) {
        let complaints = self.instance.complaints();

        assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
    }
}

pub fn scratch() -> PathBuf {
    static SCRATCHES: AtomicUsize = AtomicUsize::new(0);

    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "render-{}-{}",
        process::id(),
        SCRATCHES.fetch_add(1, Ordering::Relaxed)
    ));

    fs::create_dir_all(&folder).expect("a scratch folder");

    folder
}
