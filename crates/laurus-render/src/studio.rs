use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_vk::{Canvas, Format, Graph, Kept, Pipeline, Recorder};

use crate::{
    display::display_seen_under,
    error::{Error, Result},
    eye::{Eye, Shot},
    gpu::Gpu,
    painter::{ONE_NUMBER, Painter},
    renderer::developed_into,
    shaders::developed,
    world::World,
};

const FRAMES_TO_METER_BY: u32 = 2;

pub struct Studio {
    recorder: Recorder,
    painter: Painter,
    developed: Pipeline,
}

pub struct Settled {
    mean: Kept,
    metered: Kept,
    size: Size,
    white: Option<f32>,
}

impl Studio {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let canvas = Canvas::of_pictures(gpu.device(), Format::FourFloats);

        Ok(Self {
            recorder: Recorder::new(gpu.device())?,
            painter: Painter::new(gpu)?,
            developed: developed_into(&canvas)?,
        })
    }

    pub fn settled(&mut self, world: &World, shot: &Shot<'_>, frames: u32) -> Result<Settled> {
        let mut eye = Eye::new();

        for frame in 0..frames.max(1) + FRAMES_TO_METER_BY {
            if frame == FRAMES_TO_METER_BY {
                eye.start_over();
            }

            let readied = eye.readied(world, shot)?;
            let mut graph = Graph::new();

            self.painter.painted(&mut graph, world, &eye, &readied)?;
            self.recorder.run(graph)?;
            eye.saw(readied);
        }

        Ok(Settled {
            mean: eye.mean,
            metered: eye.metered,
            size: shot.size,
            white: shot.view.white,
        })
    }

    pub fn light(&mut self, settled: &Settled) -> Result<Vec<[f32; 4]>> {
        let mut graph = Graph::new();

        let light = graph
            .picture_left_in(&settled.mean, settled.size, Format::FourFloats)
            .ok_or(Error::NothingToSee)?;
        let reading = graph.read(light);

        Ok(self.recorder.run(graph)?.pixels(reading))
    }

    pub fn developed(
        &mut self,
        settled: &Settled,
        pixels: &ImageDescription,
    ) -> Result<Vec<[f32; 4]>> {
        let display = display_seen_under(pixels, settled.white).ok_or(Error::NoDisplay)?;
        let mut graph = Graph::new();

        let light = graph
            .picture_left_in(&settled.mean, settled.size, Format::FourFloats)
            .ok_or(Error::NothingToSee)?;
        let metered = graph
            .picture_left_in(&settled.metered, ONE_NUMBER, Format::FourFloats)
            .ok_or(Error::NothingToSee)?;
        let blank = graph.picture(settled.size, Format::FourFloats);

        let shown = graph
            .fill(blank, &self.developed, &display.bytes())
            .reads(developed::bound::WORKING, light)
            .reads(developed::bound::METERED, metered)
            .picture();
        let reading = graph.read(shown);

        Ok(self.recorder.run(graph)?.pixels(reading))
    }
}
