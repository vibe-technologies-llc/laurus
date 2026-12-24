use laurus_platform::Size;
use laurus_vk::{Compute, Format, Graph, Picture, Sampler};

use crate::{
    error::Result,
    eye::Readied,
    gpu::Gpu,
    lens::Shutter,
    shaders::{Hurrying, Nearing, Smearing as Smeared, Striding, hurried, neared, smeared, strode},
    strip::Strides,
};

const LONGEST_SHARE_OF_THE_HEIGHT: f32 = 0.1;
const PIXELS_OF_A_TILE: u32 = 32;
const THREADS_ALONG_A_TILE: u32 = 16;
const NEVER_SHAKEN: u32 = u32::MAX;
const WHILE_PLAYED: Taps = Taps {
    pixels_between: 2.0,
    most: 25.0,
};
const IN_A_FILM: Taps = Taps {
    pixels_between: 1.0,
    most: 256.0,
};

#[derive(Clone, Copy)]
struct Taps {
    pixels_between: f32,
    most: f32,
}

#[derive(Clone, Copy)]
struct Strode {
    strode: Picture,
    neared: Picture,
}

const fn tiles_over(shown: Size) -> Size {
    Size {
        width: shown.width.div_ceil(PIXELS_OF_A_TILE),
        height: shown.height.div_ceil(PIXELS_OF_A_TILE),
    }
}

pub struct Smearing {
    strode: Compute,
    hurried: Compute,
    neared: Compute,
    smeared: Compute,
}

impl Smearing {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();

        Ok(Self {
            strode: Compute::new(device, &strode::PROGRAM, &strode::COMPUTE_MAIN)?,
            hurried: Compute::new(device, &hurried::PROGRAM, &hurried::COMPUTE_MAIN)?,
            neared: Compute::new(device, &neared::PROGRAM, &neared::COMPUTE_MAIN)?,
            smeared: Compute::new(device, &smeared::PROGRAM, &smeared::COMPUTE_MAIN)?,
        })
    }

    pub fn while_open<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        readied: &Readied,
        (shutter, kept): (&Shutter, Option<&'a Strides>),
        light: Picture,
        (away, motion): (Picture, Picture),
    ) -> Picture {
        let shown = readied.shown;
        let strode = self.strode(graph, readied, shutter, (away, motion));

        if let Some(kept) = kept {
            graph.keep_picture(strode.strode, &kept.strode);
            graph.keep_picture(strode.neared, &kept.neared);
        }

        self.smeared(graph, (shown, readied.index()), light, strode, WHILE_PLAYED)
    }

    pub fn as_was_played<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        shown: Size,
        played: &'a Strides,
        light: Picture,
    ) -> Option<Picture> {
        let strode = Strode {
            strode: graph.picture_left_in(&played.strode, shown, Format::FourHalves)?,
            neared: graph.picture_left_in(&played.neared, tiles_over(shown), Format::TwoHalves)?,
        };

        Some(self.smeared(graph, (shown, NEVER_SHAKEN), light, strode, IN_A_FILM))
    }

    fn strode<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        readied: &Readied,
        shutter: &Shutter,
        (away, motion): (Picture, Picture),
    ) -> Strode {
        let shown = readied.shown;
        let tiles = tiles_over(shown);

        let threads = Size {
            width: tiles.width * THREADS_ALONG_A_TILE,
            height: tiles.height * THREADS_ALONG_A_TILE,
        };
        let longest = shown.height as f32 * LONGEST_SHARE_OF_THE_HEIGHT;
        let striding = Striding {
            shuttered: shutter.frames_open(readied.since_the_last),
            longest,
            turning: shutter.turning,
        };
        let blank = graph.picture(shown, Format::FourHalves);
        let mut pass = graph.compute(&self.strode, shown, &striding.bytes());

        pass.shares(strode::bound::FRAME, &readied.frame)
            .reads(strode::bound::AWAY, away)
            .reads(strode::bound::MOTION, motion);

        let strode = pass.writes(strode::bound::STRODE, blank);

        let hurrying = Hurrying {
            from: [shown.width, shown.height],
        };
        let blank = graph.picture(tiles, Format::TwoHalves);
        let mut pass = graph.compute(&self.hurried, threads, &hurrying.bytes());

        pass.reads(hurried::bound::STRODE, strode);

        let hurried = pass.writes(hurried::bound::HURRIED, blank);

        let nearing = Nearing {
            size: [tiles.width, tiles.height],
            tiles: ((longest * 0.5) as u32).div_ceil(PIXELS_OF_A_TILE) + 1,
        };
        let blank = graph.picture(tiles, Format::TwoHalves);
        let mut pass = graph.compute(&self.neared, tiles, &nearing.bytes());

        pass.reads(neared::bound::HURRIED, hurried);

        let neared = pass.writes(neared::bound::NEARED, blank);

        Strode { strode, neared }
    }

    fn smeared<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        (shown, frame): (Size, u32),
        light: Picture,
        Strode { strode, neared }: Strode,
        taps: Taps,
    ) -> Picture {
        let smearing = Smeared {
            size: [shown.width, shown.height],
            frame,
            pixels_between_taps: taps.pixels_between,
            most_taps: taps.most,
        };
        let blank = graph.picture(shown, Format::FourFloats);
        let mut pass = graph.compute(&self.smeared, shown, &smearing.bytes());

        pass.reads(smeared::bound::LIGHT, light)
            .reads(smeared::bound::STRODE, strode)
            .reads(smeared::bound::NEARED, neared)
            .samples_with(smeared::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge);

        pass.writes(smeared::bound::SMEARED, blank)
    }
}
