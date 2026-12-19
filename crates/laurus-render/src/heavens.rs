use laurus_platform::Size;
use laurus_vk::{Compute, Format, Graph, Kept, Pass, Picture, Sampler};

use crate::{
    clouds::Aloft,
    error::Result,
    eye::Readied,
    gpu::Gpu,
    scene::Sky,
    shaders::{Doming, aloft, gathered, haze, passed, sky, traced},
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
const LAYERS: u32 = 8;
const SKIES: Size = Size {
    width: 128,
    height: 64 * LAYERS,
};
const ALOFT: Size = Size {
    width: 64,
    height: 4,
};
const HAZE: Size = Size {
    width: 32 * 32,
    height: 128,
};
const OVER_ITS_WAYS: Size = Size { width: 32, ..HAZE };

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overhead {
    pub sky: Sky,
    pub exposure: f32,
    pub kilometres: f64,
}

#[derive(Clone, Copy)]
pub struct Charts {
    pub sky: Picture,
    skies: Picture,
    aloft: Picture,
    haze: [Picture; 3],
    pub clouds: Option<Aloft>,
}

#[derive(Default)]
pub struct Charted {
    of: Option<Overhead>,
    air: [Kept; 4],
    sky: Kept,
    skies: Kept,
    aloft: Kept,
    haze: [Kept; 3],
}

#[derive(Clone, Copy)]
struct Air {
    passed: [Picture; 2],
    gathered: [Picture; 2],
}

pub struct Charting {
    passed: Compute,
    gathered: Compute,
    sky: Compute,
    haze: Compute,
    aloft: Compute,
}

impl Overhead {
    fn is_the_same_air_as(&self, other: &Self) -> bool {
        self.sky.haze.to_bits() == other.sky.haze.to_bits()
            && self.sky.ground_reflectance.to_bits() == other.sky.ground_reflectance.to_bits()
    }
}

pub fn knows_the_heavens(pass: &mut Pass<'_, '_>, charts: &Charts) {
    knows_the_sky(pass, charts);

    match &charts.clouds {
        Some(aloft) => aloft.is_known_to(pass),
        None => Aloft::is_unknown_to(pass, charts.sky),
    }
}

pub fn knows_the_sky(pass: &mut Pass<'_, '_>, charts: &Charts) {
    let [lit, ahead, lost] = charts.haze;

    pass.reads(traced::bound::SKY, charts.sky)
        .reads(traced::bound::SKIES, charts.skies)
        .reads(traced::bound::ALOFT, charts.aloft)
        .reads(traced::bound::HAZE_LIT, lit)
        .reads(traced::bound::HAZE_AHEAD, ahead)
        .reads(traced::bound::HAZE_LOST, lost);
}

fn is_lit_by(pass: &mut Pass<'_, '_>, readied: &Readied, air: Air) {
    pass.shares(sky::bound::DOME, &readied.dome)
        .reads(sky::bound::PASSED_LOW, air.passed[0])
        .reads(sky::bound::PASSED_HIGH, air.passed[1])
        .reads(sky::bound::GATHERED_LOW, air.gathered[0])
        .reads(sky::bound::GATHERED_HIGH, air.gathered[1])
        .samples_with(sky::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge);
}

impl Charted {
    pub fn saw(&mut self, overhead: Overhead) {
        self.of = Some(overhead);
    }

    fn air<'a>(&'a self, graph: &mut Graph<'a>) -> Option<Air> {
        let [passed_low, passed_high, gathered_low, gathered_high] = &self.air;

        Some(Air {
            passed: [
                graph.picture_left_in(passed_low, PASSED, Format::FourHalves)?,
                graph.picture_left_in(passed_high, PASSED, Format::FourHalves)?,
            ],
            gathered: [
                graph.picture_left_in(gathered_low, GATHERED, Format::FourFloats)?,
                graph.picture_left_in(gathered_high, GATHERED, Format::FourFloats)?,
            ],
        })
    }

    fn charts<'a>(&'a self, graph: &mut Graph<'a>) -> Option<Charts> {
        let [lit, ahead, lost] = &self.haze;

        Some(Charts {
            sky: graph.picture_left_in(&self.sky, SKY, Format::FourHalves)?,
            skies: graph.picture_left_in(&self.skies, SKIES, Format::FourHalves)?,
            aloft: graph.picture_left_in(&self.aloft, ALOFT, Format::FourFloats)?,
            haze: [
                graph.picture_left_in(lit, HAZE, Format::FourHalves)?,
                graph.picture_left_in(ahead, HAZE, Format::FourHalves)?,
                graph.picture_left_in(lost, HAZE, Format::FourHalves)?,
            ],
            clouds: None,
        })
    }
}

impl Charting {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();

        Ok(Self {
            passed: Compute::new(device, &passed::PROGRAM, &passed::COMPUTE_MAIN)?,
            gathered: Compute::new(device, &gathered::PROGRAM, &gathered::COMPUTE_MAIN)?,
            sky: Compute::new(device, &sky::PROGRAM, &sky::COMPUTE_MAIN)?,
            haze: Compute::new(device, &haze::PROGRAM, &haze::COMPUTE_MAIN)?,
            aloft: Compute::new(device, &aloft::PROGRAM, &aloft::COMPUTE_MAIN)?,
        })
    }

    fn air<'a>(&'a self, graph: &mut Graph<'a>, charted: &'a Charted, readied: &Readied) -> Air {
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

        for (picture, kept) in passed.into_iter().chain(gathered).zip(&charted.air) {
            graph.keep_picture(picture, kept);
        }

        Air { passed, gathered }
    }

    fn sky<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        readied: &Readied,
        air: Air,
        size: Size,
        layers: u32,
    ) -> Picture {
        let blank = graph.picture(size, Format::FourHalves);
        let mut pass = graph.compute(&self.sky, size, &Doming { layers }.bytes());

        is_lit_by(&mut pass, readied, air);

        pass.writes(sky::bound::SKY, blank)
    }

    fn haze<'a>(&'a self, graph: &mut Graph<'a>, readied: &Readied, air: Air) -> [Picture; 3] {
        let blank = [(); 3].map(|()| graph.picture(HAZE, Format::FourHalves));
        let mut pass = graph.compute(&self.haze, OVER_ITS_WAYS, &[]);

        is_lit_by(&mut pass, readied, air);

        [
            pass.writes(haze::bound::HAZE_LIT, blank[0]),
            pass.writes(haze::bound::HAZE_AHEAD, blank[1]),
            pass.writes(haze::bound::HAZE_LOST, blank[2]),
        ]
    }

    fn aloft<'a>(&'a self, graph: &mut Graph<'a>, readied: &Readied, air: Air) -> Picture {
        let blank = graph.picture(ALOFT, Format::FourFloats);
        let mut pass = graph.compute(&self.aloft, ALOFT, &[]);

        is_lit_by(&mut pass, readied, air);

        pass.writes(aloft::bound::ALOFT, blank)
    }

    pub fn charts<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        charted: &'a Charted,
        readied: &Readied,
    ) -> Charts {
        let before = charted.of.as_ref();
        let is_as_before = before == Some(&readied.overhead);

        if let Some(charts) = is_as_before.then(|| charted.charts(graph)).flatten() {
            return charts;
        }

        let air = before
            .filter(|before| before.is_the_same_air_as(&readied.overhead))
            .and_then(|_| charted.air(graph))
            .unwrap_or_else(|| self.air(graph, charted, readied));

        let charts = Charts {
            sky: self.sky(graph, readied, air, SKY, 0),
            skies: self.sky(graph, readied, air, SKIES, LAYERS),
            aloft: self.aloft(graph, readied, air),
            haze: self.haze(graph, readied, air),
            clouds: None,
        };

        graph.keep_picture(charts.sky, &charted.sky);
        graph.keep_picture(charts.skies, &charted.skies);
        graph.keep_picture(charts.aloft, &charted.aloft);

        for (picture, kept) in charts.haze.into_iter().zip(&charted.haze) {
            graph.keep_picture(picture, kept);
        }

        charts
    }
}
