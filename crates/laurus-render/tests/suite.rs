mod graph;
mod memory;
mod pattern;

use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_render::{display_for, shaders::pattern as program};
use laurus_vk::{Device, Graph, Instance, Pipeline, Recorder, Validation};

pub const GPU: &str = "LAURUS_GPU";

const SKIPPED: &str = "skip";

pub fn gpu_is_skipped() -> bool {
    std::env::var(GPU).as_deref() == Ok(SKIPPED)
}

pub fn encoding(pixels: &ImageDescription) -> Vec<u8> {
    display_for(pixels).expect("a display").bytes().to_vec()
}

pub fn pattern_through(recorder: &Recorder) -> Pipeline {
    Pipeline::filling(
        &recorder.canvas(),
        &program::PROGRAM,
        &program::VERTEX_MAIN,
        &program::FRAGMENT_MAIN,
    )
    .expect("a pipeline")
}

pub struct Bench {
    pub recorder: Recorder,
    pub pipeline: Pipeline,
    pub device: Device,
    pub instance: Instance,
}

impl Bench {
    pub fn set_up() -> Self {
        let instance =
            Instance::new(c"laurus-render tests", Validation::Required).expect("an instance");
        let device = Device::open(&instance).expect("a device that can trace rays");

        let recorder = Recorder::new(&device).expect("a recorder");
        let pipeline = pattern_through(&recorder);

        Self {
            recorder,
            pipeline,
            device,
            instance,
        }
    }

    pub fn another_recorder(&self) -> Recorder {
        Recorder::new(&self.device).expect("a recorder")
    }

    pub fn drawn(&mut self, size: Size, pixels: &ImageDescription) -> Vec<[f32; 4]> {
        let pushed = encoding(pixels);
        let mut graph = Graph::new();

        let picture = graph.picture(size);
        let filled = graph.fill(picture, &self.pipeline, &pushed);
        let reading = graph.read(filled);

        self.recorder
            .run(graph)
            .expect("a graph that ran")
            .pixels(reading)
            .to_vec()
    }

    pub fn heard_nothing(&self) {
        let complaints = self.instance.complaints();

        assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
    }
}
