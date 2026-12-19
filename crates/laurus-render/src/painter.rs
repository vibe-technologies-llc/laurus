use laurus_platform::Size;
use laurus_vk::{Compute, Format, Graph, Over, Pass, Picture, Raster, Sampler, Structure, Traced};

use crate::{
    error::Result,
    eye::{Eye, Readied},
    gpu::Gpu,
    scene::Exposure,
    shaders::{
        Metering, Settling, cut, gathered, metered, passed, settled, sky, surface, traced, visible,
    },
    world::World,
};

const PASSED: Size = Size {
    width: 256,
    height: 64,
};
const GATHERED: Size = Size {
    width: 65,
    height: 32,
};
const SKY: Size = Size {
    width: 512,
    height: 256,
};
pub(crate) const ONE_NUMBER: Size = Size {
    width: 1,
    height: 1,
};
const EVERY_RAY: u8 = 0xff;

pub struct Painter {
    visible: Raster,
    cut: Raster,
    surface: Compute,
    passed: Compute,
    gathered: Compute,
    sky: Compute,
    traced: Compute,
    settled: Compute,
    metered: Compute,
}

#[derive(Clone, Copy)]
pub(crate) struct Painted {
    pub light: Picture,
    pub metered: Picture,
}

#[derive(Clone, Copy)]
struct Surfaces {
    diffuse: Picture,
    specular: Picture,
    glow: Picture,
    facing: Picture,
    away: Picture,
}

fn shows_the_world<'a>(pass: &mut Pass<'_, 'a>, world: &'a World, readied: &Readied) {
    pass.shares(surface::bound::FRAME, &readied.frame)
        .reads_heap(surface::bound::HEAP, &world.heap)
        .shares(surface::bound::INSTANCES, &readied.instances)
        .reads_placed(surface::bound::MATERIALS, &world.table)
        .samples_with(surface::bound::REPEATED, Sampler::SmoothRepeated);
}

impl Painter {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();
        let seen = [Format::TwoUints];

        Ok(Self {
            visible: Raster::new(
                device,
                &visible::PROGRAM,
                [&visible::VERTEX_MAIN, &visible::FRAGMENT_MAIN],
                &seen,
                Some(Format::Depth),
            )?,
            cut: Raster::new(
                device,
                &cut::PROGRAM,
                [&cut::VERTEX_MAIN, &cut::FRAGMENT_MAIN],
                &seen,
                Some(Format::Depth),
            )?,
            surface: Compute::new(device, &surface::PROGRAM, &surface::COMPUTE_MAIN)?,
            passed: Compute::new(device, &passed::PROGRAM, &passed::COMPUTE_MAIN)?,
            gathered: Compute::new(device, &gathered::PROGRAM, &gathered::COMPUTE_MAIN)?,
            sky: Compute::new(device, &sky::PROGRAM, &sky::COMPUTE_MAIN)?,
            traced: Compute::new(device, &traced::PROGRAM, &traced::COMPUTE_MAIN)?,
            settled: Compute::new(device, &settled::PROGRAM, &settled::COMPUTE_MAIN)?,
            metered: Compute::new(device, &metered::PROGRAM, &metered::COMPUTE_MAIN)?,
        })
    }

    fn sky<'a>(&'a self, graph: &mut Graph<'a>, readied: &Readied) -> Picture {
        let blank = [(); 2].map(|()| graph.picture(PASSED, Format::FourHalves));
        let mut pass = graph.compute(&self.passed, PASSED, &[]);

        pass.shares(passed::bound::DOME, &readied.dome);

        let passed = [
            pass.writes(passed::bound::PASSED_LOW, blank[0]),
            pass.writes(passed::bound::PASSED_HIGH, blank[1]),
        ];

        let blank = [(); 2].map(|()| graph.picture(GATHERED, Format::FourFloats));
        let mut pass = graph.compute(&self.gathered, GATHERED, &[]);

        pass.shares(gathered::bound::DOME, &readied.dome)
            .reads(gathered::bound::PASSED_LOW, passed[0])
            .reads(gathered::bound::PASSED_HIGH, passed[1])
            .samples_with(gathered::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge);

        let gathered = [
            pass.writes(gathered::bound::GATHERED_LOW, blank[0]),
            pass.writes(gathered::bound::GATHERED_HIGH, blank[1]),
        ];

        let blank = graph.picture(SKY, Format::FourHalves);
        let mut pass = graph.compute(&self.sky, SKY, &[]);

        pass.shares(sky::bound::DOME, &readied.dome)
            .reads(sky::bound::PASSED_LOW, passed[0])
            .reads(sky::bound::PASSED_HIGH, passed[1])
            .reads(sky::bound::GATHERED_LOW, gathered[0])
            .reads(sky::bound::GATHERED_HIGH, gathered[1])
            .samples_with(sky::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge);

        pass.writes(sky::bound::SKY, blank)
    }

    fn seen<'a>(&'a self, graph: &mut Graph<'a>, world: &'a World, readied: &Readied) -> Picture {
        let blank = graph.picture(readied.size, Format::TwoUints);
        let far = graph.picture(readied.size, Format::Depth);
        let mut pass = graph.raster(&self.visible, &world.heap, readied.solid.clone(), &[]);

        shows_the_world(&mut pass, world, readied);

        let seen = pass.draws_onto(blank, Over::Nothing);
        let depth = pass.tests_depth_in(far, Over::Nothing);

        if readied.cut.is_empty() {
            return seen;
        }

        let mut pass = graph.raster(&self.cut, &world.heap, readied.cut.clone(), &[]);

        shows_the_world(&mut pass, world, readied);
        pass.tests_depth_in(depth, Over::WhatIsThere);

        pass.draws_onto(seen, Over::WhatIsThere)
    }

    fn surfaces<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        readied: &Readied,
        seen: Picture,
    ) -> Surfaces {
        let size = readied.size;
        let [diffuse, specular, glow, facing] =
            [(); 4].map(|()| graph.picture(size, Format::FourHalves));
        let away = graph.picture(size, Format::OneFloat);
        let motion = graph.picture(size, Format::TwoHalves);
        let mut pass = graph.compute(&self.surface, size, &[]);

        shows_the_world(&mut pass, world, readied);
        pass.reads(surface::bound::SEEN, seen);
        pass.writes(surface::bound::MOTION, motion);

        Surfaces {
            diffuse: pass.writes(surface::bound::DIFFUSE, diffuse),
            specular: pass.writes(surface::bound::SPECULAR, specular),
            glow: pass.writes(surface::bound::GLOW, glow),
            facing: pass.writes(surface::bound::FACING, facing),
            away: pass.writes(surface::bound::AWAY, away),
        }
    }

    fn structure<'a>(
        graph: &mut Graph<'a>,
        world: &'a World,
        readied: &Readied,
    ) -> Result<Structure> {
        let instances = (0..)
            .zip(&readied.stood)
            .map(|(number, stood)| {
                Ok(Traced {
                    of: &world.mesh(stood.mesh)?.bottom,
                    rows: stood.rows,
                    number,
                    mask: EVERY_RAY,
                })
            })
            .collect::<Result<_>>()?;

        Ok(graph.structure(instances))
    }

    pub(crate) fn painted<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        eye: &'a Eye,
        readied: &Readied,
    ) -> Result<Painted> {
        let size = readied.size;
        let sky = self.sky(graph, readied);
        let seen = self.seen(graph, world, readied);
        let surfaces = self.surfaces(graph, world, readied, seen);
        let structure = Self::structure(graph, world, readied)?;

        let metered_before = graph.picture_left_in(&eye.metered, ONE_NUMBER, Format::FourFloats);
        let blank = graph.picture(size, Format::FourFloats);
        let mut pass = graph.compute(&self.traced, size, &[]);

        shows_the_world(&mut pass, world, readied);
        pass.traces(traced::bound::TRACED, structure)
            .shares(traced::bound::LIGHTS, &readied.lights)
            .shares(traced::bound::LAMPS, &readied.lamps)
            .reads(traced::bound::SKY, sky)
            .reads(traced::bound::DIFFUSE, surfaces.diffuse)
            .reads(traced::bound::SPECULAR, surfaces.specular)
            .reads(traced::bound::GLOW, surfaces.glow)
            .reads(traced::bound::FACING, surfaces.facing)
            .reads(traced::bound::AWAY, surfaces.away)
            .reads(traced::bound::METERED, metered_before.unwrap_or(sky));

        let light = pass.writes(traced::bound::LIGHT, blank);

        let had = graph.picture_left_in(&eye.mean, size, Format::FourFloats);
        let before = had.map_or(0, |_| readied.settled);
        let settling = Settling {
            size: [size.width, size.height],
            before,
        };
        let blank = graph.picture(size, Format::FourFloats);
        let mut pass = graph.compute(&self.settled, size, &settling.bytes());

        pass.reads(settled::bound::LIGHT, light)
            .reads(settled::bound::HAD, had.unwrap_or(light));

        let mean = pass.writes(settled::bound::MEAN, blank);

        graph.keep_picture(mean, &eye.mean);

        Ok(Painted {
            light: mean,
            metered: self.metered(graph, eye, readied, mean),
        })
    }

    fn metered<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        eye: &'a Eye,
        readied: &Readied,
        light: Picture,
    ) -> Picture {
        let had = graph.picture_left_in(&eye.metered, ONE_NUMBER, Format::FourFloats);
        let (held, brighter) = match readied.view().exposure {
            Exposure::Held { .. } => (1, 0.0),
            Exposure::Metered { brighter } => (0, brighter),
        };

        let metering = Metering {
            size: [readied.size.width, readied.size.height],
            exposure: readied.view().exposure.while_tracing(),
            brighter,
            share: had.map_or(1.0, |_| readied.share_of_new_light),
            held,
        };
        let blank = graph.picture(ONE_NUMBER, Format::FourFloats);
        let mut pass = graph.compute(&self.metered, ONE_NUMBER, &metering.bytes());

        pass.reads(metered::bound::LIGHT, light)
            .reads(metered::bound::HAD, had.unwrap_or(light));

        let metered = pass.writes(metered::bound::METERED, blank);

        graph.keep_picture(metered, &eye.metered);

        metered
    }
}
