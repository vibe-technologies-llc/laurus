mod account;
mod binding;
mod compiled;
mod device;
mod films;
mod generating;
mod geometry;
mod keeping;
mod ledger;
mod measuring;
mod memory;
mod sharing;
#[path = "../../laurus-asset/src/block/tests/specified.rs"]
#[expect(dead_code)]
mod specified;
mod unpacking;
mod upscaling;

#[expect(dead_code)]
mod shaders {
    include!(concat!(env!("OUT_DIR"), "/shaders.rs"));
}

use laurus_platform::Size;
use laurus_vk::{
    Canvas, Compute, Device, Format, Graph, Instance, Picture, Pipeline, Recorder, Validation,
};

pub const GPU: &str = "LAURUS_GPU";

const SKIPPED: &str = "skip";

pub fn gpu_is_skipped() -> bool {
    std::env::var(GPU).as_deref() == Ok(SKIPPED)
}

pub struct Bench {
    pub recorder: Recorder,
    pub flat: Pipeline,
    pub grow: Compute,
    pub device: Device,
    pub instance: Instance,
}

impl Bench {
    pub fn set_up() -> Self {
        Self::on(Device::open)
    }

    pub fn with_one_queue() -> Self {
        Self::on(Device::open_with_one_queue)
    }

    fn on(open: impl FnOnce(&Instance) -> laurus_vk::Result<Device>) -> Self {
        let instance = Instance::new(c"laurus-vk tests", Validation::RequiredOfShadersToo)
            .expect("an instance");
        let device = open(&instance).expect("a device that can trace rays");

        Self {
            recorder: Recorder::new(&device).expect("a recorder"),
            flat: Pipeline::filling(
                &Canvas::of_pictures(&device, Format::FourFloats),
                &shaders::flat::PROGRAM,
                &shaders::flat::VERTEX_MAIN,
                &shaders::flat::FRAGMENT_MAIN,
            )
            .expect("a pipeline"),
            grow: Compute::new(
                &device,
                &shaders::grow::PROGRAM,
                &shaders::grow::COMPUTE_MAIN,
            )
            .expect("a pipeline"),
            device,
            instance,
        }
    }

    pub fn heard_nothing(&self) {
        let complaints = self.instance.complaints();

        assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
    }
}

pub fn filled<'a>(
    graph: &mut Graph<'a>,
    with: &'a Pipeline,
    size: Size,
    colour: [f32; 4],
) -> Picture {
    let picture = graph.picture(size, Format::FourFloats);

    graph
        .fill(picture, with, &shaders::Flat { colour }.bytes())
        .picture()
}

pub fn grown<'a>(
    graph: &mut Graph<'a>,
    with: &'a Compute,
    size: Size,
    from: Picture,
    by: [f32; 4],
) -> Picture {
    let mut pass = graph.compute(with, size, &[]);

    pass.is_given(
        shaders::grow::bound::GROWTH,
        &shaders::Growth { by }.bytes(),
    );
    pass.writes_upon(shaders::grow::bound::GROWN, from)
}
